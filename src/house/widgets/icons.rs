//! Themeable vector icons. Keep application glyphs in a namespace separate
//! from the GPUI Component icons used by the editor, menus and popovers.
use gpui::{AnyElement, AssetSource, Hsla, SharedString, Svg, prelude::*, px, svg};
use std::borrow::Cow;

pub(crate) struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        if path.starts_with("litepet/") {
            return Ok(local_bytes(path).map(Cow::Borrowed));
        }
        gpui_kit_assets::Assets.load(path)
    }

    fn list(&self, prefix: &str) -> gpui::Result<Vec<SharedString>> {
        let mut assets = gpui_kit_assets::Assets.list(prefix)?;
        assets.extend(
            LOCAL_PATHS
                .iter()
                .copied()
                .filter(|path| path.starts_with(prefix))
                .map(SharedString::new_static),
        );
        Ok(assets)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Glyph {
    pub(super) label: &'static str,
    path: &'static str,
}

impl Glyph {
    pub(super) fn svg(self, size: f32, color: Hsla) -> Svg {
        svg()
            .path(SharedString::new_static(self.path))
            .size(px(size))
            .flex_shrink_0()
            .text_color(color)
    }
}

pub(crate) fn icon(name: &str, size: f32, color: Hsla) -> AnyElement {
    glyph(name).svg(size, color).into_any_element()
}

macro_rules! stroke {
    ($path:literal) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.68" stroke-linecap="round" stroke-linejoin="round"><path d=""#,
            $path,
            r#""/></svg>"#
        ).as_bytes()
    };
}

macro_rules! catalog {
    ($($name:literal => $label:literal, $bytes:expr;)*) => {
        const LOCAL_PATHS: &[&str] = &[$(concat!("litepet/", $name, ".svg")),*];

        fn local_bytes(path: &str) -> Option<&'static [u8]> {
            match path {
                $(concat!("litepet/", $name, ".svg") => Some($bytes),)*
                _ => None,
            }
        }

        fn local(name: &str) -> Option<Glyph> {
            match name {
                $($name => Some(Glyph { label: $label, path: concat!("litepet/", $name, ".svg") }),)*
                _ => None,
            }
        }
    }
}

