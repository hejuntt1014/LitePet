//! Only validated, registered image strips are stored. All user-visible
//! labels, AI output and action names stay out of file names.
use super::{Arc, Attempts, Evolution, Look, ORIGINAL, ORIGINAL_LABEL, Pose, Strip, fresh, poses, slot};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use image::RgbaImage;
use litepet_core::art::{self, Book, W};
use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
};

pub(super) fn path(dir: &Path, blob: &str) -> Result<PathBuf> {
    ensure!(
        blob.len() == 32 && blob.bytes().all(|b| b.is_ascii_hexdigit()),
        "动作文件名无效"
    );
    Ok(dir.join("evolution").join(format!("{blob}.webp")))
}

pub(super) fn thumbnail(frame: &RgbaImage, width: u32) -> Result<String> {
    let h = (frame.height() * width / frame.width()).max(1);
    let im = art::resize(frame, width, h);
    Ok(format!(
        "data:image/webp;base64,{}",
        STANDARD.encode(art::webp(&im)?)
    ))
}

impl Strip {
    fn save(dir: &Path, label: &str, strip: &RgbaImage) -> Result<Strip> {
        let data = art::webp(strip)?;
        Self::save_webp(dir, label, strip.width() / W, &data)
    }

    pub(super) fn save_webp(dir: &Path, label: &str, frames: u32, data: &[u8]) -> Result<Self> {
        let blob = fresh();
        fs::create_dir_all(dir.join("evolution"))?;
        let dest = path(dir, &blob)?;
        let mut file = File::create_new(&dest)?;
        // A crash before the database write cannot invalidate any live row.
        if let Err(e) = file.write_all(data).and_then(|()| file.sync_data()) {
            drop(file);
            let _ = fs::remove_file(dest);
            return Err(e).context("无法保存动作图片");
        }
        Ok(Self {
            blob,
            label: label.into(),
            frames,
        })
    }

    fn load(&self, dir: &Path, id: &str, book: &mut Book) -> Result<()> {
        let data = fs::read(path(dir, &self.blob)?)?;
        let im = art::decode(&data)?;
        ensure!(im.width() / W == self.frames, "动作帧数不匹配");
        book.insert(id, &self.label, im)
    }
}

impl Evolution {
    pub fn base_changed(&mut self) {
        self.runtime.base_idle = None;
    }
    fn remember_base(&mut self, dir: &Path, base: &Book) -> Result<()> {
        if self.runtime.base_idle.is_none() || self.runtime.dir != dir {
            ensure!(base.0.contains_key("idle"), "缺少基础造型");
            let idle = base.first();
            self.runtime.base_thumb = thumbnail(&idle, 64)?;
            self.runtime.base_idle = Some(Arc::new(idle));
            self.runtime.native = base
                .0
                .iter()
                .map(|(id, c)| (id.clone(), Pose::named(id, &c.label, c.len())))
                .collect();
            self.runtime.dir = dir.to_owned();
        }
        Ok(())
    }

    fn dressed(&self, dir: &Path) -> Result<Book> {
        let look = self.look(&self.active).context("找不到这套造型")?;
        let mut book = Book::default();
        for (id, strip) in &look.clips {
            strip.load(dir, id, &mut book)?;
        }
        ensure!(book.0.contains_key("idle"), "这套造型缺少待机姿势");
        Ok(book)
    }

    pub fn materialize(&mut self, dir: &Path, base: &Book) -> Result<Book> {
        self.remember_base(dir, base)?;
        self.runtime.notice.clear();
        let mut book = if self.active == ORIGINAL {
            base.clone()
        } else if let Ok(outfit) = self.dressed(dir) {
            outfit
        } else {
            self.runtime.notice = format!("无法读取「{}」，已换回默认造型。", self.look_name());
            self.active.clear();
            base.clone()
        };
        for lesson in &mut self.learned {
            let id = &lesson.pose.id;
            if let Some(strip) = lesson.variants.get(&self.active)
                && strip.load(dir, id, &mut book).is_err()
            {
                // Never spend another credit to recover a damaged local file.
                self.attempts.insert(
                    slot(&self.active, id),
                    Attempts {
                        stopped: true,
                        ..Default::default()
                    },
                );
                lesson.variants.remove(&self.active);
                self.runtime.notice = format!("「{}」的动作图无法读取，可以重新绘制。", lesson.pose.label);
            }
            if let Some(clip) = book.0.get_mut(id) {
                clip.label.clone_from(&lesson.pose.label);
            }
        }
        Ok(book)
    }

