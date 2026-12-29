//! Local references for visual comparison. Only the chosen style key is sent.
use super::*;

fn wash([light, base]: [u32; 2]) -> gpui::Background {
    gpui::linear_gradient(
        150.,
        gpui::linear_color_stop(rgb(light), 0.),
        gpui::linear_color_stop(rgb(base), 1.),
    )
}

const MATERIALS: [&str; 8] = [
    "按你的描述和参考图决定画风、配色与细节。",
    "用小色块和阶梯状轮廓勾出五官，保留复古游戏的像素感。",
    "蓬松的短绒包住柔软的轮廓，细密的刺绣勾勒出眉眼。",
    "哑光表面带着手捏的纹理，圆润的发束和五官层层叠起。",
    "饱满的颜色和醒目的白色模切边，像一枚可爱的手账贴纸。",
    "用简洁的几何形状和明快的色块，画出清楚、利落的表情。",
    "光滑的立体造型带有柔和的反光，像一件树脂收藏玩具。",
    "清晰的彩铅线条叠上轻透的水彩，保留纸张和笔触的质感。",
];

struct Sample {
    owner: gpui::WeakEntity<House>,
    index: usize,
}
impl Render for Sample {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.owner
            .upgrade()
            .map(|owner| owner.read(cx).studio_sample(self.index))
            .unwrap_or_else(div)
    }
}

impl House {
    fn studio_sample(&self, index: usize) -> Div {
        let (id, _, bg) = STYLES[index];
        let p = self.theme;
        div()
            .p(px(8.))
            .rounded(px(13.))
            .border_1()
            .border_color(p.line)
            .bg(p.surface)
            .shadow_md()
            .child(
                div()
                    .flex()
                    .size(px(187.))
                    .items_center()
                    .justify_center()
                    .rounded(px(8.))
                    .bg(wash(bg))
                    .child(self.picture(text(&self.studio.samples[id]), 176., 176.)),
            )
    }

    fn studio_style(&mut self, index: usize, cx: &mut Context<Self>) {
        if !self.studio.can_edit() {
            return;
        }
        let id = STYLES[index].0;
        if self.studio.form.style != id {
            self.studio.form.style = id.into();
            for (i, handle) in self.studio.focus.iter_mut().enumerate() {
                *handle = handle.clone().tab_stop(i == index);
            }
            self.studio_changed(cx);
        }
    }

    pub(super) fn studio_styles(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let width = self.content_width(window);
        let narrow = width <= 710.;
        let horizontal = narrow && width > 620.;
        let columns = if narrow { 4 } else { 8 };
        let gap = if narrow { 7. } else { 8. };
        let tile_w = (width - 32. - gap * (columns - 1) as f32) / columns as f32;
        let art_w = (tile_w - 10.) * if horizontal { 0.45 } else { 1. };
        let art_h = if width <= 620. {
            (width * 0.14).clamp(54., 82.)
        } else {
            art_w.min(126.)
        };
        let mut tiles = div()
            .id("studio-styles")
            .w_full()
            .grid()
            .grid_cols(columns)
            .gap(px(gap))
            .role(gpui::Role::RadioGroup)
            .aria_label("画风");
        if self.studio.focus.is_empty() {
            self.studio.focus = STYLES
                .iter()
                .map(|(id, _, _)| cx.focus_handle().tab_stop(*id == self.studio.form.style))
                .collect();
        }
        for (index, &(id, name, bg)) in STYLES.iter().enumerate() {
            let chosen = self.studio.form.style == id;
            let src = text(&self.studio.samples[id]);
            let focus = &self.studio.focus[index];
            let available = self.studio.can_edit();
            let keyboard = focus.is_focused(window) && window.last_input_was_keyboard();
            let owner = cx.weak_entity();
            let side = art_h.min(art_w) - art_w * if id == "sticker" { 0.09 } else { 0.06 };
            let photo = div()
                .relative()
                .w_full()
                .when(horizontal, |s| s.w(px(art_w)).flex_shrink_0())
                .h(px(art_h))
                .overflow_hidden()
                .rounded(px(7.))
                .flex()
                .items_center()
                .justify_center()
                .bg(wash(bg))
                .when(!src.is_empty(), |s| s.child(self.picture(src, side, side)));
            let tile = col()
                .id(SharedString::from(format!("studio-style-{id}")))
                .relative()
                .role(gpui::Role::RadioButton)
                .aria_label(name)
                .aria_description(MATERIALS[index])
                .aria_toggled(chosen.into())
                .items_center()
                .gap(px(if width <= 620. { 3. } else { 6. }))
                .p(px(4.))
                .pb(px(if width <= 620. { 6. } else { 7. }))
                .when(horizontal, |s| s.flex_row().pb(px(4.)).gap(px(9.)))
                .rounded(px(11.))
                .border_1()
                .border_color(if chosen { p.link } else { p.soft_line() })
                .bg(if chosen { studio_soft(p) } else { p.surface })
                .when(chosen, |s| s.shadow(selection_ring(p.link)))
                .when(available, |s| {
                    s.track_focus(focus)
                        .cursor_pointer()
                        .hover(|s| s.border_color(p.accent))
                        .focus_visible(|s| s.border_color(p.link).bg(p.selection))
                        .on_click(cx.listener(move |this, _, _, cx| this.studio_style(index, cx)))
                        .on_key_down(cx.listener(move |this, ev: &gpui::KeyDownEvent, w, cx| {
                            let n = STYLES.len();
                            let next = match ev.keystroke.key.as_str() {
                                "right" | "down" => (index + 1) % n,
                                "left" | "up" => (index + n - 1) % n,
                                "escape" => {
                                    cx.stop_propagation();
                                    this.focus_field("studio.prompt", w, cx);
                                    return;
                                }
                                "space" | "enter" | " " => index,
                                _ => return,
                            };
                            cx.stop_propagation();
                            this.studio_style(next, cx);
                            w.focus(&this.studio.focus[next], cx);
                            cx.notify();
                        }))
                })
                .when(available && !src.is_empty(), |s| {
                    s.tooltip(move |_, cx| {
                        cx.new(|_| Sample {
                            owner: owner.clone(),
                            index,
                        })
                        .into()
                    })
                    .tooltip_show_delay(Duration::from_millis(450))
                })
                .child(photo)
                .child(
                    label(name)
                        .text_size(px(12.))
                        .line_height(px(17.4))
                        .text_color(if chosen { p.link } else { p.ink })
                        .when(chosen, |s| s.font_weight(FontWeight::SEMIBOLD)),
                )
                .when(chosen, |s| {
                    s.child(
                        div()
                            .absolute()
                            .left(px(4.))
                            .top(px(4.))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(if narrow { 13. } else { 15. }))
                            .bg(p.primary)
                            .shadow(vec![
                                gpui::BoxShadow::new(px(0.), px(0.), p.surface).spread_radius(px(1.5)),
                            ])
                            .child(icon("check", 11., p.on_primary)),
                    )
                })
                .when(available && keyboard && !src.is_empty(), |s| {
                    s.child(
                        gpui::deferred(
                            gpui::anchored()
                                .anchor(gpui::Anchor::BottomLeft)
                                .offset(point(px(0.), px(-7.)))
                                .child(self.studio_sample(index)),
                        )
                        .with_priority(1),
                    )
                });
            tiles = tiles.child(tile);
        }
        col()
            .gap(px(8.))
            .child(
                label("画风")
                    .line_height(px(20.))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(tiles)
    }
}
