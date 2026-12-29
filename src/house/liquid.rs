//! The navigation lens lives behind the buttons. A transition owns only this
//! canvas, so form controls and the rest of the window keep their own cadence.
use super::*;
use gpui::{
    Bounds, BoxShadow, Corners, PathBuilder, Pixels, StyleRefinement, canvas, fill, linear_color_stop,
    linear_gradient,
};
use std::time::Instant;

pub(super) const ROW: f32 = 32.;
pub(super) const GAP: f32 = 2.;
pub(super) const RULE_SPACE: f32 = 5.;
pub(super) fn group_start(index: usize) -> bool {
    matches!(index, 5 | 9)
}

fn center(index: usize) -> f32 {
    let separators = (0..=index).filter(|i| group_start(*i)).count() as f32;
    ROW * 0.5 + index as f32 * (ROW + GAP) + separators * (1. + RULE_SPACE * 2. + GAP)
}

fn ease(t: f32, start: f32, end: f32) -> f32 {
    let x = ((t - start) / (end - start)).clamp(0., 1.);
    x * x * (3. - 2. * x)
}

#[derive(Clone, Copy)]
struct Shape {
    y: f32,
    spread: f32,
    tail: f32,
    compression: f32,
    drift: f32,
}

impl Shape {
    fn resting(y: f32) -> Self {
        Self {
            y,
            spread: 1.,
            tail: 0.,
            compression: 0.,
            drift: 0.,
        }
    }
}

struct Travel {
    origin: Shape,
    destination: f32,
    start: Instant,
    seconds: f32,
}
impl Travel {
    fn new(origin: Shape, destination: f32, start: Instant) -> Self {
        let reach = (destination - origin.y).abs();
        let seconds = 0.36 + (reach * 0.00050).min(0.145) - 0.075 * (1. - origin.spread);
        Self {
            origin,
            destination,
            start,
            seconds,
        }
    }

