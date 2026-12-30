//! Lite's illustration-specific light and movement, painted in the local
//! coordinate system of a window or a scrolled wallpaper preview.
use super::{
    Bounds,
    art::geometry,
    brush::{disc, glow, rect, shape, stroke},
    gpu::wash,
    tint,
    weather::noise,
};
use gpui::{hsla, linear_color_stop};
use litepet_scenery::canvas::Canvas as Window;
use litepet_scenery::canvas::linear_gradient;
use std::f32::consts::TAU;
type Point = (f32, f32);
const PAPER: u32 = 0xfffefa;
pub(super) fn butterfly(window: &mut Window, (x, y): Point, size: f32, alpha: f32, t: f32) {
    let scale = size / 48.;
    let tilt = 0.5 + 0.4 * (2.4 * t).sin();
    let tint = |color, a| super::tint(color, a * alpha);
    let (sin, cos) = tilt.sin_cos();
    let flap = 0.75 + 0.64 * (7. * t).sin();
    for side in [-1., 1.] {
        let p = |u: f32, v: f32| {
            let depth = u * flap.sin();
            let k = scale * 110. / (110. - depth);
            let dx = side * u * flap.cos();
            let dy = v - depth * 0.39;
            (x + k * (dx * cos - dy * sin), y + k * (dx * sin + dy * cos))
        };
        let upper = [
            p(0., 0.),
            p(4., -8.),
            p(11., -15.),
            p(19., -17.),
            p(21., -13.),
            p(18., -5.),
            p(11., 1.),
            p(0., 0.),
        ];
        let lower = [
            p(0., 0.),
            p(9., -3.),
            p(15., 1.),
            p(14., 6.),
            p(10., 10.),
            p(5., 9.),
            p(0., 0.),
        ];
        for wing in [&lower[..], &upper[..]] {
            shape(
                window,
                wing,
                linear_gradient(
                    160.,
                    linear_color_stop(tint(0x8574e5, 0.97), 0.),
                    linear_color_stop(tint(0xf0a8ef, 0.98), 1.),
                ),
            );
            stroke(window, wing, 1.35 * scale, tint(0x684699, 0.92));
        }
        shape(
            window,
            &[p(2., -2.), p(7., -8.), p(17., -13.), p(12., -5.)],
            tint(0x96edff, 0.86),
        );
        stroke(window, &[p(0., 0.), p(16., -10.)], 0.7 * scale, tint(PAPER, 0.89));
        for (u, v) in [(14., -13.), (17., -14.), (17., -10.), (10., 6.)] {
            let q = p(u, v);
            disc(window, q.0, q.1, 1.1 * scale, tint(PAPER, 0.95));
        }
        stroke(
            window,
            &[p(0., -2.), p(2., -9.), p(5., -12.)],
            0.82 * scale,
            tint(0x623d7f, 0.96),
        );
    }
    stroke(
        window,
        &[
            (x + 3. * scale * sin, y - 3. * scale * cos),
            (x - 6. * scale * sin, y + 6. * scale * cos),
        ],
        2.4 * scale,
        tint(0x593f84, 1.),
    );
}

pub(super) fn rays(window: &mut Window, bounds: Bounds, t: f32, f: f32) {
    let (x, y, width, height) = geometry(bounds);
    for (index, start) in [0.12f32, 0.27, 0.41, 0.55, 0.7, 0.86].iter().enumerate() {
        let i = index as f32;
        let breathe = 0.5 + 0.5 * (t * (0.13 + i * 0.03) + i * 1.9).sin();
        let alpha = 0.035 + 0.05 * breathe;
        let top = x + width * start + (t * 0.05 + i).sin() * 20. * f;
        let span = (26. + (i * 7.3).sin().abs() * 44.) * f;
        let fan = (top - x - width / 2.) * 0.4 + (t * 0.07 + i * 2.).sin() * height * 0.06;
        let end = y + height * 0.95;
        let outline = [
            (top, y - 10.),
            (top + span, y - 10.),
            (top + span * 2.2 + fan, end),
            (top - span * 0.6 + fan, end),
        ];
        shape(
            window,
            &outline,
            linear_gradient(
                180.,
                linear_color_stop(hsla(0.5, 0.7, 0.86, alpha), 0.),
                linear_color_stop(hsla(0.5, 0.7, 0.86, 0.), 1.),
            ),
        );
    }
}

