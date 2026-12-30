//! Wallpaper preferences use the live desktop's options, but the preview
//! has its own native scene. Selecting artwork never enables the desktop.
use super::*;
use std::time::Instant;

mod geometry;
mod grips;
mod groups;
mod preview;
mod sample;
mod weather;
mod widgets;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Pane {
    #[default]
    Play,
    Weather,
    Groups,
    Widgets,
}
impl Pane {
    fn key(self) -> &'static str {
        match self {
            Self::Play => "play",
            Self::Weather => "weather",
            Self::Groups => "organizer",
            Self::Widgets => "widgets",
        }
    }
}

#[derive(Clone, Copy)]
struct Columns {
    visual: f32,
    options: f32,
    gap: f32,
    narrow: bool,
    stacked: bool,
}

impl Columns {
    fn new(width: f32) -> Self {
        let narrow = width <= 760.;
        let stacked = width <= 580.;
        let gap = if narrow { 10. } else { 16. };
        let options = if stacked {
            width
        } else if narrow {
            ((width - gap) * 1.1 / 2.1).round()
        } else {
            ((width - gap) / 2.22).round()
        };
        let visual = if stacked {
            width.min(440.)
        } else {
            width - gap - options
        };
        Self {
            visual,
            options,
            gap,
            narrow,
            stacked,
        }
    }
    fn inner(self) -> f32 {
        self.options - 32.
    }
}

// Both panes share the same body height, including the fixed forecast row.
const BODY: f32 = 321.;

fn rule(p: Palette) -> Hsla {
    p.line.opacity(if p.dark { 0.62 } else { 0.46 })
}

fn section(p: Palette) -> Div {
    row()
        .w_full()
        .justify_between()
        .min_h(px(36.))
        .py(px(4.))
        .when(p.scene, |r| {
            r.px(px(12.))
                .py(px(9.))
                .rounded(px(8.))
                .bg(p.surface.opacity(0.84))
        })
}

fn segmented(p: Palette) -> Div {
    row()
        .rounded(px(7.))
        .gap(px(3.))
        .p(px(3.))
        .bg(p.ink.opacity(if p.dark { 0.11 } else { 0.045 }))
}

fn segment(p: Palette, id: String, caption: &'static str, selected: bool) -> gpui::Stateful<Div> {
    tab(p, id, caption, selected)
        .rounded(px(5.))
        .px_0()
        .py(px(3.))
        .min_h(px(26.))
        .h(px(26.))
        .text_size(px(12.))
        .line_height(px(16.))
        .when(selected, |t| t.text_color(p.link))
}

struct Tile {
    id: String,
    name: String,
    thumb: String,
}

#[derive(Default)]
pub(super) struct State {
    pane: Pane,
    tiles: Arc<[Tile]>,
    draft: Option<Value>,
    sent: Option<Instant>,
    edit_task: Option<gpui::Task<()>>,
    weather: weather::WeatherState,
    groups: groups::GroupState,
    component: usize,
    widget_drag: Option<widgets::Drag>,
}

fn text_at<'a>(value: &'a Value, key: &str, default: &'a str) -> &'a str {
    value[key].as_str().unwrap_or(default)
}

fn enabled(value: &Value, key: &str) -> bool {
    value[key]
        .as_bool()
        .unwrap_or(matches!(key, "follow" | "enabled"))
}

fn selected<'a>(prefs: &'a Value, options: &'a Value) -> &'a str {
    if enabled(options, "follow") {
        text_at(prefs, "theme", "pink")
    } else {
        text_at(options, "theme", "star-train")
    }
}

fn choices(options: &[(&str, &str)]) -> Vec<(String, String)> {
    options
        .iter()
        .map(|(id, name)| (id.to_string(), name.to_string()))
        .collect()
}

