//! Small drawing helpers the hand-built live themes share: discs, soft
//! glows, strokes and filled outlines from point lists.

use crate::canvas::{Ink as Background, fill};
use gpui::{BoxShadow, Corners, Hsla, PathBuilder, Pixels, point, px, size};

use crate::paint::Painter;

pub(crate) type Bounds = gpui::Bounds<Pixels>;

pub(crate) fn square(x: f32, y: f32, r: f32) -> Bounds {
    Bounds::new(point(px(x - r), px(y - r)), size(px(r * 2.), px(r * 2.)))
}

pub(crate) fn rect(x: f32, y: f32, width: f32, height: f32) -> Bounds {
    Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
}

pub(crate) fn disc(window: &mut Painter, x: f32, y: f32, r: f32, color: Hsla) {
    if color.a > 0.004 && r > 0.05 {
        window.paint_quad(fill(square(x, y, r), color).corner_radii(px(r)));
    }
}

/// A blurred disc: a drop shadow with nothing on top of it.
pub(crate) fn glow(window: &mut Painter, x: f32, y: f32, r: f32, blur: f32, color: Hsla) {
    if color.a <= 0.004 {
        return;
    }
    window.paint_drop_shadows(
        square(x, y, r),
        Corners::all(px(r)),
        &[BoxShadow {
            color,
            offset: point(px(0.), px(0.)),
            blur_radius: px(blur),
            spread_radius: px(0.),
            inset: false,
        }],
    );
}

/// A ring: a disc's outline.
pub(crate) fn ring(window: &mut Painter, x: f32, y: f32, r: f32, width: f32, color: Hsla) {
    if color.a > 0.004 && r > 0.5 {
        window.paint_quad(
            fill(square(x, y, r), gpui::transparent_black())
                .corner_radii(px(r))
                .border_widths(px(width))
                .border_color(color),
        );
    }
}

/// Polylines as one stroke; each inner list is drawn on its own.
pub(crate) fn strokes<'a>(
    window: &mut Painter,
    lines: impl IntoIterator<Item = &'a [(f32, f32)]>,
    width: f32,
    color: impl Into<Background>,
) {
    let mut builder = PathBuilder::stroke(px(width * window.zoom()));
    let mut any = false;
    for line in lines {
        if line.len() < 2 {
            continue;
        }
        builder.move_to(window.at(line[0].0, line[0].1));
        for &(x, y) in &line[1..] {
            builder.line_to(window.at(x, y));
        }
        any = true;
    }
    if any && let Ok(path) = builder.build() {
        window.inner.paint_path(path, color);
    }
}

/// A filled outline.
pub(crate) fn shape(window: &mut Painter, outline: &[(f32, f32)], color: impl Into<Background>) {
    if outline.len() < 3 {
        return;
    }
    let mut builder = PathBuilder::fill();
    builder.move_to(window.at(outline[0].0, outline[0].1));
    for &(x, y) in &outline[1..] {
        builder.line_to(window.at(x, y));
    }
    builder.close();
    if let Ok(path) = builder.build() {
        window.inner.paint_path(path, color);
    }
}