pub(super) fn aurora(window: &mut Window, bounds: Bounds, t: f32, f: f32, busy: bool) {
    let (left, top, width, height) = geometry(bounds);
    let step = (8. * f).max(width / 200.);
    for pass in 0..2 {
        let offset = pass as f32 * 2.1;
        let base = if pass == 0 { 0.08 } else { 0.05 };
        let mut x = 0.;
        while x < width {
            let u = x / width;
            let y = top
                + height * (0.05 + pass as f32 * 0.07)
                + f * (44. * (u * 4.6 + t * 0.11 + offset).sin()
                    + 22. * (u * 12.7 - t * 0.19 + offset).sin());
            let length = f
                * (140. + 80. * (u * 3.1 - t * 0.08 + 1. + offset).sin() + 45. * (u * 9.3 + t * 0.16).sin());
            let alpha = base
                * (0.5 + 0.5 * (u * 19. + t * 0.55 + offset).sin() * (u * 6.7 - t * 0.31).sin())
                * if busy { 1.8 } else { 1. };
            if alpha >= 0.012 {
                let upper = length * 0.62;
                wash(
                    window,
                    rect(left + x, y, step, upper),
                    180.,
                    hsla(0.74, 0.7, 0.7, 0.),
                    hsla(0.44, 0.8, 0.62, alpha * 0.7),
                );
                wash(
                    window,
                    rect(left + x, y + upper, step, length - upper),
                    180.,
                    hsla(0.39, 0.95, 0.78, alpha),
                    hsla(0.39, 0.95, 0.78, 0.),
                );
            }
            x += step;
        }
    }
}

pub(super) fn night(window: &mut Window, bounds: Bounds, t: f32, f: f32, pointer: Option<Point>) {
    let (left, top, width, height) = geometry(bounds);
    let reach = width.max(height);
    for (x, y, r, color) in [
        (
            0.24 + 0.06 * (t * 0.031).sin(),
            0.3 + 0.05 * (t * 0.043).cos(),
            0.3,
            hsla(0.03, 0.55, 0.45, 0.07),
        ),
        (
            0.76 + 0.05 * (t * 0.027 + 2.).sin(),
            0.55 + 0.06 * (t * 0.037).sin(),
            0.26,
            hsla(0.74, 0.45, 0.5, 0.08),
        ),
        (
            0.5 + 0.1 * (t * 0.019).sin(),
            1.02,
            0.42,
            hsla(0.07, 0.7, 0.5, 0.07),
        ),
    ] {
        glow(
            window,
            left + width * x,
            top + height * y,
            reach * r * 0.6,
            reach * r,
            color,
        );
    }
    let (ox, oy) = pointer.map_or((0., 0.), |(x, y)| {
        ((x - width * 0.5) * 0.017, (y - height * 0.5) * 0.024)
    });
    let n = (width * height * 170. / (1_000_000. * f * f)).clamp(64., 420.) as u32;
    for i in 0..n {
        let k = 951 + i * 7;
        let depth = 0.2 + noise(k) * 0.8;
        let x = left + noise(k + 1) * width + ox * depth;
        let y = top + noise(k + 2) * height + oy * depth;
        let radius = 0.35 + noise(k + 3).powi(3) * 1.3;
        let pulse = 0.55 + 0.45 * (t * (0.4 + noise(k + 4) * 1.8) + noise(k + 5) * TAU).sin();
        let alpha = (0.25 + noise(k + 6) * 0.6) * pulse;
        if radius > 1.1 {
            glow(
                window,
                x,
                y,
                radius * f,
                radius * f * 3.,
                tint(0xf6f1e4, alpha * 0.5),
            );
        }
        disc(window, x, y, radius * f, tint(0xf6f1e4, alpha));
    }
}
