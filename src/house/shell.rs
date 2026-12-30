use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use gpui::{ExternalPaths, KeyDownEvent, MouseButton, WindowControlArea};
use gpui_component::tooltip::Tooltip;
use std::sync::LazyLock;

static BADGE: LazyLock<String> = LazyLock::new(|| {
    format!(
        "data:image/png;base64,{}",
        STANDARD.encode(include_bytes!("../../assets/head.png"))
    )
});

pub(super) const ROUTES: &[(&str, &str, &str, &str)] = &[
    ("home", "paw", "桌面宠物", "陪伴 大小 桌面显示 喂养"),
    ("themes", "brush", "外观", "背景 主题 透明度"),
    (
        "wallpaper",
        "wallpaper",
        "桌面壁纸",
        "动态壁纸 壁纸引擎 天气 季节 四季 时段 桌面收纳 桌面整理 图标 格子 定位 组件 时钟 便笺 日历 系统状态 wgpu WebView2 实验性 渲染",
    ),
    ("chat", "chat", "宠物对话", "聊天 文件 消息"),
    ("studio", "wand", "创建宠物", "新建 生图 画风 孵化 图片"),
    ("household", "family", "小伙伴", "家庭 领养"),
    ("memory", "book", "记忆与日记", "记事"),
    ("time", "clock", "专注与提醒", "闹钟 番茄钟 倒计时"),
    ("games", "game", "小游戏", "地主 五子棋"),
    (
        "settings",
        "settings",
        "设置",
        "api key openai 千问 模型服务 启动",
    ),
    ("evolution", "brush", "动作库", "学习 造型 衣柜 换装 动作"),
    ("habits", "habits", "动作习惯", "规则"),
    (
        "gallery",
        "gallery",
        "换宠物",
        "切换宠物 分享 备份 导入 导出 petdex",
    ),
    ("brain", "sparkles", "大脑", "自动汇报 截图 主动感知 隐私"),
    ("persona", "edit", "编辑设定", "名字 性格 称呼 口头禅"),
];

fn train(id: &str) -> bool {
    matches!(id, "sea-train" | "sea-train-night" | "star-train")
}

fn scene(
    id: &str,
    air: &Value,
    effects: bool,
    preview: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    if train(id) {
        scenes::clear(preview, cx);
        litepet_scenery::layer(id, air, effects, preview, window, cx)
    } else {
        litepet_scenery::clear(preview, cx);
        scenes::layer(id, air, effects, preview, window, cx)
    }
}

impl House {
    pub(super) fn clear_scene(preview: bool, cx: &mut App) {
        scenes::clear(preview, cx);
        litepet_scenery::clear(preview, cx);
    }

    fn layer_air(&self, air: &Value, preview: bool) -> Value {
        let mut config = if air.is_object() { air.clone() } else { json!({}) };
        config["busy"] = json!(!preview && self.state["busy"] == true);
        if config["interactive"].is_null() {
            config["interactive"] =
                json!(!preview || self.state["prefs"]["wallpaper"]["interactive"] != false);
        }
        if config["fps"].is_null() {
            config["fps"] = json!(if preview { 24 } else { 30 });
        }
        config
    }

    pub(super) fn scene_preview(
        &self,
        id: &str,
        air: &Value,
        effects: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        scene(
            id,
            &self.layer_air(air, true),
            effects && !self.suspended,
            true,
            window,
            cx,
        )
    }

    fn rail_width(&self, window: &Window) -> f32 {
        if self.compact {
            47.
        } else {
            (f32::from(window.viewport_size().width) * 0.20).clamp(150., 202.)
        }
    }
    pub(super) fn content_width(&self, window: &Window) -> f32 {
        let width = f32::from(window.viewport_size().width);
        let body = width - self.rail_width(window);
        let right = if self.theme.scene && self.page == "home" && width >= 1020. {
            (body - 670.).clamp(14., (0.3 * width).min(390.))
        } else {
            14.
        };
        (body - 14. - right).max(1.)
    }

    fn rail_toggle(&mut self, cx: &mut Context<Self>) {
        self.compact = !self.compact;
        self.send("window.sidebar", json!({"compact":self.compact}));
        cx.notify();
    }

