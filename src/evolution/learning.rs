//! A Task always issues one image request. The host reserves and records
//! that request before dispatch, regardless of the outcome or the origin.
use super::{
    Attempts, Evolution, Learned, ORIGINAL, Opaque, Origin, Pose, Running, Strip, Suggestion, fresh, slot,
    storage,
};
use anyhow::{Context, Result, bail, ensure};
use chrono::Utc;
use image::{RgbaImage, imageops};
use litepet_core::art::{self, Book, H, W};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

const RETRY_SECS: i64 = 15 * 60;
const AUTO_TRIES: u8 = 3;

enum Reference {
    Frame(Arc<RgbaImage>),
    Strip(PathBuf),
    Alpha(Arc<Vec<u8>>),
}

pub struct Task {
    token: String,
    pose: Pose,
    reference: Reference,
    example: Option<PathBuf>,
}

enum Output {
    Registered(Vec<u8>),
    Opaque { png: Vec<u8>, thumb: String },
}
pub struct Drawing {
    token: String,
    output: Output,
}

impl Task {
    fn request(&self) -> Result<(String, Vec<u8>)> {
        let pose = &self.pose;
        let frame = match &self.reference {
            Reference::Alpha(png) => {
                return Ok((crate::studio::alpha_prompt(pose.frames), png.as_ref().clone()));
            }
            Reference::Frame(frame) => frame.as_ref().clone(),
            Reference::Strip(file) => {
                let strip = art::decode(&fs::read(file)?)?;
                ensure!(strip.height() == H && strip.width() >= W, "造型参考图无效");
                imageops::crop_imm(&strip, 0, 0, W, H).to_image()
            }
        };
        let mut prompt = String::new();
        let reference = if let Some(strip) = self
            .example
            .as_ref()
            .and_then(|path| fs::read(path).ok())
            .and_then(|data| art::decode(&data).ok())
            .filter(|im| im.height() == H && (W * 2..=W * 8).contains(&im.width()))
        {
            prompt.push_str("以参考图上方的大角色为唯一外观，下方的小图只参考动作节奏，不使用下方造型。输出不要包含上方立绘。");
            let mut reference = RgbaImage::new((strip.width() / 2).max(W * 2), 3 * H + 16);
            let x = (reference.width() - W * 2) / 2;
            imageops::replace(&mut reference, &art::resize(&frame, W * 2, H * 2), x.into(), 0);
            let x = (reference.width() - strip.width() / 2) / 2;
            imageops::replace(
                &mut reference,
                &art::resize(&strip, strip.width() / 2, H / 2),
                x.into(),
                (2 * H + 12).into(),
            );
            reference
        } else {
            frame
        };
        prompt.push_str(&format!(
            "用参考图里的同一角色画一张连续动作图。动作「{}」：{}\n",
            pose.label, pose.prompt
        ));
        if pose.needs_companion {
            prompt.push_str("只画主角，保持与小伙伴接触的手或爪子空着，不画伙伴。")
        }
        if pose.motion.is_some() {
            prompt.push_str("全程朝画面右侧，原地演示一轮完整步态，不要画出整体位移。")
        }
        if pose.id != "jump" {
            prompt.push_str("脚底或支撑点与同一水平线对齐。")
        }
        prompt.push_str(&format!("根据参考角色自身的物种和身体结构表现动作，保持脸部、毛色、服装、体型、比例和画风。只有一排，从左到右恰好 {} 帧，每帧一个完整全身姿势，均匀间隔，姿势之间留宽而干净的透明竖缝。每帧都要有自然动作变化。禁止重叠、裁切、分行、文字、符号、框线、地面、阴影或背景元素。输出带真实 Alpha 通道的透明 PNG，空白像素完全透明，不绘制棋盘格。",pose.frames));
        Ok((prompt, art::png(&reference)?))
    }

    pub fn draw(self, service: &crate::provider::Service) -> Result<Drawing> {
        self.render(|prompt, png| service.draw(prompt, Some(png), true))
    }

    pub(super) fn render(self, draw: impl FnOnce(&str, &[u8]) -> Result<Vec<u8>>) -> Result<Drawing> {
        let (prompt, reference) = self.request()?;
        let data = draw(&prompt, &reference)?;
        let im = art::decode(&data)?;
        let output = if art::transparent(&im).is_err() {
            ensure!(
                im.width() >= 64 && im.height() >= 48 && im.pixels().any(|p| p[3] > 100),
                "图片中没有可用的动作"
            );
            let width = im.width().min(248).min((im.width() * 120 / im.height()).max(1));
            let thumb = storage::thumbnail(&im, width)?;
            let png = art::png(&im)?;
            ensure!(png.len() <= art::MAX_FILE, "动作原图太大，请重新绘制");
            Output::Opaque { png, thumb }
        } else {
            let row = art::fit_strip(&im, self.pose.frames, self.pose.id == "jump")?;
            let data = art::webp(&row)?;
            // Validate the canonical strip before it can replace any drawing.
            Book::default().insert(&self.pose.id, &self.pose.label, row)?;
            Output::Registered(data)
        };
        Ok(Drawing {
            token: self.token,
            output,
        })
    }
}