    fn shape(&self, now: Instant) -> Option<Shape> {
        let t = now.saturating_duration_since(self.start).as_secs_f32() / self.seconds;
        if t >= 1. {
            return None;
        }
        let delta = self.destination - self.origin.y;
        let amplitude = (delta.abs() / 90.).clamp(0.38, 1.);
        let dir = delta.signum();
        let leave = ease(t, 0., 0.325);
        let fall = ease(t, 0.115 * self.origin.spread, 0.68);
        let land = ease(t, 0.554, 0.938);
        let speed = 4. * fall * (1. - fall);
        let impact = ease(t, 0.55, 0.675) * (1. - ease(t, 0.675, 0.821));
        let settle = ease(t, 0.69, 0.808) * (1. - ease(t, 0.808, 1.));
        let recoil = impact - 0.31 * settle;
        let carry = 1. - ease(t, 0., 0.38);
        Some(Shape {
            y: self.origin.y + delta * fall + dir * amplitude * 2.75 * recoil,
            spread: (self.origin.spread * (1. - leave) + land).min(1.),
            tail: self.origin.tail * carry + dir * speed * (6. + 13. * amplitude),
            drift: self.origin.drift * carry + speed * (2. + 2.5 * amplitude),
            compression: self.origin.compression * carry + recoil,
        })
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Optics {
    surface: Hsla,
    accent: Hsla,
    ink: Hsla,
    dark: bool,
    compact: bool,
    animated: bool,
}

pub(super) struct Lens {
    target: usize,
    paint: Optics,
    travel: Option<Travel>,
}

impl House {
    pub(super) fn nav_lens(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.theme;
        let paint = Optics {
            surface: p.surface,
            accent: if p.dark { p.link } else { p.accent },
            ink: p.ink,
            dark: p.dark,
            compact: self.compact,
            animated: self.effects && !self.suspended && !cx.reduce_motion(),
        };
        let lens = self
            .lens
            .get_or_insert_with(|| {
                cx.new(|_| Lens {
                    target: index,
                    paint,
                    travel: None,
                })
            })
            .clone();
        let state = lens.read(cx);
        if state.target != index || state.paint != paint {
            lens.update(cx, |l, cx| {
                if !paint.animated || paint.compact != l.paint.compact {
                    l.travel = None;
                } else if l.target != index {
                    let now = Instant::now();
                    // Retarget from the last interpolated outline, not a button center.
                    let shape = l
                        .travel
                        .as_ref()
                        .and_then(|t| t.shape(now))
                        .unwrap_or_else(|| Shape::resting(center(l.target)));
                    l.travel = Some(Travel::new(shape, center(index), now));
                }
                l.target = index;
                l.paint = paint;
                cx.on_next_frame(window, |_, _, cx| cx.notify());
            });
        }
        lens.cached(StyleRefinement::default().absolute().inset_0().size_full())
            .into_any_element()
    }
}

impl Render for Lens {
    fn render(&mut self, w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let pose = if let Some(pose) = self.travel.as_ref().and_then(|t| t.shape(Instant::now())) {
            if w.is_visible() {
                w.request_animation_frame();
            }
            pose
        } else {
            self.travel = None;
            Shape::resting(center(self.target))
        };
        let optics = self.paint;
        canvas(|_, _, _| (), move |bounds, (), w, _| optics.draw(pose, bounds, w))
            .absolute()
            .inset_0()
            .size_full()
    }
}

type Rect = Bounds<Pixels>;
fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
}

fn gleam(w: &mut Window, at: (f32, f32), control: (f32, f32), to: (f32, f32), color: Hsla, thickness: f32) {
    if color.a < 0.01 {
        return;
    }
    let pt = |(x, y)| point(px(x), px(y));
    let mut path = PathBuilder::stroke(px(thickness));
    path.move_to(pt(at));
    path.curve_to(pt(to), pt(control));
    if let Ok(line) = path.build() {
        w.paint_path(line, color);
    }
}

impl Optics {
    fn draw(self, pose: Shape, bounds: Rect, w: &mut Window) {
        let width = f32::from(bounds.size.width);
        if width < 15. {
            return;
        }
        let x = f32::from(bounds.origin.x);
        let y = f32::from(bounds.origin.y) + pose.y;
        let cx = x + if self.compact {
            width * 0.5
        } else {
            15.7 + pose.drift
        };
        let water = 1. - ease(pose.spread, 0., 0.2);
        let radius = 10.8 + pose.compression * 2.7;
        let height = 2. * (10.8 + 4.45 * pose.spread - 1.7 * pose.compression);
        let left = (cx - radius) * (1. - pose.spread) + (x + 0.6) * pose.spread;
        let right = (cx + radius) * (1. - pose.spread) + (x + width - 0.6) * pose.spread;
        let body = rect(left, y - height / 2., (right - left).max(1.), height.max(1.));
        let corner = (height / 2.).min(if self.compact {
            10.8
        } else {
            10.2 + 1.6 * (1. - pose.spread)
        });
        let shade = if self.dark {
            Hsla::black()
        } else {
            self.accent.blend(self.ink.opacity(0.32))
        };
        w.paint_drop_shadows(
            body,
            Corners::all(px(corner)),
            &[BoxShadow {
                color: shade.opacity(if self.dark { 0.22 } else { 0.13 }),
                inset: false,
                offset: point(px(0.), px(1.25)),
                blur_radius: px(4.),
                spread_radius: px(-0.3),
            }],
        );
        if water < 0.999 {
            self.glass(w, body, corner, 1. - water);
        }
        if water > 0.001 {
            self.drop(w, cx, y, radius, pose, water, false);
        }
    }

    fn glass(&self, w: &mut Window, bounds: Rect, r: f32, alpha: f32) {
        let white = Hsla::white();
        let bright = self
            .surface
            .blend(white.opacity(if self.dark { 0.085 } else { 0.51 }));
        let base = self
            .surface
            .blend(self.accent.opacity(if self.dark { 0.28 } else { 0.13 }));
        let tint = linear_gradient(
            165.,
            linear_color_stop(bright.opacity(0.82 * alpha), 0.),
            linear_color_stop(base.opacity(0.76 * alpha), 1.),
        );
        w.paint_quad(
            fill(bounds, tint)
                .corner_radii(px(r))
                .border_widths(px(0.7))
                .border_color(self.accent.opacity(0.24 * alpha)),
        );
        let x = f32::from(bounds.origin.x);
        let y = f32::from(bounds.origin.y);
        let width = f32::from(bounds.size.width);
        let height = f32::from(bounds.size.height);
        let shine = if self.dark { 0.35 } else { 0.9 };
        let inner = rect(x + 0.75, y + 0.75, width - 1.5, height - 1.5);
        w.paint_quad(
            fill(inner, gpui::transparent_black())
                .corner_radii(px(r - 0.75))
                .border_widths(px(0.75))
                .border_color(white.opacity(shine * 0.52 * alpha)),
        );
        let edge = white.opacity(shine * alpha);
        gleam(
            w,
            (x + 2.15, y + r - 1.),
            (x + 3., y + 1.4),
            (x + r + 3., y + 1.4),
            edge,
            1.2,
        );
        let x2 = x + width;
        let y2 = y + height;
        gleam(
            w,
            (x2 - r - 3., y2 - 1.9),
            (x2 - 3., y2 - 1.8),
            (x2 - 2., y2 - r + 2.),
            edge.opacity(0.94),
            1.15,
        );
        let length = (width * 0.48).max(2.);
        if width > 40. {
            w.paint_quad(
                fill(
                    rect(x + r, y + 0.8, length, 0.85),
                    linear_gradient(
                        90.,
                        linear_color_stop(edge, 0.),
                        linear_color_stop(edge.opacity(0.), 1.),
                    ),
                )
                .corner_radii(px(0.45)),
            );
        }
    }

