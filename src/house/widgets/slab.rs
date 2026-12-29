//! Paint the small game-style buttons in logical pixels. The end caps keep
//! their curvature and the outline keeps its weight even for a long label.
use super::*;
use gpui::{Bounds, PathBuilder, Pixels, Point, Window, canvas, point, rgb};

#[derive(Copy, Clone, PartialEq)]
pub(super) enum Tone {
    Normal,
    Main,
    Remove,
}

#[derive(Copy, Clone)]
struct Enamel {
    ink: Hsla,
    side: Hsla,
    top: Hsla,
    lower: Hsla,
    gloss: Hsla,
}

impl Enamel {
    fn new(p: Palette, role: Tone) -> Self {
        let dark = p.dark;
        let white = Hsla::white();
        let black = Hsla::black();
        let cream: Hsla = rgb(0xfff6dd).into();
        let cocoa: Hsla = rgb(0x513022).into();
        let dye = match role {
            Tone::Normal => p.accent,
            Tone::Main => p.button_pair().0,
            Tone::Remove => p.red,
        };
        let plain = role == Tone::Normal;
        let ink = if dark {
            p.chrome.blend(black.opacity(0.44))
        } else if plain {
            p.ink.blend(cocoa.opacity(0.22)).blend(p.surface.opacity(0.18))
        } else {
            dye.blend(cocoa.opacity(0.56))
        };
        let top = if plain {
            if dark {
                p.surface.blend(p.link.opacity(0.14))
            } else {
                p.surface.blend(cream.opacity(0.35))
            }
        } else {
            dye
        };
        let lower = if plain {
            top.blend(dye.opacity(if dark { 0.20 } else { 0.17 }))
        } else {
            top.blend(ink.opacity(0.22))
        };
        let side = if dark {
            lower.blend(black.opacity(0.28))
        } else {
            lower.blend(ink.opacity(0.48))
        };
        let gloss = white.opacity(if dark && plain {
            0.33
        } else if plain {
            0.96
        } else {
            0.66
        });
        Self {
            ink,
            side,
            top,
            lower,
            gloss,
        }
    }
}

struct Shape {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    tilt: f32,
}
impl Shape {
    fn point(&self, x: f32, y: f32) -> Point<Pixels> {
        point(px(self.x + x), px(self.y + y + self.tilt * (x / self.w - 0.5)))
    }

    fn outline(&self, b: &mut PathBuilder, depth: f32, shade: bool) {
        let (w, h, r) = (self.w, self.h, self.r);
        let pt = |x, y| self.point(x, y + depth);
        if shade {
            b.move_to(pt(0., h * 0.63));
            b.cubic_bezier_to(pt(w, h * 0.60), pt(w * 0.27, h * 0.78), pt(w * 0.74, h * 0.80));
            b.line_to(pt(w, h - r));
        } else {
            b.move_to(pt(r, 0.));
            b.cubic_bezier_to(pt(w - r, 0.), pt(w * 0.37, -0.35), pt(w * 0.63, -0.26));
            b.cubic_bezier_to(pt(w, r), pt(w - r * 0.28, 0.08), pt(w - 0.10, r * 0.32));
            b.curve_to(pt(w, h - r), pt(w + 0.33, h * 0.54));
        }
        b.cubic_bezier_to(
            pt(w - r, h),
            pt(w - 0.1, h - r * 0.28),
            pt(w - r * 0.30, h - 0.02),
        );
        b.cubic_bezier_to(pt(r, h), pt(w * 0.65, h + 0.35), pt(w * 0.33, h + 0.11));
        b.cubic_bezier_to(pt(0., h - r), pt(r * 0.28, h - 0.04), pt(0.06, h - r * 0.36));
        if shade {
            b.line_to(pt(0., h * 0.63));
        } else {
            b.curve_to(pt(0., r), pt(-0.34, h * 0.4));
            b.cubic_bezier_to(pt(r, 0.), pt(0.22, r * 0.27), pt(r * 0.37, 0.04));
        }
        b.close();
    }

    fn layer(&self, w: &mut Window, depth: f32, stroke: f32, shade: bool, color: Hsla) {
        let mut path = if stroke > 0. {
            PathBuilder::stroke(px(stroke))
        } else {
            PathBuilder::fill()
        };
        self.outline(&mut path, depth, shade);
        if let Ok(path) = path.build() {
            w.paint_path(path, color);
        }
    }

    fn paint(colors: Enamel, b: Bounds<Pixels>, window: &mut Window) {
        let (width, height) = (f32::from(b.size.width), f32::from(b.size.height));
        if width < 6. || height < 6. {
            return;
        }
        let over = window.is_window_hovered() && b.contains(&window.mouse_position());
        let drop = (height * 0.089).clamp(1.4, 2.6);
        let plate = Self {
            x: f32::from(b.origin.x) + 0.9,
            y: f32::from(b.origin.y) + 1.05,
            w: width - 1.8,
            h: height - drop - 2.1,
            r: ((height - 2.) * 0.271).min(width * 0.245).clamp(2., 10.),
            tilt: if over { -0.78 } else { -0.16 },
        };
        let stroke = if height < 24. { 1. } else { 1.18 };
        plate.layer(window, drop, 0., false, colors.side);
        plate.layer(window, drop, stroke, false, colors.ink);
        let face = if over {
            colors.top.blend(Hsla::white().opacity(0.105))
        } else {
            colors.top
        };
        plate.layer(window, 0., 0., false, face);
        plate.layer(window, 0., 0., true, colors.lower);
        plate.layer(window, 0., stroke, false, colors.ink);
        let mut shine = PathBuilder::stroke(px(1.12));
        let span = (width * 0.275).min(20.);
        shine.move_to(plate.point(3.2, plate.r * 0.84));
        shine.curve_to(plate.point(span, 2.65), plate.point(4., 2.65));
        if width > 44. {
            shine.move_to(plate.point(span + 2.8, 2.65));
            shine.line_to(plate.point(span + 5.8, 2.64));
        }
        if let Ok(path) = shine.build() {
            window.paint_path(path, colors.gloss);
        }
    }
}

pub(super) fn paint(p: Palette, role: Tone) -> impl IntoElement {
    let colors = Enamel::new(p, role);
    div()
        .id("enamel")
        .absolute()
        .inset_0()
        .group_hover("slab", |s| s.top(px(-0.75)).left(px(-0.4)).right(px(-0.4)))
        .group_active("slab", |s| s.top(px(1.55)).bottom(px(-0.15)))
        .child(canvas(|_, _, _| (), move |b, (), w, _| Shape::paint(colors, b, w)).size_full())
}
