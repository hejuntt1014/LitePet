use super::*;
use anyhow::{Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    io::Read,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy)]
enum Kind {
    Image,
    Pet,
}
impl Kind {
    fn parse(s: &str) -> Self {
        if s == "pet" { Self::Pet } else { Self::Image }
    }
    fn read(self, path: &Path) -> Result<(String, String)> {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let (limit, error) = match self {
            Self::Pet => (crate::packages::MAX_PACKAGE, "宠物包不能超过 64 MB"),
            Self::Image => (litepet_core::art::MAX_FILE, "图片不能超过 20 MB"),
        };
        let mime = match (self, ext.as_str()) {
            (_, "png") => "image/png",
            (_, "webp") => "image/webp",
            (Self::Image, "jpg" | "jpeg") => "image/jpeg",
            (Self::Pet, "litepet" | "zip") => "application/zip",
            (Self::Pet, _) => anyhow::bail!("请选择 LitePet、ZIP、PNG 或 WebP 宠物文件"),
            (Self::Image, _) => anyhow::bail!("请选择 PNG、JPG 或 WebP 图片"),
        };
        let file = std::fs::File::open(path)?;
        let meta = file.metadata()?;
        ensure!(meta.is_file(), "请选择文件");
        ensure!(meta.len() <= limit as u64, "{error}");
        let mut raw = Vec::with_capacity(meta.len() as usize);
        file.take(limit as u64 + 1).read_to_end(&mut raw)?;
        ensure!(!raw.is_empty(), "文件为空");
        ensure!(raw.len() <= limit, "{error}");
        let mut data = format!("data:{mime};base64,");
        STANDARD.encode_string(&raw, &mut data);
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        Ok((name, data))
    }
}

impl House {
    pub(super) fn pick_file(
        &mut self,
        kind: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
        accept: impl Fn(&mut House, String, &mut Window, &mut Context<House>) + 'static,
    ) {
        if self.picking {
            return;
        }
        self.picking = true;
        let prompt = if kind == "pet" {
            "导入宠物"
        } else {
            "添加参考图"
        };
        let choosing = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(prompt.into()),
        });
        let kind = kind.to_owned();
        let page = self.page.clone();
        let pet = self.state["id"].clone();
        cx.spawn_in(w, async move |weak, cx| {
            let answer = choosing.await;
            let _ = weak.update_in(cx, |this, w, cx| {
                this.picking = false;
                cx.notify();
                if this.page != page || this.state["id"] != pet {
                    return;
                }
                match answer {
                    Ok(Ok(Some(mut files))) => {
                        if let Some(file) = files.pop() {
                            this.pick_path(file, &kind, w, cx, accept)
                        }
                    }
                    Ok(Ok(None)) => {}
                    _ => this.notice("无法打开文件选择器".into(), true, cx),
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn pick_path(
        &mut self,
        path: PathBuf,
        kind: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
        accept: impl Fn(&mut House, String, &mut Window, &mut Context<House>) + 'static,
    ) {
        if self.picking {
            return;
        }
        self.picking = true;
        let page = self.page.clone();
        let pet = self.state["id"].clone();
        let kind = Kind::parse(kind);
        let task = cx.background_executor().spawn(async move { kind.read(&path) });
        cx.spawn_in(w, async move |weak, cx| {
            let answer = task.await;
            let _ = weak.update_in(cx, |this, w, cx| {
                this.picking = false;
                cx.notify();
                if this.page != page || this.state["id"] != pet {
                    return;
                }
                match answer {
                    Ok((name, data)) => {
                        this.picked_name = name;
                        accept(this, data, w, cx);
                    }
                    Err(error) => this.notice(error.to_string(), true, cx),
                }
            });
        })
        .detach();
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_import_compatible_types_within_the_file_limit() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("宠物.LITEPET");
        std::fs::write(&file, b"abcd").unwrap();
        assert!(Kind::Image.read(&file).is_err());
        let (name, data) = Kind::Pet.read(&file).unwrap();
        assert_eq!(name, "宠物.LITEPET");
        assert_eq!(data, "data:application/zip;base64,YWJjZA==");
        std::fs::File::create(&file)
            .unwrap()
            .set_len(crate::packages::MAX_PACKAGE as u64 + 1)
            .unwrap();
        assert!(Kind::Pet.read(&file).is_err());
    }
}