    fn drop(&self, w: &mut Window, x: f32, y: f32, r: f32, pose: Shape, mix: f32, horizontal: bool) {
        let tail = pose.tail.abs();
        let d = if pose.tail >= 0. { 1. } else { -1. };
        let h = if horizontal {
            r - 1.6 * pose.compression
        } else {
            10.8 - 2. * pose.compression
        };
        let pt = |u: f32, v: f32| {
            if horizontal {
                point(px(x + d * v), px(y + u * r))
            } else {
                point(px(x + u * r), px(y + d * v))
            }
        };
        let mut curve = PathBuilder::fill();
        let top = pt(0., -h - tail);
        let tension = (tail / 12.).min(1.);
        let cap = 0.5523 * (1. - 0.83 * tension);
        curve.move_to(top);
        curve.cubic_bezier_to(pt(1., 0.), pt(cap, -h - tail * 0.65), pt(1., -h * 0.63));
        curve.cubic_bezier_to(pt(0., h), pt(1., h * 0.5523), pt(0.5523, h));
        curve.cubic_bezier_to(pt(-1., 0.), pt(-0.5523, h), pt(-1., h * 0.5523));
        curve.cubic_bezier_to(top, pt(-1., -h * 0.63), pt(-cap, -h - tail * 0.65));
        curve.close();
        let white = Hsla::white();
        let sky = self
            .surface
            .blend(white.opacity(if self.dark { 0.22 } else { 0.74 }));
        if let Ok(drop) = curve.build() {
            w.paint_path(
                drop,
                linear_gradient(
                    155.,
                    linear_color_stop(sky.opacity(mix * 0.90), 0.12),
                    linear_color_stop(self.accent.opacity(mix * 0.55), 0.98),
                ),
            );
        }
        gleam(
            w,
            (x - r * 0.72, y - 1.),
            (x - r * 0.67, y - 6.3),
            (x - r * 0.18, y - h * 0.72),
            white.opacity(mix * 0.85),
            1.65,
        );
        gleam(
            w,
            (x + r * 0.35, y + h * 0.70),
            (x + r * 0.78, y + 5.),
            (x + r * 0.83, y + 1.4),
            white.opacity(mix * 0.64),
            1.15,
        );
        // A small bead falls back into the leading drop as it settles.
        let bead = 2.75 * tension * mix;
        if bead > 0.25 {
            let (bx, by) = if horizontal {
                (x - d * (h + tail * 1.50), y + 0.2 * pose.drift)
            } else {
                (x + 0.2 * pose.drift, y - d * (h + tail * 1.50))
            };
            w.paint_quad(
                fill(
                    rect(bx - bead, by - bead, bead * 2., bead * 2.),
                    self.accent.opacity(0.37),
                )
                .corner_radii(px(bead))
                .border_widths(px(0.65))
                .border_color(white.opacity(0.8)),
            );
        }
    }
}

// The parent measures its actual buttons. This keeps the highlight aligned
// with text-sized labels and avoids inferring positions from glyph counts.
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

#[derive(Default)]
pub(super) struct Bands(RefCell<HashMap<&'static str, Entity<Band>>>);

#[derive(Clone, Copy, PartialEq)]
struct Choice {
    index: usize,
    center: f32,
    cross: f32,
    width: f32,
    height: f32,
    optics: Optics,
}

#[derive(Default)]
struct Band {
    choice: Rc<Cell<Option<Choice>>>,
    last: Option<Choice>,
    flight: Option<Travel>,
    from_width: f32,
}

impl House {
    pub(super) fn liquid_tabs(
        &self,
        base: Div,
        key: &'static str,
        index: usize,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.theme;
        let optics = Optics {
            surface: p.surface,
            accent: if p.dark { p.link } else { p.accent },
            ink: p.ink,
            dark: p.dark,
            compact: false,
            animated: self.effects && !self.suspended && !cx.reduce_motion(),
        };
        let band = self
            .bands
            .0
            .borrow_mut()
            .entry(key)
            .or_insert_with(|| cx.new(|_| Band::default()))
            .clone();
        let next = band.read(cx).choice.clone();
        let weak = band.downgrade();
        base.relative()
            .on_children_prepainted(move |items, w, _| {
                // The absolute lens is the first child and provides local coordinates.
                let (Some(area), Some(active)) = (items.first(), items.get(index + 1)) else {
                    return;
                };
                let inset = if key == "wallpaper" { 3. } else { 0. };
                let position = active.center() - area.origin;
                let shape = Choice {
                    index,
                    center: position.x.into(),
                    cross: position.y.into(),
                    width: f32::from(active.size.width) - 0.65,
                    height: f32::from(active.size.height) - inset * 2.,
                    optics,
                };
                if next.replace(Some(shape)) != Some(shape) {
                    let weak = weak.clone();
                    w.on_next_frame(move |_, cx| {
                        let _ = weak.update(cx, |_, cx| cx.notify());
                    });
                }
            })
            .child(band.cached(StyleRefinement::default().absolute().inset_0().size_full()))
    }
}

impl Render for Band {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let weak = cx.weak_entity();
        canvas(
            |_, _, _| (),
            move |bounds, (), window, cx| {
                let _ = weak.update(cx, |this, _| this.paint(bounds, window));
            },
        )
        .absolute()
        .inset_0()
        .size_full()
    }
}

impl Band {
    fn paint(&mut self, area: Rect, w: &mut Window) {
        let Some(item) = self.choice.get() else {
            return;
        };
        if item.width < 8. || item.height < 8. {
            return;
        }
        let now = Instant::now();
        if let Some(previous) = self.last {
            if !item.optics.animated
                || (previous.index == item.index && (previous.center - item.center).abs() > 1.)
            {
                self.flight = None;
            } else if previous.index != item.index {
                let origin = self
                    .flight
                    .as_ref()
                    .and_then(|f| f.shape(now))
                    .unwrap_or_else(|| Shape::resting(previous.center));
                self.from_width = previous.width;
                self.flight = Some(Travel::new(origin, item.center, now));
            }
        }
        self.last = Some(item);
        let (shape, target_width) = if let Some(flight) = &self.flight
            && let Some(shape) = flight.shape(now)
        {
            if w.is_visible() {
                w.request_animation_frame();
            }
            let t = now.saturating_duration_since(flight.start).as_secs_f32() / flight.seconds;
            (
                shape,
                self.from_width + (item.width - self.from_width) * ease(t, 0.29, 0.58),
            )
        } else {
            self.flight = None;
            (Shape::resting(item.center), item.width)
        };
        let r = (item.height * 0.345).clamp(5., 10.);
        let x = f32::from(area.origin.x) + shape.y;
        let y = f32::from(area.origin.y) + item.cross + shape.drift * 0.22;
        let water = 1. - ease(shape.spread, 0., 0.20);
        let height = (r * 2. + (item.height - r * 2.) * shape.spread + shape.compression * 3.).max(7.);
        let width = (2. * r + (target_width - 2. * r) * shape.spread).max(7.);
        let plate = rect(x - width * 0.5, y - height * 0.5, width, height);
        let corner = (height * 0.5).min(8.5);
        w.paint_drop_shadows(
            plate,
            Corners::all(px(corner)),
            &[BoxShadow {
                color: if item.optics.dark {
                    rgba(0x06091d36).into()
                } else {
                    item.optics.accent.opacity(0.19)
                },
                inset: false,
                offset: point(px(0.), px(1.)),
                blur_radius: px(3.5),
                spread_radius: px(-0.4),
            }],
        );
        if water < 0.999 {
            item.optics.glass(w, plate, corner, 1. - water);
        }
        if water > 0.001 {
            item.optics.drop(w, x, y, r, shape, water, true);
        }
    }
}