    fn caption(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let hover = p.surface.blend(p.selection.opacity(0.65));
        let action = |id: &'static str, glyph: &'static str, name: &'static str| {
            div()
                .id(id)
                .aria_label(name)
                .role(gpui::Role::Button)
                .focusable()
                .tab_stop(true)
                .flex()
                .items_center()
                .justify_center()
                .h_full()
                .w(px(if id == "rail-toggle" { 41. } else { 37. }))
                .cursor_pointer()
                .focus_visible(|s| s.bg(hover))
                .hover(|s| s.bg(hover))
                .child(emblem(glyph, 19., window, cx))
                .tooltip(move |w, cx| Tooltip::new(name).build(w, cx))
        };
        let page = ROUTES
            .iter()
            .find(|r| r.0 == self.page)
            .map(|r| r.2)
            .unwrap_or("桌面宠物");
        let tab = row()
            .relative()
            .h_full()
            .min_w(px(154.))
            .pl(px(11.))
            .pr(px(13.))
            .gap(px(5.))
            .bg(p.surface.opacity(0.45))
            .child(self.picture(&BADGE, 22., 22.))
            .child(
                label("LitePet")
                    .font_family("Segoe UI")
                    .ml(px(2.))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(icon("chevron", 11., p.ink.opacity(0.60)))
            .child(label(page).text_size(px(12.)))
            .child(
                div()
                    .absolute()
                    .bottom(px(-1.))
                    .left_0()
                    .right_0()
                    .h(px(2.))
                    .bg(p.accent),
            );
        let drag = row()
            .flex_1()
            .h_full()
            .window_control_area(WindowControlArea::Drag)
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, _| this.send("window.menu", json!({}))),
            )
            .child(tab);
        let mode = self.state["wallpaper"]["mode"].as_str();
        let mut bar = row()
            .w_full()
            .h(px(34.))
            .gap_0()
            .flex_shrink_0()
            .bg(if p.scene { p.chrome.opacity(0.68) } else { p.chrome })
            .border_b_1()
            .border_color(if p.scene {
                p.line.opacity(0.55)
            } else {
                p.soft_line()
            })
            .child(
                action("rail-toggle", "layout-sidebar-left", "切换侧栏  Ctrl+B")
                    .on_click(cx.listener(|this, _, _, cx| this.rail_toggle(cx))),
            )
            .child(drag)
            .child(
                action("wallpaper-jump", "wallpaper", "桌面壁纸")
                    .relative()
                    .when(self.page == "wallpaper", |d| d.bg(hover))
                    .when(matches!(mode, Some("playing" | "paused" | "error")), |d| {
                        d.child(
                            div()
                                .absolute()
                                .top(px(5.))
                                .right(px(5.))
                                .rounded_full()
                                .size(px(5.))
                                .bg(if mode == Some("playing") {
                                    p.positive
                                } else {
                                    p.warning
                                }),
                        )
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.go("wallpaper", cx))),
            )
            .child(
                action("jump", "codicon-search", "快速打开  Ctrl+K")
                    .on_click(cx.listener(|this, _, w, cx| this.find_page(w, cx))),
            )
            .child(
                action("pref", "settings-gear", "设置  Ctrl+,")
                    .when(self.page == "settings", |d| d.bg(hover))
                    .on_click(cx.listener(|this, _, _, cx| this.go("settings", cx))),
            );
        let max = window.is_maximized();
        for (id, area, name) in [
            ("chrome-minimize", WindowControlArea::Min, "最小化"),
            (
                if max { "chrome-restore" } else { "chrome-maximize" },
                WindowControlArea::Max,
                if max { "还原" } else { "最大化" },
            ),
            ("chrome-close", WindowControlArea::Close, "收起到托盘"),
        ] {
            let close = matches!(area, WindowControlArea::Close);
            let button = div()
                .id(id)
                .aria_label(name)
                .group(id)
                .h_full()
                .w(px(38.))
                .flex()
                .items_center()
                .justify_center()
                .hover(move |s| s.bg(if close { p.red.opacity(0.15) } else { hover }))
                .active(|s| s.pt(px(2.)))
                .child(emblem(id, 20., window, cx))
                .tooltip(move |w, cx| Tooltip::new(name).build(w, cx))
                .window_control_area(area)
                .on_click(cx.listener(move |this, _, w, cx| {
                    cx.stop_propagation();
                    match area {
                        WindowControlArea::Min => w.minimize_window(),
                        WindowControlArea::Max => w.zoom_window(),
                        WindowControlArea::Close => this.close(w, cx),
                        WindowControlArea::Drag => {}
                    }
                }));
            bar = bar.child(button);
        }
        bar
    }

    fn sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let narrow = self.compact;
        let current = self.target.as_deref().unwrap_or(&self.page);
        let active_index = ROUTES[..10].iter().position(|r| r.0 == current).unwrap_or(0);
        let lens = self.nav_lens(active_index, window, cx);
        let mut rail = col()
            .id("navigation")
            .gap(px(liquid::GAP))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();
        for (index, &(page, glyph, name, _)) in ROUTES[..10].iter().enumerate() {
            if liquid::group_start(index) {
                rail = rail.child(
                    div()
                        .mx(px(6.))
                        .my(px(liquid::RULE_SPACE))
                        .h(px(1.))
                        .bg(p.line.opacity(0.54)),
                );
            }
            let on = index == active_index;
            let tone = if on { p.link } else { p.ink.opacity(0.95) };
            let link = row()
                .id(page)
                .aria_label(name)
                .role(gpui::Role::Button)
                .focusable()
                .tab_stop(true)
                .focus_visible(|s| s.bg(p.selection.opacity(0.48)))
                .h(px(liquid::ROW))
                .w_full()
                .flex_shrink_0()
                .gap(px(8.))
                .px(px(if narrow { 0. } else { 6. }))
                .rounded(px(9.))
                .cursor_pointer()
                .text_color(tone)
                .when(on, |d| d.font_weight(FontWeight::SEMIBOLD))
                .when(!on, |d| d.hover(|s| s.bg(p.surface.opacity(0.38))))
                .child(emblem(glyph, if narrow { 21. } else { 19. }, window, cx))
                .when(!narrow, |d| d.child(label(name).text_size(px(12.))))
                .when(narrow, |d| {
                    d.justify_center()
                        .tooltip(move |w, cx| Tooltip::new(name).build(w, cx))
                })
                .on_click(cx.listener(move |this, _, _, cx| this.go(page, cx)));
            rail = rail.child(link);
        }
        let active = self.state["chatReady"] == true && self.state["prefs"]["ai"] == true;
        let model = if active {
            self.state["prefs"]["chat"]["model"]
                .as_str()
                .unwrap_or("模型服务")
        } else {
            "本地陪伴"
        }
        .to_string();
        let footer = |id: &'static str, name: &'static str| {
            row()
                .id(id)
                .aria_label(name)
                .w_full()
                .h(px(34.))
                .px(px(if narrow { 0. } else { 8. }))
                .gap(px(8.))
                .rounded(px(4.))
                .cursor_pointer()
                .hover(|s| s.bg(p.selection.opacity(0.70)))
                .when(narrow, |d| {
                    d.justify_center()
                        .tooltip(move |w, cx| Tooltip::new(name).build(w, cx))
                })
        };
        col()
            .w(px(self.rail_width(window)))
            .flex_shrink_0()
            .h_full()
            .py(px(9.))
            .px(px(if narrow { 7. } else { 8. }))
            .border_r_1()
            .border_color(p.soft_line())
            .bg(if p.scene {
                p.sidebar.opacity((p.paper.a + 0.06).min(1.))
            } else {
                p.sidebar
            })
            .child(col().flex_1().min_h_0().relative().child(lens).child(rail))
            .child(
                footer("status", "模型服务")
                    .when(!narrow, |s| s.pl(px(11.)).gap(px(10.)))
                    .child(div().flex_shrink_0().size(px(7.)).rounded_full().bg(if active {
                        p.positive
                    } else {
                        p.muted
                    }))
                    .when(!narrow, |d| d.child(hint(p, model).truncate()))
                    .on_click(cx.listener(|this, _, _, cx| this.go("settings", cx))),
            )
            .child(
                footer("tray", "收起到托盘")
                    .child(emblem("moon", 19., window, cx))
                    .when(!narrow, |d| d.child(label("收起到托盘").text_size(px(12.))))
                    .on_click(cx.listener(|this, _, w, cx| this.close(w, cx))),
            )
    }

    fn content(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        if self.page.is_empty() {
            return div().flex_1();
        }
        let header = matches!(
            self.page.as_str(),
            "home" | "evolution" | "habits" | "games" | "household" | "memory" | "time" | "brain" | "gallery"
        )
        .then(|| self.render_pet_header(w, cx));
        let page = match self.page.as_str() {
            "themes" => self.render_themes(w, cx),
            "wallpaper" => self.render_wallpaper(w, cx),
            "chat" | "memory" | "time" => self.render_chat(w, cx),
            "studio" => self.render_studio(w, cx),
            "household" => self.render_household(w, cx),
            "evolution" | "habits" => self.render_evolution(w, cx),
            "games" => self.render_games(w, cx),
            "settings" | "brain" => self.render_settings(w, cx),
            "gallery" => self.render_gallery(w, cx),
            _ => self.render_home(w, cx),
        };
        let chat = self.page == "chat";
        let top = (self.page == "wallpaper").then(|| self.wallpaper_bar(cx));
        let footer = if matches!(self.page.as_str(), "settings" | "brain") {
            self.render_settings_footer(cx)
        } else {
            None
        };
        let container = col()
            .id("main-content")
            .min_h_0()
            .flex_1()
            .when(!chat, |d| d.overflow_y_scroll().track_scroll(&self.scroll))
            .when(chat, |d| {
                d.overflow_hidden()
                    .on_drop(cx.listener(|this, files: &ExternalPaths, _, _| {
                        this.commands
                            .post(Reply::Files(files.paths().iter().take(11).cloned().collect()));
                    }))
            })
            .px(px(14.))
            .child(
                col()
                    .max_w(px(self.content_width(w)))
                    .pt(px(14.))
                    .pb(px(if chat { 16. } else { 18. }))
                    .gap(px(12.))
                    .flex_shrink_0()
                    .when(chat, |d| d.h_full().min_h_0())
                    .children(header)
                    .child(page),
            );
        col()
            .min_w_0()
            .h_full()
            .flex_1()
            .children(top.map(|bar| div().flex_none().w_full().px(px(14.)).pt(px(13.)).child(bar)))
            .child(container)
            .children(footer.map(|f| div().px(px(14.)).pb(px(18.)).w_full().flex_none().child(f)))
    }

    fn keydown(&mut self, event: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if self.picking {
            cx.stop_propagation();
            w.prevent_default();
            return;
        }
        if self.overlay_keys(key, w, cx) {
            cx.stop_propagation();
            w.prevent_default();
            return;
        }
        let mods = key.modifiers;
        if !mods.control || mods.alt || mods.shift || self.overlays.active() {
            return;
        }
        match key.key.as_str() {
            "k" => self.find_page(w, cx),
            "b" => self.rail_toggle(cx),
            "," => self.go("settings", cx),
            "n" if self.page == "studio" => self.studio_shortcut(w, cx),
            "n" => self.go("studio", cx),
            _ => return,
        }
        cx.stop_propagation();
        w.prevent_default();
    }
}