catalog! {
    "plus" => "添加", stroke!("M12 5v14M5 12h14");
    "check" => "确认", stroke!("M4 12l5 5L20 6");
    "x" => "关闭", stroke!("M6 6l12 12M6 18L18 6");
    "circle" => "圆形", stroke!("M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0Z");
    "home" => "首页", stroke!("M3 10l9-7 9 7v9q0 2-2 2h-4v-7H9v7H5q-2 0-2-2Z");
    "image" => "图片", stroke!("M5 3h14q2 0 2 2v14q0 2-2 2H5q-2 0-2-2V5q0-2 2-2ZM3 17l5-5 4 4 4-6 5 6M9 8a1.3 1.3 0 1 1-2.6 0A1.3 1.3 0 0 1 9 8Z");
    "sparkles" => "灵感", stroke!("M10.5 4c.5 6 2.5 8 8 8-5.5.5-7.5 2.5-8 8-.5-5.5-2-7.5-8-8 6 0 7.5-2 8-8ZM19 2v5m-2.5-2.5h5M5 18v4m-2-2h4");
    "wand" => "创建宠物", stroke!("M3.4 17.6 14.2 6.8l3 3-10.8 10.8c-.6.6-1.4.6-2 0l-1-1a1.4 1.4 0 0 1 0-2Zm7.7-7.7 3 3M5.8 3v5.6M3 5.8h5.6M18 14.5v5m-2.5-2.5h5M19.4 2.6v3.6m-1.8-1.8h3.6");
    "edit" => "编辑", stroke!("m4 16 12-12q1-1 2 0l2 2q1 1 0 2L8 20l-5 1ZM14 6l4 4");
    "trash" => "删除", stroke!("M3.4 6.3h17.2M9 6.1V4.3c0-.9.5-1.4 1.4-1.4h3.2c.9 0 1.4.5 1.4 1.4v1.8M5.4 6.5l.9 12.3a2.4 2.4 0 0 0 2.5 2.3h6.4a2.4 2.4 0 0 0 2.5-2.3l.9-12.3M10 10.2l.2 7m3.8-7-.2 7");
    "play" => "播放", stroke!("M7 4v16l13-8Z");
    "pause" => "暂停", stroke!("M8 5v14M16 5v14");
    "arrow" => "向右", stroke!("M4 12h16m-7-7 7 7-7 7");
    "chevron" => "展开", stroke!("m9 6 6 6-6 6");
    "arrowLeft" => "返回", stroke!("M20 12H4m7-7-7 7 7 7");
    "refresh" => "刷新", stroke!("M20 6v5h-5M4 18v-5h5M20 11a8 8 0 0 0-14-4M4 13a8 8 0 0 0 14 4");
    "wallpaper" => "桌面壁纸", stroke!("M6 19.4h12M9 16.7v2.7m6-2.7v2.7M4.7 3.9h14.6a2.2 2.2 0 0 1 2.2 2.2v8.4a2.2 2.2 0 0 1-2.2 2.2H4.7a2.2 2.2 0 0 1-2.2-2.2V6.1a2.2 2.2 0 0 1 2.2-2.2ZM2.8 14l4.3-4 3.4 2.9 5.4-5.3 5.5 5.2M7.7 7.5h.1");
    "settings" => "设置", stroke!("M5 3v10m0 5.6V21M12 3v2.7m0 5.6V21M19 3v8.5m0 5.6V21M7.55 15.8a2.55 2.55 0 1 1-5.1 0 2.55 2.55 0 1 1 5.1 0ZM14.55 8.5a2.55 2.55 0 1 1-5.1 0 2.55 2.55 0 1 1 5.1 0ZM21.55 14.3a2.55 2.55 0 1 1-5.1 0 2.55 2.55 0 1 1 5.1 0Z");
    "upload" => "导入", stroke!("M12 16V3m-5 5 5-5 5 5M4 15v5h16v-5");
    "download" => "导出", stroke!("M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4");
    "heart" => "喜欢", stroke!("M12 21C9 18 2 14 2 8.5 2 2 9 1 12 7 15 1 22 2 22 8.5 22 14 15 18 12 21Z");
    "paw" => "桌面宠物", stroke!("M12 11.1c-2.4 0-3.4 1.6-5.2 3.7-1.4 1.7-2 3.4-.8 4.9 1.6 2.1 4 .2 6 .2s4.4 1.9 6-.2c1.2-1.5.6-3.2-.8-4.9-1.8-2.1-2.8-3.7-5.2-3.7ZM6.4 10.2c.5 1.4.1 2.6-1 3-1 .4-2.2-.4-2.8-1.8s-.1-2.7.9-3.1c1.1-.4 2.4.5 2.9 1.9ZM10.8 5.9c.2 1.7-.5 3-1.8 3.2S6.7 8.2 6.5 6.5s.5-3.1 1.7-3.2 2.4 1 2.6 2.6ZM13.2 5.9c-.2 1.7.5 3 1.8 3.2s2.3-.9 2.5-2.6-.5-3.1-1.7-3.2-2.4 1-2.6 2.6ZM17.6 10.2c-.5 1.4-.1 2.6 1 3 1 .4 2.2-.4 2.8-1.8s.1-2.7-.9-3.1-2.4.5-2.9 1.9Z");
    "eye" => "查看", stroke!("M2 12C6 3 18 3 22 12c-4 9-16 9-20 0Zm13 0a3 3 0 1 1-6 0 3 3 0 1 1 6 0Z");
    "info" => "详情", stroke!("M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0ZM12 11v6m0-10v.1");
    "brush" => "外观", stroke!("M8.4 13.7C11 9.8 17.4 3 20.3 3c.9 0 1.2.8.7 2.1-1.1 3-6.1 8.6-10.3 11.1m-2.3-2.5 2.3 2.5M2.6 20.4c2.4-1.6.9-4.4 3.7-6.1 2.2-1.4 5.6.9 4.5 3.9-.9 2.7-4.8 3.6-8.2 2.2Z");
    "chat" => "对话", stroke!("M21.4 11.3c0 4.7-4.2 8.4-9.4 8.4-1.3 0-2.6-.2-3.8-.7l-5.5 2 1.6-5C3.2 14.7 2.6 13 2.6 11.3c0-4.6 4.2-8.3 9.4-8.3s9.4 3.7 9.4 8.3ZM7.9 11.4h.3m3.65 0h.3m3.65 0h.3");
    "book" => "记忆与日记", stroke!("M6.8 3.1h11.4c1 0 1.7.7 1.7 1.7v14.9c0 .7-.5 1.2-1.2 1.2H6.8a2.7 2.7 0 0 1-2.7-2.7V5.8a2.7 2.7 0 0 1 2.7-2.7ZM4.1 18.2c0-1.5 1.2-2.7 2.7-2.7h13.1M9 3.3v7.9l2.8-2.1 2.8 2.1V3.3");
    "game" => "小游戏", stroke!("M8 5.5h8c3 0 4.3 2.6 5 6.2l.7 4.7c.4 3-2.3 4.1-4.1 2.1l-2.2-2.7H8.6l-2.2 2.7c-1.8 2-4.5.9-4.1-2.1l.7-4.7c.7-3.6 2-6.2 5-6.2ZM8.2 8.6v4.5M6 10.85h4.4m4.5.8h.3m2.3-2.2h.3");
    "clock" => "专注与提醒", stroke!("M21.2 12a9.2 9.2 0 1 1-18.4 0 9.2 9.2 0 1 1 18.4 0ZM12 6.5V12l3.6 2.2");
    "habits" => "动作习惯", stroke!("M8 3v4m8-4v4M3 10h18M5 5h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2V7q0-2 2-2Zm4 10 2 2 4-4");
    "gallery" => "宠物图鉴", stroke!("M4 4h6v6H4Zm10 0h6v6h-6ZM4 14h6v6H4Zm10 0h6v6h-6Z");
    "family" => "小伙伴", stroke!("M12 7.8a3.65 3.65 0 1 1-7.3 0 3.65 3.65 0 1 1 7.3 0ZM2.3 19.9v-1.2c0-2.5 2.3-4.2 5.9-4.2s6.2 1.7 6.2 4.2v1.2M15.5 4.3a3.65 3.65 0 0 1 0 7.1m2.3 3.3c2.4.5 3.9 1.9 3.9 4.1v1.1");
    "moon" => "休息", stroke!("M20.9 14.9A9.3 9.3 0 0 1 9.1 3.1a9.15 9.15 0 1 0 11.8 11.8Z");
    "send" => "发送", stroke!("M3 4l18 8-18 8 3-8Zm3 8h15");
    "locate" => "定位", stroke!("M12 2v3m0 14v3M2 12h3m14 0h3M19 12a7 7 0 1 1-14 0 7 7 0 0 1 14 0Zm-5 0a2 2 0 1 1-4 0 2 2 0 0 1 4 0Z");
    "search" => "搜索", stroke!("M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0Zm-2 5 6 6");
    "star" => "收藏", stroke!("m12 2 3 6.4 7 .9-5 4.9 1.2 7-6.2-3.3-6.2 3.3 1.2-7-5-4.9 7-.9z");
    "fish" => "小鱼", stroke!("M5 12C8 7 14 5 21 12c-7 7-13 5-16 0ZM5 12 2 8v8Zm11-.4h.1");
    "power" => "电源", stroke!("M12 3v10M7 6a8 8 0 1 0 10 0");
    "flame" => "活力", stroke!("M12 2c1 7-8 8-7 14 2 8 14 7 14-2 0-2-1-5-3-6 0 2-1 3-2 3 1-3 1-5-2-9Z");
    "sun" => "日间", stroke!("M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0ZM12 1v3m0 16v3M1 12h3m16 0h3M4 4l2 2m12 12 2 2M4 20l2-2M18 6l2-2");
    "desktop" => "桌面", stroke!("M3 4h18v13H3ZM12 17v4m-5 0h10");
    "hermes" => "Hermes", stroke!("M4 17h16M6 17v-3a6 6 0 0 1 12 0v3M6 13C3 12 2 9 2 5l7 4M18 13c3-1 4-4 4-8l-7 4M10 20h4");
    "save" => "保存", stroke!("M4 3h12l5 5v12a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V4q0-1 1-1ZM7 3v6h9V3M7 21v-8h10v8");
    "stop" => "停止", stroke!("M6 4h12q2 0 2 2v12q0 2-2 2H6q-2 0-2-2V6q0-2 2-2Z");
    "pin" => "置顶", stroke!("M9 3h6m-5 1-1 7-3 3v1h12v-1l-3-3-1-7M12 15v6");
    "lock" => "锁定", stroke!("M7 10V7a5 5 0 1 1 10 0v3M6 10h12q2 0 2 2v7q0 2-2 2H6q-2 0-2-2v-7q0-2 2-2ZM12 14v3");
    "unlock" => "解锁", stroke!("M7 10V7a5 5 0 0 1 10 0M6 10h12q2 0 2 2v7q0 2-2 2H6q-2 0-2-2v-7q0-2 2-2ZM12 14v3");
    "volume" => "声音", stroke!("M3 9h4l6-5v16l-6-5H3ZM16 9q3 3 0 6M19 6q6 6 0 12");
    "mute" => "静音", stroke!("M3 9h4l6-5v16l-6-5H3ZM17 10l5 5m0-5-5 5");
    "brain" => "大脑", stroke!("M12 5a3 3 0 0 0-6 1 4 4 0 0 0-2 7 4 4 0 0 0 2 6 3.2 3.2 0 0 0 6-1ZM12 5a3 3 0 0 1 6 1 4 4 0 0 1 2 7 4 4 0 0 1-2 6 3.2 3.2 0 0 1-6-1ZM6 6q0 3 3 3m9-3q0 3-3 3M4 13q3-1 4 2m12-2q-3-1-4 2");

    // Existing Codicon and Tabler artwork and licenses live under assets/buttons.
    "chrome-close" => "关闭", include_bytes!("../../../assets/chrome/chrome-close.svg");
    "chrome-maximize" => "最大化", include_bytes!("../../../assets/chrome/chrome-maximize.svg");
    "chrome-minimize" => "最小化", include_bytes!("../../../assets/chrome/chrome-minimize.svg");
    "chrome-restore" => "还原", include_bytes!("../../../assets/chrome/chrome-restore.svg");
    "layout-sidebar-left" => "展开或收起侧栏", include_bytes!("../../../assets/chrome/layout-sidebar-left.svg");
    "settings-gear" => "设置", include_bytes!("../../../assets/chrome/settings-gear.svg");
    "codicon-search" => "搜索", include_bytes!("../../../assets/chrome/search.svg");
    "comment-discussion" => "对话", include_bytes!("../../../assets/buttons/comment-discussion.svg");
    "ellipsis" => "更多操作", include_bytes!("../../../assets/buttons/ellipsis.svg");
    "message-question" => "提问", include_bytes!("../../../assets/buttons/message-question.svg");
    "pet-fish" => "小鱼", include_bytes!("../../../assets/buttons/pet-fish.svg");
}