    pub(super) fn remove(&mut self, id: &str) -> Result<()> {
        let index = self
            .looks
            .iter()
            .position(|l| l.id == id)
            .context("找不到这套造型")?;
        ensure!(
            self.runtime.running.as_ref().is_none_or(|r| r.job.look != id),
            "这套造型的动作正在绘制"
        );
        let look = self.looks.remove(index);
        self.runtime
            .garbage
            .extend(look.clips.into_values().map(|s| s.blob));
        for learned in &mut self.learned {
            if let Some(s) = learned.variants.remove(id) {
                self.runtime.garbage.push(s.blob)
            }
        }
        self.attempts
            .retain(|key, _| key.split_once('/').is_none_or(|p| p.0 != id));
        self.suggestions.retain(|s| s.look != id);
        if self.runtime.opaque.as_ref().is_some_and(|p| p.job.look == id) {
            self.runtime.opaque = None
        }
        if self.active == id {
            self.active.clear()
        }
        Ok(())
    }

    pub fn has_outfit(&self, label: &str) -> bool {
        self.looks.iter().any(|look| look.label == label.trim())
    }

    pub fn outfit_name(label: &str) -> Result<String> {
        let label = poses::title(label)?;
        ensure!(
            !matches!(
                label.to_lowercase().as_str(),
                ORIGINAL_LABEL | "默认" | "原来" | "原样" | "default" | "original"
            ),
            "请为新造型换个名字"
        );
        Ok(label)
    }

    pub fn install_outfit(
        &mut self,
        dir: &Path,
        label: &str,
        book: &Book,
        _reference: &[u8],
        base: &Book,
    ) -> Result<()> {
        let label = Self::outfit_name(label)?;
        ensure!(book.0.contains_key("idle"), "这套造型缺少待机姿势");
        // Validate all rows before any writes. The previous look survives even
        // if a draft has become unreadable between preview and installation.
        for (id, c) in &book.0 {
            Book::default().insert(id, &c.label, c.strip.clone())?;
        }
        self.remember_base(dir, base)?;
        let replaced = self.looks.iter().find(|l| l.label == label).map(|l| l.id.clone());
        if let Some(old) = &replaced {
            ensure!(
                self.runtime.running.as_ref().is_none_or(|r| r.job.look != *old),
                "请先等这套造型的动作画完"
            );
        }
        let mut look = Look {
            id: fresh(),
            label,
            clips: Default::default(),
            thumb: thumbnail(&book.first(), 64)?,
        };
        // The reference may be an owner's photograph. Save only the resulting
        // artwork and use its registered idle pose for all subsequent draws.
        for (id, c) in &book.0 {
            match Strip::save(dir, &c.label, &c.strip) {
                Ok(strip) => {
                    look.clips.insert(id.clone(), strip);
                }
                Err(e) => {
                    self.runtime
                        .garbage
                        .extend(look.clips.into_values().map(|s| s.blob));
                    return Err(e);
                }
            }
        }
        if let Some(old) = replaced {
            self.remove(&old)?
        }
        if self.idea.as_ref().is_some_and(|idea| idea.label == look.label) {
            self.idea = None;
        }
        self.active.clone_from(&look.id);
        self.looks.push(look);
        Ok(())
    }

    /// Run after committing the soul, never while a save may still roll back.
    pub fn prune(&mut self, dir: &Path) {
        self.runtime.garbage.retain(|id| {
            let Ok(file) = path(dir, id) else {
                return false;
            };
            matches!(fs::remove_file(file),Err(e) if e.kind()!=std::io::ErrorKind::NotFound)
        });
    }
}