impl Render for House {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.theme;
        let mut root = col()
            .id("litepet")
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(if p.scene { p.bg } else { p.surface })
            .font_family("Microsoft YaHei UI")
            .text_size(px(13.))
            .line_height(px(19.))
            .text_color(p.ink)
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::keydown))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| {
                if e.keystroke.key == "escape" && !this.overlays.active() && !this.picking {
                    this.close(w, cx);
                    cx.stop_propagation();
                }
            }));
        if !self.overlays.full() {
            if p.scene {
                let id = self.colors["id"].as_str().unwrap_or("pink");
                let mut air = self.layer_air(&self.atmosphere, false);
                if self.page == "home" && train(id) {
                    air["panelRight"] = json!(
                        (self.content_width(w) + self.rail_width(w) + 14.)
                            / f32::from(w.viewport_size().width).max(1.)
                    );
                }
                let layer = scene(id, &air, self.effects && !self.suspended, false, w, cx);
                root = root.child(div().absolute().inset_0().overflow_hidden().child(layer));
            }
            root = root.child(self.caption(w, cx)).child(
                row()
                    .gap_0()
                    .w_full()
                    .min_h_0()
                    .flex_1()
                    .child(self.sidebar(w, cx))
                    .child(self.content(w, cx)),
            );
        }
        self.add_overlays(root, w, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_routes_are_unambiguous() {
        let ids: std::collections::HashSet<_> = ROUTES.iter().map(|row| row.0).collect();
        assert_eq!(ROUTES.len(), ids.len());
        assert!(crate::launch::PAGES.iter().all(|page| ids.contains(page)));
    }
}
