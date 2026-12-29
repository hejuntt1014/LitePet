//! A drop is local input. Never forward an OS path through the command bus.
use super::*;
use gpui::ExternalPaths;
use std::path::Path;

const LIMIT: usize = crate::packages::MAX_PACKAGE;
const TOO_LARGE: &str = "宠物文件不能超过 64 MB";
const CHOOSE: &str = "请选择 LitePet 宠物包、Hermes ZIP、透明 PNG 或 WebP 文件";

fn basename(path: &Path) -> String {
    path.file_stem()
        .and_then(|s| s.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("新朋友")
        .chars()
        .take(48)
        .collect()
}

fn validate(path: &Path) -> Result<(), &'static str> {
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or_default();
    if ext.eq_ignore_ascii_case("litebackup") {
        return Err("个人备份请使用「从备份恢复」");
    }
    if !["litepet", "png", "zip", "webp"]
        .iter()
        .any(|e| ext.eq_ignore_ascii_case(e))
    {
        return Err(CHOOSE);
    }
    Ok(())
}

fn checked_size(src: &str, limit: usize) -> Result<(), &'static str> {
    let Some((prefix, encoded)) = src.split_once(',') else {
        return Err(CHOOSE);
    };
    if !prefix.starts_with("data:") || !prefix.ends_with(";base64") || encoded.is_empty() {
        return Err(CHOOSE);
    }
    let padding = if encoded.ends_with("==") {
        2
    } else {
        usize::from(encoded.ends_with('='))
    };
    let bytes = encoded
        .len()
        .div_ceil(4)
        .saturating_mul(3)
        .saturating_sub(padding);
    if bytes > limit {
        return Err(TOO_LARGE);
    }
    Ok(())
}

impl House {
    fn gallery_import(&mut self, src: String, name: String, habits: bool, cx: &mut Context<Self>) {
        if self.page != "gallery" || self.gallery_busy() {
            return;
        }
        if let Err(error) = checked_size(&src, LIMIT) {
            self.toast(error, cx);
            return;
        }
        self.gallery.take = false;
        let mut data = json!({"name":name,"habits":habits});
        data["src"] = Value::String(src);
        self.gallery_submit("gallery.import", data, cx);
    }

    fn gallery_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.gallery_busy() {
            return;
        }
        let take = self.gallery.take;
        let owner = self.state["id"].as_str().unwrap_or_default().to_owned();
        self.pick_file("pet", window, cx, move |this, data, _, cx| {
            if this.state["id"] != owner {
                return;
            }
            let name = basename(Path::new(&this.picked_name));
            this.gallery_import(data, name, take, cx);
        });
    }

    pub(super) fn gallery_drop(
        &mut self,
        paths: &ExternalPaths,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.page != "gallery" {
            return;
        }
        cx.stop_propagation();
        if self.gallery_busy() {
            self.toast("请等待当前宠物导入完成", cx);
            return;
        }
        let [file] = paths.paths() else {
            self.toast("每次请拖入一个宠物文件", cx);
            return;
        };
        if let Err(error) = validate(file) {
            self.toast(error, cx);
            return;
        }
        let name = basename(file);
        let take = self.gallery.take && !self.gallery.online;
        let owner = self.state["id"].as_str().unwrap_or_default().to_owned();
        self.pick_path(file.clone(), "pet", window, cx, move |this, data, _, cx| {
            if this.state["id"] == owner {
                this.gallery_import(data, name.clone(), take, cx);
            }
        });
    }

    pub(super) fn import_card(&self, cx: &Context<Self>) -> Div {
        let p = self.theme;
        let control = if self.gallery_busy() {
            hint(p, "正在导入…").into_any_element()
        } else {
            btn(p, "gallery-import", "选择文件")
                .flex_row_reverse()
                .child(icon("upload", 14., p.ink))
                .on_click(cx.listener(|this, _, window, cx| this.gallery_file(window, cx)))
                .into_any_element()
        };
        col()
            .gap(px(12.))
            .flex_shrink_0()
            .child(
                row()
                    .justify_between()
                    .gap(px(10.))
                    .child(
                        col()
                            .flex_1()
                            .child(heading("导入宠物"))
                            .child(hint(p, "LitePet 宠物包、Hermes ZIP、透明 PNG 或 WebP")),
                    )
                    .child(control),
            )
            .child(row().child(
                habit_check(p, "gallery-take", "同时导入宠物包里的习惯", self.gallery.take).on_click(
                    cx.listener(|this, _, _, cx| {
                        if !this.gallery_busy() {
                            this.gallery.take = !this.gallery.take;
                            cx.notify();
                        }
                    }),
                ),
            ))
            .drag_over::<ExternalPaths>(move |s, _, _, _| s.bg(p.selection).border_color(p.primary))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_import_preserves_a_stem_without_leaking_directories() {
        let path = Path::new("private/小点.雨天.WeBP");
        assert!(validate(path).is_ok());
        assert_eq!(basename(path), "小点.雨天");
        assert!(validate(Path::new("记录.litebackup")).is_err());
        assert!(validate(Path::new("bad.png.txt")).is_err());
        assert!(validate(Path::new("pet.LITEPET")).is_ok());
        assert_eq!(basename(Path::new("")), "新朋友");
    }

    #[test]
    fn data_uri_limits_count_padding_and_refuse_missing_file_data() {
        assert!(checked_size("data:image/png;base64,", 4).is_err());
        assert!(checked_size("https://invalid.example/pet", 4).is_err());
        assert_eq!(
            checked_size("data:application/octet-stream;base64,MTIzNDU=", 4).unwrap_err(),
            TOO_LARGE
        );
        assert!(checked_size("data:application/octet-stream;base64,MTIzNA==", 4).is_ok());
    }
}