fn status(info: &Value, on: bool) -> String {
    if !on {
        return if info["mode"] == "playing" {
            "使用系统背景".into()
        } else {
            "已关闭".into()
        };
    }
    match text_at(info, "mode", "off") {
        "error" if enabled(info, "retry") => "正在重新连接桌面".into(),
        "error" => "暂时无法播放".into(),
        "paused" => match text_at(info, "reason", "user") {
            "inactive" => "屏幕不可用，已暂停",
            "covered" => "窗口铺满屏幕，已暂停",
            "battery" => "使用电池，已暂停",
            "busy" => "电脑正忙，暂时停下",
            _ => "已暂停",
        }
        .to_string(),
        "playing" if info["fallback"] == true => "正在播放 · 已回退至 WebView2".into(),
        "playing" if info["paused"].as_u64().unwrap_or(0) > 0 => "部分屏幕已暂停".into(),
        "playing" if info["screens"].as_u64().unwrap_or(0) > 1 => {
            format!("正在 {} 个屏幕上播放", info["screens"])
        }
        "playing" => "正在播放".into(),
        _ => "正在加载".into(),
    }
}

impl House {
    pub(super) fn receive_wallpaper(
        &mut self,
        event: &str,
        payload: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            "desktopPreviews" => {
                if let Some(cards) = payload.as_array() {
                    self.wallpaper.tiles = cards
                        .iter()
                        .filter_map(|card| {
                            Some(Tile {
                                id: card["id"].as_str()?.into(),
                                name: card["name"].as_str()?.into(),
                                thumb: card["thumb"].as_str()?.to_owned(),
                            })
                        })
                        .collect::<Vec<_>>()
                        .into();
                    if self.page == "wallpaper" {
                        cx.notify();
                    }
                }
            }
            "wallpaperTab" => {
                if let Some(pane) = match payload.as_str() {
                    Some("weather") => Some(Pane::Weather),
                    Some("organizer") => Some(Pane::Groups),
                    Some("widgets") => Some(Pane::Widgets),
                    Some("play") => Some(Pane::Play),
                    _ => None,
                } {
                    self.wp_switch(pane, cx);
                }
            }
            "enter" if self.page == "wallpaper" => {
                if self.wallpaper.tiles.is_empty() {
                    self.send("theme.previews", json!({}));
                }
            }
            "leave" | "closing" if self.page == "wallpaper" => {
                if let Some(size) = self.wallpaper.groups.typed.take() {
                    self.wp_resized(size, window, cx);
                }
                self.wp_flush();
                self.wallpaper.groups.drag = None;
                self.wallpaper.weather.dismiss();
                self.clear_fields("wallpaper.box.");
            }
            "state" => {
                let stored = &self.state["prefs"]["wallpaper"];
                let draft = &mut self.wallpaper;
                if draft.sent.is_some_and(|at| {
                    at.elapsed() > Duration::from_secs(2) || draft.draft.as_ref() == Some(stored)
                }) {
                    draft.sent = None;
                    draft.draft = None;
                }
                if self.page == "wallpaper" {
                    self.wp_weather_state();
                } else {
                    self.wallpaper.groups.drag = None;
                }
            }
            "input" | "submit" if self.page == "wallpaper" => {
                if let Some(key) = payload.as_str().filter(|s| s.starts_with("wallpaper.")) {
                    if key == "wallpaper.note" {
                        let note: String = self.value(key, cx).chars().take(42).collect();
                        self.wp_edit(true, cx, |o| o["widgets"]["note"] = json!(note));
                    } else if key == weather::CITY {
                        self.wp_city_event(event, window, cx);
                    } else {
                        self.wp_group_field(key, event == "submit", window, cx);
                    }
                }
            }
            "error" if self.wallpaper.sent.is_some() => {
                self.wallpaper.draft = None;
                self.wallpaper.sent = None;
            }
            _ => {}
        }
    }

    fn wp_options(&self) -> &Value {
        self.wallpaper
            .draft
            .as_ref()
            .unwrap_or(&self.state["prefs"]["wallpaper"])
    }

    // Keep all fields, including options owned by the desktop host. A single
    // outstanding snapshot prevents a slow reply from undoing a later slider.
    fn wp_edit(&mut self, delayed: bool, cx: &mut Context<Self>, change: impl FnOnce(&mut Value)) {
        let mut next = self.wp_options().clone();
        change(&mut next);
        if !next.is_object() || next == *self.wp_options() {
            return;
        }
        self.wallpaper.draft = Some(next);
        self.wallpaper.sent = None;
        self.wallpaper.edit_task = None;
        if delayed {
            let timer = cx.background_executor().timer(Duration::from_millis(160));
            self.wallpaper.edit_task = Some(cx.spawn(async move |weak, cx| {
                timer.await;
                let _ = weak.update(cx, |house, _| house.wp_flush());
            }));
        } else {
            self.wp_flush();
        }
        cx.notify();
    }
    fn wp_flush(&mut self) {
        if let Some(options) = self.wallpaper.draft.as_ref()
            && self.wallpaper.sent.is_none()
        {
            let message = json!({"options":options});
            self.wallpaper.sent = Some(Instant::now());
            self.send("wallpaper.set", message);
        }
    }

    fn wp_switch(&mut self, pane: Pane, cx: &mut Context<Self>) {
        self.wp_flush();
        if self.wallpaper.pane != pane {
            self.clear_fields("wallpaper.box.");
        }
        self.wallpaper.groups.typed = None;
        self.wallpaper.widget_drag = None;
        self.wallpaper.pane = pane;
        self.wallpaper.groups.drag = None;
        self.wallpaper.weather.dismiss();
        cx.notify();
    }

    pub(super) fn wallpaper_bar(&self, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let options = self.wp_options();
        let info = &self.state["wallpaper"];
        let on = enabled(options, "enabled");
        let failed = info["mode"] == "error";
        let dot = if !on {
            p.muted
        } else if info["mode"] == "playing" {
            p.positive
        } else {
            p.warning
        };
        toolbar(p)
            .flex_wrap()
            .child(
                row()
                    .child(
                        title("桌面壁纸")
                            .text_size(px(16.))
                            .line_height(px(23.))
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(div().size(px(6.)).rounded_full().bg(dot))
                    .child(hint(p, status(info, on)).text_size(px(11.5))),
            )
            .child(
                row()
                    .when(on && !failed, |r| {
                        let caption = if info["manual"] == true {
                            "继续播放"
                        } else if info["mode"] == "paused" {
                            "保持暂停"
                        } else {
                            "暂停播放"
                        };
                        r.child(
                            btn(p, "wall-pause", "")
                                .gap_0()
                                .aria_label(caption)
                                .child(icon(
                                    if info["manual"] == true { "play" } else { "pause" },
                                    14.,
                                    p.ink,
                                ))
                                .child(div().ml(px(5.)).child(caption))
                                .on_click(
                                    cx.listener(|this, _, _, _| this.send("wallpaper.pause", json!({}))),
                                ),
                        )
                    })
                    .child(
                        (if on {
                            btn(p, "wall-power", "")
                                .aria_label("关闭壁纸")
                                .gap_0()
                                .child(icon("power", 14., p.ink))
                                .child(div().ml(px(5.)).child("关闭壁纸"))
                        } else {
                            primary(p, "wall-power", "")
                                .aria_label("应用到桌面")
                                .gap_0()
                                .child(icon("desktop", 14., p.on_primary))
                                .child(div().ml(px(5.)).child("应用到桌面"))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.wp_edit(false, cx, |o| o["enabled"] = json!(!on));
                        })),
                    ),
            )
    }

    pub(super) fn render_wallpaper(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let width = self.content_width(window).max(380.);
        let pane = self.wallpaper.pane;
        let options = self.wp_options().clone();
        let info = &self.state["wallpaper"];
        let failed = info["mode"] == "error";
        let mut content = col().gap(px(12.));
        if failed {
            content = content.child(
                row()
                    .w_full()
                    .p_2()
                    .rounded_md()
                    .bg(p.surface)
                    .child(
                        label(text_at(info, "error", "壁纸暂时无法播放").to_owned())
                            .text_color(p.warning)
                            .flex_1(),
                    )
                    .child(
                        btn(p, "wall-retry", "重试")
                            .on_click(cx.listener(|this, _, _, _| this.send("wallpaper.retry", json!({})))),
                    ),
            );
        }
        let columns = Columns::new(width);
        let strip = segmented(p)
            .w_full()
            .gap(px(5.))
            .h(px(37.))
            .px_0()
            .py_0()
            .flex_none();
        let tabs = self
            .liquid_tabs(
                strip,
                "wallpaper",
                match pane {
                    Pane::Play => 0,
                    Pane::Weather => 1,
                    Pane::Groups => 2,
                    Pane::Widgets => 3,
                },
                cx,
            )
            .children(
                [
                    (Pane::Play, "播放", 0.78),
                    (Pane::Weather, "天气与四季", 1.15),
                    (Pane::Groups, "桌面收纳", 1.),
                    (Pane::Widgets, "组件", 0.68),
                ]
                .into_iter()
                .map(|(id, name, weight)| {
                    let selected = pane == id;
                    tab(p, format!("wall-pane-{}", id.key()), name, selected)
                        .aria_selected(selected)
                        .relative()
                        .w(px((columns.inner() - 15.) * weight / 3.61))
                        .h_full()
                        .px(px(2.))
                        .py_0()
                        .rounded(px(4.))
                        .text_size(px(if columns.narrow { 11.5 } else { 12. }))
                        .font_weight(if selected {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .when(selected, |t| t.text_color(p.link))
                        .on_click(cx.listener(move |this, _, _, cx| this.wp_switch(id, cx)))
                }),
            );
        let settings = match pane {
            Pane::Play => self.wp_playback(&options, window, cx),
            Pane::Weather => self.wp_conditions(&options, window, cx),
            Pane::Groups => self.wp_groups(&options, window, cx),
            Pane::Widgets => self.wp_widgets(&options, window, cx),
        };
        let visual = self.wp_preview(columns.visual, false, window, cx);
        let controls = card(p)
            .w(px(columns.options))
            .flex_none()
            .px(px(15.))
            .py(px(5.))
            .gap_0()
            .rounded(px(12.))
            .child(tabs)
            .child(settings);
        if columns.stacked {
            content = content.child(col().items_center().gap(px(10.)).child(visual).child(controls));
        } else {
            content = content.child(
                row()
                    .w_full()
                    .gap(px(columns.gap))
                    .items_center()
                    .child(visual)
                    .child(controls),
            );
        }
        content.child(self.wp_gallery(width, cx))
    }

    fn wp_toggle(
        &self,
        id: &'static str,
        name: &'static str,
        checked: bool,
        cx: &mut Context<Self>,
        action: impl Fn(&mut House, bool, &mut Context<House>) + 'static,
    ) -> Div {
        let p = self.theme;
        row()
            .w_full()
            .justify_between()
            .min_h(px(30.))
            .child(label(name))
            .child(
                toggle(p, format!("wall-{id}"), checked)
                    .aria_label(name)
                    .on_click(cx.listener(move |this, _, _, cx| action(this, !checked, cx))),
            )
    }

    fn wp_playback(&mut self, o: &Value, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let organizer = enabled(o, "organizer");
        let target = text_at(o, "target", "primary");
        let effective = if organizer && target == "span" {
            "all"
        } else {
            target
        };
        let mut ranges = vec![("primary", "仅主屏幕"), ("all", "每个屏幕")];
        if !organizer {
            ranges.push(("span", "跨屏铺满"));
        }
        let display = self.select(
            "wallpaper.target",
            effective,
            choices(&ranges),
            window,
            cx,
            |this, choice, _, cx| {
                this.wp_edit(false, cx, |o| o["target"] = json!(choice));
            },
        );
        let preset = text_at(o, "quality", "standard");
        let compact = Columns::new(self.content_width(window)).narrow;
        let renderer = self.select(
            "wallpaper.renderer",
            if enabled(o, "experimental_wgpu") {
                "wgpu"
            } else {
                "webview2"
            },
            choices(&[("webview2", "WebView2"), ("wgpu", "wgpu（实验性）")]),
            window,
            cx,
            |this, choice, _, cx| {
                this.wp_edit(false, cx, |o| o["experimental_wgpu"] = json!(choice == "wgpu"));
            },
        );
        let follow = enabled(o, "follow");
        let mut rows = col().gap_0().justify_between().h(px(BODY));
        let toggle_row = |caption: &'static str, id: &'static str, value: bool, cx: &mut Context<House>| {
            let title = label(caption).flex_1();
            row()
                .w_full()
                .min_h(px(34.))
                .justify_between()
                .child(title)
                .child(
                    toggle(p, format!("wall-{id}"), value)
                        .aria_label(caption)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let current = this.state["prefs"]["theme"].clone();
                            this.wp_edit(false, cx, |o| {
                                if id == "follow" && value {
                                    o["theme"] = current;
                                }
                                o[id] = json!(!value);
                            });
                        })),
                )
        };
        let levels = self
            .liquid_tabs(
                segmented(p).p(px(2.)).gap(px(2.)),
                "quality",
                match preset {
                    "eco" => 0,
                    "high" => 2,
                    _ => 1,
                },
                cx,
            )
            .children(
                [("eco", "节能"), ("standard", "标准"), ("high", "高清")]
                    .into_iter()
                    .map(|(value, text)| {
                        segment(p, format!("wall-quality-{value}"), text, preset == value)
                            .px(px(if compact { 7. } else { 10. }))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.wp_edit(false, cx, |o| o["quality"] = json!(value));
                            }))
                    }),
            );
        let detail = match preset {
            "eco" => "最高 12 帧，节省电量和显卡资源",
            "high" => "最高 30 帧，优先保留画面细节",
            _ => "最高 24 帧，适合日常使用",
        };
        rows = rows
            .child(toggle_row("跟随外观主题", "follow", follow, cx))
            .child(sep(p).bg(rule(p)))
            .child(
                row()
                    .w_full()
                    .min_h(px(44.))
                    .justify_between()
                    .child(
                        row()
                            .child(label("显示范围"))
                            .when(organizer && target == "span", |r| {
                                r.child(hint(p, "整理期间").text_size(px(11.)))
                            }),
                    )
                    .child(div().w(px(139.)).child(display)),
            )
            .child(sep(p).bg(rule(p)))
            .child(
                row()
                    .w_full()
                    .min_h(px(44.))
                    .justify_between()
                    .child(label("渲染方式"))
                    .child(div().w(px(139.)).child(renderer)),
            )
            .child(sep(p).bg(rule(p)))
            .child(
                col()
                    .justify_center()
                    .min_h(px(62.))
                    .gap(px(2.))
                    .child(
                        row()
                            .w_full()
                            .justify_between()
                            .child(label("播放质量"))
                            .child(levels),
                    )
                    .child(hint(p, detail).text_size(px(11.)).line_height(px(16.))),
            );
        for (key, caption) in [
            ("interactive", "鼠标互动"),
            ("pause_covered", "窗口铺满屏幕时暂停"),
            ("pause_battery", "使用电池时暂停"),
            ("pause_busy", "打开文件或电脑繁忙时暂停"),
        ] {
            rows = rows
                .child(sep(p).bg(rule(p)))
                .child(toggle_row(caption, key, enabled(o, key), cx));
        }
        rows
    }

    fn wp_gallery(&mut self, width: f32, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let tiles = self.wallpaper.tiles.clone();
        let active = selected(&self.state["prefs"], self.wp_options()).to_string();
        let mut gallery = col().gap(px(12.)).child(
            section(p)
                .justify_between()
                .child(
                    label("壁纸库")
                        .text_size(px(13.5))
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .when(!tiles.is_empty(), |r| {
                    r.child(hint(p, format!("{} 款", tiles.len())))
                }),
        );
        if tiles.is_empty() {
            return gallery.child(
                btn(p, "wall-fetch", "加载壁纸")
                    .on_click(cx.listener(|this, _, _, _| this.send("theme.previews", json!({})))),
            );
        }
        let n = if width <= 580. {
            3
        } else if width <= 760. {
            4
        } else {
            5
        };
        let tile_width = (width - 12. * (n - 1) as f32) / n as f32;
        for chunk in tiles.chunks(n) {
            let mut group = row().w_full().gap(px(12.));
            for tile in chunk {
                let key = tile.id.clone();
                let checked = key == active;
                let picture = self.picture_cover(&tile.thumb, tile_width - 8., (tile_width - 8.) / 1.84);
                let image_box = div()
                    .relative()
                    .rounded_md()
                    .overflow_hidden()
                    .child(picture)
                    .child(
                        div()
                            .absolute()
                            .inset(px(-5.))
                            .border(px(5.))
                            .rounded(px(10.))
                            .border_color(p.surface),
                    )
                    .when(checked, |b| {
                        b.child(
                            div()
                                .absolute()
                                .top(px(6.))
                                .right(px(6.))
                                .size(px(17.))
                                .shadow_xs()
                                .rounded_full()
                                .flex()
                                .justify_center()
                                .items_center()
                                .bg(p.primary)
                                .child(icon("check", 12., p.on_primary)),
                        )
                    });
                group = group.child(
                    col()
                        .id(SharedString::from(format!("wall-artwork-{key}")))
                        .role(gpui::Role::Button)
                        .aria_label(SharedString::from(tile.name.clone()))
                        .focusable()
                        .tab_stop(true)
                        .focus_visible(move |style| style.border_color(p.link))
                        .w(px(tile_width))
                        .flex_none()
                        .gap(px(6.))
                        .p(px(3.))
                        .pb(px(6.))
                        .rounded_lg()
                        .border_1()
                        .border_color(if checked { p.link } else { p.soft_line() })
                        .when(checked, |t| {
                            t.shadow(vec![gpui::BoxShadow {
                                color: p.link,
                                offset: point(px(0.), px(0.)),
                                spread_radius: px(1.),
                                blur_radius: px(0.),
                                inset: false,
                            }])
                        })
                        .bg(p.surface)
                        .cursor_pointer()
                        .hover(move |style| style.border_color(p.accent))
                        .child(image_box)
                        .child(
                            label(tile.name.clone())
                                .text_size(px(12.))
                                .line_height(px(17.))
                                .when(checked, |l| l.font_weight(FontWeight::SEMIBOLD))
                                .text_color(if checked { p.link } else { p.ink })
                                .text_center(),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.wp_edit(false, cx, |o| {
                                o["theme"] = json!(key);
                                o["follow"] = json!(false);
                            });
                        })),
                );
            }
            gallery = gallery.child(group);
        }
        gallery
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn desktop_and_compact_windows_keep_the_preview_and_controls_side_by_side() {
        // Body widths after navigation and both insets at 1046 and 800.
        for width in [816., 612., 581., 760., 761., 1150.] {
            let c = Columns::new(width);
            assert!(!c.stacked);
            assert!(c.visual >= 260.);
            assert!(c.inner() >= 265.);
            assert_eq!(c.visual + c.options + c.gap, width);
        }
        assert!(Columns::new(570.).stacked);
    }
}
