//! Shared native controls. Page renderers own the stable IDs and actions.
mod badges;
mod icons;
pub(crate) use badges::emblem;
mod palette;
mod slab;

pub(crate) use icons::{Assets, icon};
pub(crate) use palette::Palette;

use gpui::{Div, FontWeight, Hsla, Role, SharedString, Stateful, div, prelude::*, px};

pub(crate) fn col() -> Div {
    div().flex().flex_col().w_full().min_w_0()
}

pub(crate) fn row() -> Div {
    div().flex().flex_row().items_center().gap_2().min_w_0()
}

pub(crate) fn toolbar(p: Palette) -> Div {
    use gpui::{BoxShadow, point};
    let r = 16.;
    let shade = if p.dark { Hsla::black() } else { p.ink };
    row()
        .relative()
        .w_full()
        .flex_none()
        .min_h(px(48.))
        .px(px(14.))
        .py(px(9.))
        .justify_between()
        .rounded(px(r))
        .bg(p.surface.opacity(if p.scene { 0.22 } else { 0.67 }))
        .shadow(vec![
            BoxShadow {
                inset: false,
                color: shade.opacity(0.06),
                offset: point(px(0.), px(2.)),
                blur_radius: px(5.),
                spread_radius: px(-0.5),
            },
            BoxShadow {
                inset: false,
                color: shade.opacity(if p.dark { 0.39 } else { 0.22 }),
                offset: point(px(0.), px(10.)),
                blur_radius: px(21.),
                spread_radius: px(-10.),
            },
        ])
        .child(super::scenes::glass_header(p, r))
}

pub(crate) fn card(p: Palette) -> Div {
    col()
        .flex_shrink_0()
        .px(px(15.))
        .py(px(13.))
        .gap(px(9.))
        .rounded(px(12.))
        .border_1()
        .border_color(p.soft_line())
        .bg(p.paper)
        .relative()
        .when(p.scene, |d| d.child(super::scenes::frost(p.paper, 11.)))
        .text_color(p.ink)
}

pub(crate) fn title(text: impl Into<SharedString>) -> Div {
    div()
        .min_w_0()
        .text_size(px(16.))
        .line_height(px(23.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

pub(crate) fn label(text: impl Into<SharedString>) -> Div {
    div()
        .min_w_0()
        .text_size(px(13.))
        .line_height(px(19.))
        .child(text.into())
}

pub(crate) fn hint(p: Palette, text: impl Into<SharedString>) -> Div {
    div()
        .min_w_0()
        .text_size(px(11.5))
        .line_height(px(17.))
        .text_color(p.muted)
        .child(text.into())
}

pub(crate) fn sep(p: Palette) -> Div {
    div()
        .w_full()
        .h(px(1.))
        .flex_shrink_0()
        .bg(p.surface.blend(p.line.opacity(0.30)))
}

pub(crate) fn control(p: Palette, id: impl Into<SharedString>) -> Stateful<Div> {
    let id: SharedString = id.into();
    let base = div();
    #[cfg(debug_assertions)]
    let base = super::probe::track(base, id.clone());
    base.id(id)
        .role(Role::Button)
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .whitespace_nowrap()
        .border_1()
        .border_color(Hsla::transparent_black())
        .focus_visible(|style| style.border_color(p.link))
}

fn button(p: Palette, id: impl Into<SharedString>) -> Stateful<Div> {
    control(p, id)
        .min_h(px(28.))
        .px(px(10.))
        .py(px(5.))
        .gap(px(5.))
        .rounded(px(8.))
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.ink)
}

fn painted(p: Palette, id: impl Into<SharedString>, role: slab::Tone) -> Stateful<Div> {
    let text = match role {
        slab::Tone::Normal => p.ink,
        slab::Tone::Main => p.button_pair().1,
        slab::Tone::Remove => palette::foreground(p.red),
    };
    button(p, id)
        .relative()
        .group("slab")
        .px(px(11.))
        .pt(px(4.))
        .pb(px(6.))
        .min_h(px(30.))
        .text_color(text)
        .hover(|s| s.text_color(if role == slab::Tone::Normal { p.link } else { text }))
        .active(|s| s.pt(px(5.)).pb(px(5.)))
        .child(slab::paint(p, role))
}

pub(crate) fn btn(p: Palette, id: impl Into<SharedString>, text: impl Into<SharedString>) -> Stateful<Div> {
    painted(p, id, slab::Tone::Normal).child(text.into())
}

pub(crate) fn primary(
    p: Palette,
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    painted(p, id, slab::Tone::Main).child(text.into())
}

pub(crate) fn quiet(p: Palette, id: impl Into<SharedString>, text: impl Into<SharedString>) -> Stateful<Div> {
    button(p, id)
        .px(px(7.))
        .text_color(p.link)
        .hover(|s| s.bg(p.selection).text_color(p.link))
        .active(|s| s.bg(p.selection.blend(p.accent.opacity(0.12))))
        .child(text.into())
}

pub(crate) fn danger(
    p: Palette,
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    painted(p, id, slab::Tone::Remove).child(text.into())
}

pub(crate) fn icon_btn(p: Palette, id: impl Into<SharedString>, name: &str) -> Stateful<Div> {
    let glyph = icons::glyph(name);
    let tint = if name == "trash" { p.red } else { p.link };
    painted(p, id, slab::Tone::Normal)
        .aria_label(glyph.label)
        .size(px(30.))
        .px(px(4.))
        .child(glyph.svg(15., p.ink).group_hover("slab", |s| s.text_color(tint)))
}

pub(crate) fn tab(
    p: Palette,
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    selected: bool,
) -> Stateful<Div> {
    control(p, id)
        .role(Role::Tab)
        .aria_selected(selected)
        .min_h(px(28.))
        .rounded(px(7.))
        .px(px(13.))
        .py(px(4.))
        .text_size(px(12.5))
        .line_height(px(18.))
        .text_color(p.muted)
        .when(selected, |s| {
            s.text_color(p.ink).font_weight(FontWeight::SEMIBOLD)
        })
        .hover(|s| {
            s.text_color(p.ink).bg(if selected {
                Hsla::transparent_black()
            } else {
                p.surface.opacity(0.36)
            })
        })
        .active(|s| s.bg(p.selection))
        .child(text.into())
}

pub(crate) fn toggle(p: Palette, id: impl Into<SharedString>, checked: bool) -> Stateful<Div> {
    let (track, knob) = if checked {
        (p.primary, Hsla::white())
    } else {
        (p.surface.blend(p.ink.opacity(0.23)), Hsla::white())
    };
    control(p, id)
        .role(Role::Switch)
        .aria_toggled(checked.into())
        .w(px(30.))
        .h(px(17.))
        .rounded(px(9.))
        .p(px(1.))
        .bg(track)
        .when_else(checked, |s| s.justify_end(), |s| s.justify_start())
        .hover(|s| s.bg(track.blend(p.ink.opacity(0.08))))
        .active(|s| s.bg(track.blend(p.ink.opacity(0.16))))
        .child(div().flex_none().size(px(13.)).rounded_full().bg(knob))
}