impl Attempts {
    pub(super) fn ready(&self, now: i64) -> bool {
        !self.stopped && self.count < AUTO_TRIES && now.saturating_sub(self.at) >= RETRY_SECS
    }
}

impl Evolution {
    pub fn pending(&self, id: &str) -> bool {
        if self
            .runtime
            .running
            .as_ref()
            .is_some_and(|r| r.job.look == self.active && r.job.pose.id == id)
        {
            return true;
        }
        self.runtime.opaque.is_none()
            && !self.attempts.contains_key(&slot(&self.active, id))
            && self
                .suggestions
                .iter()
                .any(|s| s.look == self.active && s.pose.id == id && s.origin != Origin::Manual)
    }

    pub(super) fn suggest(&mut self, pose: Pose, origin: Origin) -> bool {
        if self.drawn(&self.active, &pose.id)
            || self
                .suggestions
                .iter()
                .any(|s| s.look == self.active && s.pose.id == pose.id)
            || self.attempts.contains_key(&slot(&self.active, &pose.id))
            || self.suggestions.len() >= 32
        {
            return false;
        }
        self.suggestions.push(Suggestion {
            pose,
            origin,
            look: self.active.clone(),
        });
        true
    }

    pub fn request(&mut self, id: &str, book: &Book) -> bool {
        if !self.known(id) || book.0.contains_key(id) || self.runtime.opaque.is_some() {
            return false;
        }
        if self.pending(id) {
            return true;
        }
        self.pose(id).is_some_and(|p| self.suggest(p, Origin::Routine))
    }

    fn reference(&self, look: &str, book: &Book) -> Result<Reference> {
        if look == self.active {
            ensure!(book.0.contains_key("idle"), "缺少造型参考图");
            return Ok(Reference::Frame(Arc::new(book.first())));
        }
        let idle = self
            .learned("idle")
            .and_then(|l| l.variants.get(look))
            .or_else(|| self.look(look).and_then(|l| l.clips.get("idle")));
        if let Some(idle) = idle {
            let file = storage::path(&self.runtime.dir, &idle.blob)?;
            ensure!(file.is_file(), "找不到造型参考图");
            Ok(Reference::Strip(file))
        } else {
            ensure!(look == ORIGINAL, "找不到这套造型");
            Ok(Reference::Frame(
                self.runtime.base_idle.clone().context("缺少默认造型")?,
            ))
        }
    }

    pub(super) fn start(&mut self, job: Suggestion, book: &Book, alpha: bool) -> Result<Task> {
        ensure!(self.runtime.running.is_none(), "另一个动作正在绘制");
        let key = slot(&job.look, &job.pose.id);
        let reference = if alpha {
            let cached = self
                .runtime
                .opaque
                .as_ref()
                .filter(|c| c.job.look == job.look && c.job.pose == job.pose)
                .context("没有可抠图的动作原图")?;
            Reference::Alpha(cached.source.clone())
        } else {
            self.reference(&job.look, book)?
        };
        let example = self
            .learned(&job.pose.id)
            .filter(|l| l.pose.prompt == job.pose.prompt && l.pose.frames == job.pose.frames)
            .and_then(|l| l.variants.iter().find(|(look, _)| **look != job.look))
            .and_then(|(_, s)| storage::path(&self.runtime.dir, &s.blob).ok());
        let task = Task {
            token: fresh(),
            pose: job.pose.clone(),
            reference,
            example,
        };
        let manual = job.origin == Origin::Manual;
        let attempt = self.attempts.entry(key).or_default();
        attempt.count = if manual {
            1
        } else {
            attempt.count.saturating_add(1)
        };
        attempt.at = Utc::now().timestamp();
        // A manual request is never permission for a paid retry on restart.
        attempt.stopped = manual;
        self.runtime.running = Some(Running {
            token: task.token.clone(),
            job,
        });
        self.runtime.error.clear();
        Ok(task)
    }

