//! Capture moves on the window so a resize also finishes when the cursor
//! leaves the miniature screen. Commit only on a left-button release.
use super::geometry::Stage;
use super::*;
use gpui::{
    CursorStyle, DispatchPhase, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Point,
};

fn xy(position: Point<Pixels>) -> [f32; 2] {
    [position.x.into(), position.y.into()]
}

fn bounds(stage: Stage, edge: &str) -> (Div, CursorStyle) {
    use CursorStyle::*;
    let s = stage.scale;
    let r = stage.rect;
    let (x, y, w, h) = (r.x * s, r.y * s, r.w * s, r.h * s);
    let side = |extent: f32, lo: char, hi: char| {
        if edge.contains(lo) {
            (-5., 10.)
        } else if edge.contains(hi) {
            (extent - 5., 10.)
        } else {
            (0., extent)
        }
    };
    let (dx, dw) = side(w, 'w', 'e');
    let (dy, dh) = side(h, 'n', 's');
    let cursor = match edge {
        "e" | "w" => ResizeLeftRight,
        "n" | "s" => ResizeUpDown,
        "nw" | "se" => ResizeUpLeftDownRight,
        "ne" | "sw" => ResizeUpRightDownLeft,
        _ => OpenHand,
    };
    let grip = div()
        .absolute()
        .left(px(x + dx))
        .top(px(y + dy))
        .w(px(dw))
        .h(px(dh));
    (grip, cursor)
}

fn capture(cx: &Context<House>) -> AnyElement {
    let owner = cx.weak_entity();
    gpui::canvas(
        |_, _, _| (),
        move |_, (), window, _| {
            let moving = owner.clone();
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                let _ = moving.update(cx, |house, cx| {
                    if !e.dragging() {
                        house.wallpaper.groups.drag = None;
                    } else {
                        house.wp_drag(e.position, e.modifiers);
                    }
                    cx.notify();
                });
            });
            window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || e.button != MouseButton::Left {
                    return;
                }
                let _ = owner.update(cx, |house, cx| house.wp_drag_end(e, window, cx));
            });
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

impl House {
    fn wp_drag(&mut self, position: Point<Pixels>, keys: Modifiers) {
        let snap = (enabled(&self.wp_options()["groups"], "snap") || keys.shift) && !keys.alt;
        if let Some(d) = &mut self.wallpaper.groups.drag {
            d.update(xy(position), snap);
        }
    }

    fn wp_drag_end(&mut self, e: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.wp_drag(e.position, e.modifiers);
        let Some(d) = self.wallpaper.groups.drag.take() else {
            return;
        };
        let r = d.stage.rect;
        self.wallpaper.groups.origin = Some([r.x, r.y]);
        if !d.edge.is_empty() {
            self.wp_resized([r.w as u16, r.h as u16], window, cx);
        }
        cx.notify();
    }

    pub(super) fn wp_handles(&mut self, stage: Stage, cx: &mut Context<Self>) -> Div {
        let focus = self
            .wallpaper
            .groups
            .focus
            .get_or_insert_with(|| cx.focus_handle())
            .clone();
        let moving = self.wallpaper.groups.drag;
        let mut region = div()
            .absolute()
            .inset_0()
            .track_focus(&focus)
            .capture_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" && this.wallpaper.groups.drag.take().is_some() {
                    cx.stop_propagation();
                    cx.notify();
                }
            }));
        for edge in ["", "n", "s", "w", "e", "nw", "ne", "sw", "se"] {
            let (area, cursor) = bounds(stage, edge);
            let focus = focus.clone();
            let cursor = if moving.is_some() && edge.is_empty() {
                CursorStyle::ClosedHand
            } else {
                cursor
            };
            let grip = area
                .cursor(cursor)
                .when(edge == "se" && moving.is_some(), |d| {
                    d.flex().justify_center().items_center().child(
                        div()
                            .size(px(8.))
                            .rounded_full()
                            .bg(rgb(0x408de5))
                            .border_1()
                            .border_color(Hsla::white()),
                    )
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                        focus.focus(window, cx);
                        this.wallpaper.groups.drag = Some(stage.drag(edge, xy(e.position)));
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, e, window, cx| this.wp_drag_end(e, window, cx)),
                );
            region = region.child(grip);
        }
        if let Some(d) = moving {
            region = region.child(capture(cx));
            if !d.edge.is_empty() {
                let r = d.stage.rect;
                region = region.child(
                    div()
                        .absolute()
                        .bottom_1()
                        .w_full()
                        .flex()
                        .justify_center()
                        .child(
                            label(format!("{} × {} px", r.w, r.h))
                                .rounded_md()
                                .px_2()
                                .py_1()
                                .bg(rgba(0x102139dc))
                                .text_color(Hsla::white()),
                        ),
                );
            }
        }
        region
    }
}
