//! Native appearance controls. Only the full-screen preview needs a live scene.
use super::*;

mod selection;
use selection::{Choice, Grid, Selection};

struct Preset {
    id: String,
    name: String,
    colors: Palette,
    thumb: Option<String>,
}

impl Preset {
    fn read(v: &Value) -> Option<Self> {
        Some(Self {
            id: v["id"].as_str()?.to_owned(),
            name: v["name"].as_str()?.to_owned(),
            colors: Palette::from_assets(v, 0),
            thumb: v["thumb"]
                .as_str()
                .filter(|s| s.starts_with("data:image/jpeg;base64,"))
                .map(str::to_owned),
        })
    }
}

#[derive(Default)]
pub(super) struct State {
    catalog: Arc<[Preset]>,
    selection: Selection,
    delay: Option<gpui::Task<()>>,
}

// The simple palettes are represented by a miniature of the house itself.
// Each painted region uses the preset's actual color token.
fn sample(p: Palette, terminal: bool) -> Div {
    fn block(x: f32, y: f32, w: f32, h: f32, color: Hsla) -> Div {
        div()
            .absolute()
            .left(relative(x))
            .top(relative(y))
            .w(relative(w))
            .h(relative(h))
            .rounded(px(3.))
            .bg(color)
    }
    let mut pane = div()
        .absolute()
        .left(relative(0.1))
        .top(relative(0.1))
        .w(relative(if terminal { 0.64 } else { 0.8 }))
        .h(relative(0.8))
        .rounded(px(5.))
        .overflow_hidden()
        .bg(p.surface)
        .border(px(0.6))
        .border_color(p.line)
        .when(terminal, |d| d.opacity(0.93))
        .child(
            block(0., 0., 0.248, 1., p.chrome)
                .rounded_none()
                .border_r(px(0.8))
                .border_color(p.line),
        )
        .child(block(0.03, 0.11, 0.18, 0.09, p.primary));
    for n in 0..4 {
        pane =
            pane.child(block(0.03, 0.27 + 0.171 * n as f32, 0.16, 0.046, p.ink.opacity(0.19)).rounded_none());
    }
    pane.child(block(0.53, 0.12, 0.41, 0.21, p.message))
        .child(block(0.30, 0.43, 0.41, 0.052, p.ink.opacity(0.4)))
        .child(block(0.30, 0.55, 0.32, 0.052, p.ink.opacity(0.21)))
        .child(
            block(0.30, 0.72, 0.64, 0.18, p.bg)
                .border(px(0.6))
                .border_color(p.line),
        )
        .child(block(0.86, 0.755, 0.055, 0.107, p.primary).rounded_full())
}

fn swatches(p: Palette) -> Div {
    let mut colors = row().gap(px(3.)).flex_shrink_0();
    for color in [p.chrome, p.accent, p.primary] {
        colors = colors.child(
            div()
                .size(px(10.))
                .rounded_full()
                .bg(color)
                .border_1()
                .border_color(rgba(0x050d2410)),
        );
    }
    colors
}