macro_rules! kit {
    ($name:literal, $label:literal) => {
        Glyph {
            path: concat!("icons/", $name, ".svg"),
            label: $label,
        }
    };
}

pub(super) fn glyph(name: &str) -> Glyph {
    if let Some(icon) = local(name) {
        return icon;
    }
    let name = name.strip_prefix("codicon-").unwrap_or(name);
    match name {
        "user" | "person" | "account" | "profile" => kit!("user", "用户"),
        "robot" | "bot" | "hubot" => kit!("bot", "助手"),
        "chevron-left" | "chevronLeft" => kit!("chevron-left", "上一项"),
        "chevron-down" | "chevronDown" | "down" => kit!("chevron-down", "展开"),
        "chevron-up" | "chevronUp" | "up" => kit!("chevron-up", "收起"),
        "arrow-down" | "arrowDown" => kit!("arrow-down", "向下"),
        "arrow-up" | "arrowUp" => kit!("arrow-up", "向上"),
        "minus" | "remove" => kit!("minus", "减少"),
        "copy" | "files" => kit!("copy", "复制"),
        "menu" | "three-bars" => kit!("menu", "菜单"),
        "bell" | "notification" => kit!("bell", "提醒"),
        "eye-closed" | "eye-off" | "eyeOff" => kit!("eye-off", "隐藏"),
        "external-link" | "externalLink" | "link-external" => kit!("external-link", "在外部打开"),
        "folder" => kit!("folder", "文件夹"),
        "folder-open" | "folderOpen" => kit!("folder-open", "打开文件夹"),
        "file" | "file-text" => kit!("file-text", "文件"),
        "warning" | "alert" => kit!("triangle-alert", "警告"),
        "error" | "circle-alert" => kit!("circle-alert", "错误"),
        "check-circle" | "circle-check" => kit!("circle-check", "完成"),
        "help" | "question" => kit!("circle-alert", "帮助"),
        "calendar" => kit!("calendar", "日历"),
        "palette" | "color-mode" => kit!("palette", "配色"),
        "globe" => kit!("globe", "网络"),
        "undo" | "discard" => kit!("undo", "撤销"),
        "redo" => kit!("redo", "重做"),
        "cpu" | "chip" => kit!("cpu", "处理器"),
        "loading" | "loader" => kit!("loader-circle", "加载中"),
        "terminal" => kit!("square-terminal", "终端"),
        key => {
            let alias = match key {
                "gear" => "settings-gear",
                "close" | "clear" => "x",
                "add" | "new-file" => "plus",
                "delete" => "trash",
                "pencil" => "edit",
                "arrow-left" | "back" => "arrowLeft",
                "arrow-right" | "arrowRight" => "arrow",
                "chevron-right" | "chevronRight" => "chevron",
                "sidebar" | "panel-left" => "layout-sidebar-left",
                "minimize" | "window-minimize" => "chrome-minimize",
                "maximize" | "window-maximize" => "chrome-maximize",
                "restore" | "window-restore" => "chrome-restore",
                "window-close" => "chrome-close",
                "more" | "kebab-horizontal" => "ellipsis",
                "users" | "people" => "family",
                "comment" | "message" => "chat",
                "import" | "cloud-upload" => "upload",
                "export" | "cloud-download" => "download",
                "sparkle" | "magic" => "sparkles",
                "sync" | "reload" => "refresh",
                "target" | "location" => "locate",
                "gamepad" => "game",
                "watch" | "history" => "clock",
                "paintcan" => "brush",
                "play-circle" => "play",
                "feedback" => "message-question",
                _ => key,
            };
            local(alias).unwrap_or_else(|| local("sparkles").unwrap())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_local_and_paths_are_whitelisted() {
        let names = Assets.list("litepet/").unwrap();
        assert_eq!(names.len(), LOCAL_PATHS.len());
        for path in names {
            assert!(Assets.load(&path).unwrap().is_some_and(|bytes| !bytes.is_empty()));
        }
        for name in ["user", "codicon-chevron-down", "hermes", "settings-gear", "copy"] {
            assert!(Assets.load(glyph(name).path).unwrap().is_some(), "{name}");
        }
        assert!(Assets.load("litepet/../other.svg").unwrap().is_none());
        assert_eq!(glyph("unsupported").path, glyph("sparkles").path);
    }
}