    fn auto_candidate(&self, book: &Book, now: i64) -> Option<Suggestion> {
        let allowed = |look: &str, id: &str| self.attempts.get(&slot(look, id)).is_none_or(|a| a.ready(now));
        let ideas = self.suggestions.iter().filter(|s| {
            s.look == self.active
                && s.origin != Origin::Manual
                && !book.0.contains_key(&s.pose.id)
                && allowed(&s.look, &s.pose.id)
        });
        if let Some(proposal) = ideas.min_by_key(|s| s.origin != Origin::Routine) {
            let mut job = proposal.clone();
            if let Some(learned) = self.learned(&job.pose.id) {
                job.pose = learned.pose.clone()
            }
            return Some(job);
        }
        if self.learned.is_empty() && self.looks.is_empty() {
            return None;
        }
        let ids = self.transferable();
        for look in std::iter::once(self.active.as_str()).chain(
            [ORIGINAL]
                .into_iter()
                .chain(self.looks.iter().map(|l| l.id.as_str()))
                .filter(|id| *id != self.active),
        ) {
            for &id in &ids {
                if !self.drawn(look, id)
                    && allowed(look, id)
                    && let Some(pose) = self.pose(id)
                {
                    return Some(Suggestion {
                        pose,
                        origin: Origin::Brain,
                        look: look.to_owned(),
                    });
                }
            }
        }
        None
    }

    /// Only called by the host after checking the opt-in and shared quota.
    pub fn next(&mut self, book: &Book) -> Option<Task> {
        // An incompatible image service can otherwise consume all remaining
        // credits producing more unusable strips and displace the repair image.
        if self.runtime.running.is_some() || self.runtime.opaque.is_some() {
            return None;
        }
        let job = self.auto_candidate(book, Utc::now().timestamp())?;
        let key = slot(&job.look, &job.pose.id);
        match self.start(job, book, false) {
            Ok(task) => Some(task),
            Err(e) => {
                self.attempts.insert(
                    key,
                    Attempts {
                        stopped: true,
                        ..Default::default()
                    },
                );
                self.runtime.notice = e.to_string();
                None
            }
        }
    }

    pub fn failed(&mut self, error: &str) {
        let Some(running) = self.runtime.running.take() else {
            return;
        };
        let job = running.job;
        let key = slot(&job.look, &job.pose.id);
        self.runtime.error = format!(
            "{} · {} · {}",
            self.label(&job.look),
            job.pose.label,
            error.chars().take(160).collect::<String>()
        );
        if let Some(attempt) = self.attempts.get_mut(&key) {
            attempt.stopped |= attempt.count >= AUTO_TRIES;
        }
        if job.origin == Origin::Manual {
            self.suggestions
                .retain(|s| s.look != job.look || s.pose.id != job.pose.id);
            self.suggestions.push(job);
        }
    }

    pub fn apply(&mut self, dir: &Path, drawing: Drawing) -> Result<String> {
        let job = self
            .runtime
            .running
            .as_ref()
            .filter(|r| r.token == drawing.token)
            .map(|r| r.job.clone())
            .context("这个动作的绘制任务已结束")?;
        let id = job.pose.id.clone();
        let key = slot(&job.look, &id);
        let data = match drawing.output {
            Output::Opaque { png, thumb } => {
                let message = "动作图片没有透明背景，请在动作页确认是否抠图。";
                self.runtime.opaque = Some(Opaque {
                    job,
                    source: Arc::new(png),
                    thumb,
                });
                self.attempts.entry(key).or_default().stopped = true;
                self.failed(message);
                bail!("{message}")
            }
            Output::Registered(data) => data,
        };
        ensure!(
            job.look == ORIGINAL || self.look(&job.look).is_some(),
            "这套造型已移除"
        );
        let strip = Strip::save_webp(dir, &job.pose.label, job.pose.frames, &data)?;
        let index = if let Some(index) = self.learned.iter().position(|l| l.pose.id == id) {
            index
        } else {
            self.learned.push(Learned {
                pose: job.pose.clone(),
                variants: Default::default(),
            });
            self.learned.len() - 1
        };
        let lesson = &mut self.learned[index];
        if job.origin == Origin::Manual {
            lesson.pose = job.pose;
        }
        if let Some(retired) = lesson.variants.insert(job.look.clone(), strip) {
            self.runtime.garbage.push(retired.blob);
        }
        self.attempts.remove(&key);
        self.suggestions.retain(|s| s.look != job.look || s.pose.id != id);
        if self
            .runtime
            .opaque
            .as_ref()
            .is_some_and(|c| c.job.look == job.look && c.job.pose.id == id)
        {
            self.runtime.opaque = None;
        }
        self.runtime.running = None;
        self.runtime.error.clear();
        Ok(if job.look == self.active {
            id
        } else {
            String::new()
        })
    }
}