impl House {
    pub(super) fn receive_themes(
        &mut self,
        event: &str,
        payload: &Value,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            "previews" => {
                if let Some(all) = payload.as_array() {
                    self.themes.catalog = all.iter().filter_map(Preset::read).collect::<Vec<_>>().into();
                }
            }
            "theme" => self.themes.selection.observe(payload),
            "transparency" => {
                if let Some(n) = payload.as_u64() {
                    self.themes.selection.opacity_ack(n);
                }
            }
            "enter" if self.page == "themes" => {
                self.themes.selection.observe(&self.state["prefs"]);
                if self.themes.catalog.is_empty() {
                    self.send("theme.previews", json!({}));
                }
            }
            "state" if self.page == "themes" => self.themes.selection.observe(&self.state["prefs"]),
            "leave" | "closing" => self.theme_flush(),
            "error" => {
                if let Some(saved) = self.themes.selection.reject() {
                    self.themes.delay = None;
                    self.tint(saved, cx);
                }
            }
            _ => return,
        }
        if self.page == "themes" {
            if matches!(event, "theme" | "transparency") {
                let newest = self.themes.selection.current().transparency;
                let reported = if event == "theme" {
                    payload["transparency"].as_u64()
                } else {
                    payload.as_u64()
                };
                if reported.is_some_and(|v| v != u64::from(newest)) {
                    self.tint(newest, cx);
                }
            }
            cx.notify();
        }
    }

    fn theme_apply_choice(&mut self, next: Choice, cx: &mut Context<Self>) {
        self.themes.delay = None;
        if let Some(message) = self.themes.selection.save(next) {
            self.send("theme.set", message);
        }
        cx.notify();
    }

    fn theme_flush(&mut self) {
        self.themes.delay = None;
        if let Some(message) = self.themes.selection.flush() {
            self.send("theme.set", message);
        }
    }

    fn theme_transparency(&mut self, value: f32, cx: &mut Context<Self>) {
        let percent = self.themes.selection.draft(value);
        self.tint(percent, cx);
        let wait = cx.background_executor().timer(Duration::from_millis(140));
        self.themes.delay = Some(cx.spawn(async move |weak, cx| {
            wait.await;
            let _ = weak.update(cx, |this, _| this.theme_flush());
        }));
        cx.notify();
    }

    fn theme_preview(&mut self, cx: &mut Context<Self>) {
        self.theme_flush();
        self.fullscreen("背景预览", cx, |this, window, cx| {
            let selected = this.themes.selection.current();
            let air = this.atmosphere.clone();
            let motion = selected.effects && !this.suspended;
            let scene = this.scene_preview(&selected.id, &air, motion, window, cx);
            div()
                .size_full()
                .relative()
                .overflow_hidden()
                .bg(this.theme.bg)
                .child(scene)
        });
    }

    fn theme_controls(
        &mut self,
        choice: &Choice,
        scene: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.theme;
        let mut controls = row().flex_wrap().gap(px(10.));
        if scene {
            let slider = self.slider(
                "themes.transparency",
                choice.transparency as f32,
                0.,
                55.,
                1.,
                window,
                cx,
                |this, v, _, cx| this.theme_transparency(v, cx),
            );
            controls = controls
                .child(
                    row()
                        .gap(px(7.))
                        .child(label("面板透明度").text_size(px(12.)))
                        .child(div().w(px(100.)).child(slider))
                        .child(
                            label(format!("{}%", choice.transparency))
                                .w(px(30.))
                                .text_size(px(12.)),
                        ),
                )
                .child(
                    btn(p, "themes.preview", "预览背景")
                        .on_click(cx.listener(|this, _, _, cx| this.theme_preview(cx))),
                );
        }
        controls = controls.child(
            row()
                .gap(px(7.))
                .child(label("动态效果").text_size(px(12.)))
                .child(
                    toggle(p, "themes.motion", choice.effects).on_click(cx.listener(|this, _, _, cx| {
                        let mut choice = this.themes.selection.current();
                        choice.effects = !choice.effects;
                        this.theme_apply_choice(choice, cx);
                    })),
                ),
        );
        toolbar(p)
            .flex_wrap()
            .child(title("主题").text_size(px(15.)).line_height(px(21.75)))
            .child(controls)
    }

    fn theme_wallpaper(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.theme;
        let wallpaper = &self.state["prefs"]["wallpaper"];
        let description = if wallpaper["enabled"] != true {
            "让主题在桌面上播放"
        } else if wallpaper["follow"] == true {
            "已跟随外观"
        } else {
            "独立设置"
        };
        row()
            .id("themes.wallpaper")
            .role(gpui::Role::Button)
            .aria_label("桌面壁纸")
            .focusable()
            .tab_stop(true)
            .focus_visible(move |s| s.border_color(p.link))
            .w_full()
            .flex_none()
            .gap(px(10.))
            .px(px(12.))
            .py(px(10.))
            .rounded(px(8.))
            .border(px(0.6))
            .border_color(p.soft_line())
            .bg(p.paper)
            .cursor_pointer()
            .hover(move |s| s.border_color(p.link))
            .child(icon("wallpaper", 15., p.ink))
            .child(label("桌面壁纸").flex_1())
            .child(hint(p, description).text_size(px(12.)))
            .child(icon("chevron", 15., p.muted))
            .on_click(cx.listener(|this, _, _, cx| {
                this.theme_flush();
                this.go("wallpaper", cx);
            }))
            .into_any_element()
    }

    fn theme_tile(&self, tile: &Preset, grid: &Grid, selected: bool, cx: &mut Context<Self>) -> AnyElement {
        let p = self.theme;
        let color = tile.colors;
        let terminal = tile.id == "terminal";
        let mut art = div()
            .relative()
            .overflow_hidden()
            .w(px(grid.image_width))
            .h(px(grid.image_height))
            .flex_none()
            .rounded(px(6.))
            .bg(color.bg);
        if let Some(src) = tile.thumb.as_deref() {
            let vertical = if tile.id == "winter" { 0.12 } else { 0.39 };
            let photo = self.picture_cover_at(src, grid.image_width, grid.image_height, vertical);
            art = art.child(div().size_full().when(terminal, |d| d.opacity(0.25)).child(photo));
            // The shared photo canvas has a rectangular content mask. Paint
            // only the four corner cutouts so the full crop remains intact.
            art = art.child(
                div()
                    .absolute()
                    .inset(px(-7.))
                    .border(px(7.))
                    .border_color(p.surface)
                    .rounded(px(13.)),
            );
        }
        if tile.thumb.is_none() || terminal {
            art = art.child(sample(color, terminal));
        }
        if selected {
            art = art.child(
                div()
                    .absolute()
                    .top(px(6.))
                    .right(px(6.))
                    .size(px(20.))
                    .rounded_full()
                    .border(px(0.6))
                    .border_color(rgba(0xffffff99))
                    .bg(p.primary)
                    .shadow_sm()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon("check", 14., p.on_primary)),
            );
        }
        let caption = row()
            .w_full()
            .gap(px(6.))
            .justify_between()
            .px(px(5.))
            .pt(px(7.))
            .pb(px(4.))
            .child(
                label(tile.name.clone())
                    .flex_1()
                    .truncate()
                    .text_size(px(12.))
                    .line_height(px(15.6))
                    .when(selected, |text| {
                        text.font_weight(FontWeight::SEMIBOLD).text_color(p.link)
                    }),
            )
            .when(grid.columns > 2, |r| r.child(swatches(color)));
        let id = tile.id.clone();
        col()
            .id(SharedString::from(format!("themes.preset.{id}")))
            .role(gpui::Role::Button)
            .aria_selected(selected)
            .aria_label(SharedString::from(tile.name.clone()))
            .focusable()
            .tab_stop(true)
            .focus_visible(move |s| s.border_color(p.link))
            .w(px(grid.width))
            .flex_none()
            .p(px(if selected { 2.4 } else { 3.4 }))
            .rounded(px(9.))
            .border(px(if selected { 1.6 } else { 0.6 }))
            .bg(p.surface)
            .border_color(if selected { p.link } else { p.soft_line() })
            .text_color(p.ink)
            .cursor_pointer()
            .overflow_hidden()
            .hover(move |s| s.border_color(p.accent).shadow_xs())
            .child(art)
            .child(caption)
            .on_click(cx.listener(move |this, _, _, cx| {
                let mut next = this.themes.selection.current();
                if id != next.id {
                    next.id = id.clone();
                    this.theme_apply_choice(next, cx);
                }
            }))
            .into_any_element()
    }

    pub(super) fn render_themes(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let selected = self.themes.selection.current();
        let cards = self.themes.catalog.clone();
        let scene = cards
            .iter()
            .find(|entry| entry.id == selected.id)
            .map_or(self.theme.scene, |entry| entry.colors.scene);
        let grid = Grid::new(self.content_width(window));
        let mut gallery = col().gap(px(grid.gap));
        for list in cards.chunks(grid.columns) {
            let mut line = row().w_full().flex_none().gap(px(grid.gap));
            for tile in list {
                line = line.child(self.theme_tile(tile, &grid, tile.id == selected.id, cx));
            }
            gallery = gallery.child(line);
        }
        col()
            .gap(px(13.))
            .child(self.theme_controls(&selected, scene, window, cx))
            .child(self.theme_wallpaper(cx))
            .child(gallery)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_catalog_honors_the_scene_order_and_colors() {
        let gallery = crate::themes::previews();
        let cards: Vec<_> = gallery
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Preset::read)
            .collect();
        assert_eq!(cards.len(), 16);
        assert_eq!(cards.iter().filter(|p| p.thumb.is_none()).count(), 3);
        for (original, card) in gallery.as_array().unwrap().iter().zip(cards) {
            assert_eq!(original["id"], card.id);
            assert_eq!(original["name"], card.name);
            assert_eq!(original["scene"], card.colors.scene);
            assert_eq!(original["dark"], card.colors.dark);
            assert_eq!(card.colors.scene, card.thumb.is_some());
        }
    }
}
