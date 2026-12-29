//! 星夜电车: the line runs through the Milky Way instead. Rails of light lie
//! between a sea of clouds and the stars, the stations float, a whale of
//! starlight comes up for air. Each arrival adds one light to a figure in
//! the sky. The weather out there is showers of meteors for
//! rain, stardust for snow, nebula for fog and, once it has cleared, polar
//! light.

use std::f32::consts::{PI, TAU};

use crate::paint::Painter;
use gpui::{App, fill, linear_color_stop, linear_gradient, px};

use super::{
    METRE, Place, Point, RAINBOW, Sim,
    figures::{FIGURES, Figure},
    journey::{ALIGHTING, BOARDING, COMING, LEAVING, Stage},
    life::Fluff,
    rgba,
    scene::{down, salt, show},
    sky::{Color, blend, hex, mix, smooth},
    studio::{Night, Piece, Set},
};
use crate::ambience::brush::{Bounds, disc, glow, rect, ring, shape, strokes};

const GOLD: Color = hex(0xffe2a0);
const PALE: Color = hex(0xdce6ff);
/// Seconds the newest star takes to get to its place.
const RISING: f32 = 2.4;
/// The whale's round, and how much of it is spent on show.
const ROUND: f32 = 66.;
const ON_SHOW: f32 = 30.;

/// What goes on up there besides what keeps to the clock.
pub(super) struct Heavens {
    glints: Vec<Glint>,
    meteors: Vec<Meteor>,
    /// Seconds since the newest star set off.
    rise: f32,
    whale: f32,
    /// Seconds since the whale last blew.
    spout: f32,
    /// Where the pointer last left a light.
    trail: Point,
}

impl Default for Heavens {
    fn default() -> Self {
        Self {
            glints: Vec::new(),
            meteors: Vec::new(),
            rise: 99.,
            whale: ON_SHOW + 20.,
            spout: 99.,
            trail: (-99., -99.),
        }
    }
}

/// A small four-pointed light, soon gone.
struct Glint {
    at: Point,
    pace: Point,
    age: f32,
    size: f32,
    color: Color,
}

/// One that was wished for.
struct Meteor {
    from: Point,
    to: Point,
    age: f32,
}

/// A star that twinkles: four fine rays and a bright middle. There are
/// hundreds of these, so they are made of what costs least to draw.
pub(super) fn spark(window: &mut Painter, (x, y): Point, r: f32, color: gpui::Hsla) {
    if color.a < 0.02 || r < 0.4 {
        return;
    }
    let half = (r * 0.09).clamp(0.3, 0.9);
    let mut ray = |at: Bounds, angle: f32| {
        let ends = (
            linear_color_stop(color, 0.),
            linear_color_stop(color.opacity(0.), 1.),
        );
        window.paint_quad(if r < 2.4 {
            fill(at, color.opacity(0.55))
        } else {
            fill(at, linear_gradient(angle, ends.0, ends.1))
        });
    };
    if r < 2.4 {
        ray(rect(x - r, y - half, r * 2., half * 2.), 0.);
        ray(rect(x - half, y - r, half * 2., r * 2.), 0.);
    } else {
        ray(rect(x, y - half, r, half * 2.), 90.);
        ray(rect(x - r, y - half, r, half * 2.), 270.);
        ray(rect(x - half, y, half * 2., r), 180.);
        ray(rect(x - half, y - r, half * 2., r), 0.);
    }
    disc(window, x, y, (r * 0.24).max(0.7), color);
}

/// A bright head with its tail, `u` of the way from one point to another.
fn meteor(window: &mut Painter, from: Point, to: Point, u: f32, wide: f32, color: Color, alpha: f32) {
    let at = |u: f32| (mix(from.0, to.0, u), mix(from.1, to.1, u));
    let tail = (u - 0.42).max(0.);
    let head = at(u.min(1.));
    let shown = alpha * smooth(0., 0.1, u) * smooth(1.35, 0.95, u);
    let end = at(tail);
    let (dx, dy) = (end.0 - head.0, end.1 - head.1);
    let far = dx.hypot(dy).max(1.);
    let (nx, ny) = (-dy / far * 1.3 * wide, dx / far * 1.3 * wide);
    let outline = [(head.0 + nx, head.1 + ny), end, (head.0 - nx, head.1 - ny)];
    let fade = linear_gradient(
        dx.atan2(-dy).to_degrees(),
        linear_color_stop(rgba(color, 0.95 * shown), 0.),
        linear_color_stop(rgba(color, 0.), 1.),
    );
    shape(window, &outline, fade);
    glow(
        window,
        head.0,
        head.1,
        1.6 * wide,
        9. * wide,
        rgba(color, 0.7 * shown),
    );
    disc(window, head.0, head.1, 1.5 * wide, rgba([1.; 3], shown));
}

/// Along a smooth line through all of the points.
fn along(points: &[Point], u: f32) -> Point {
    let far = u.clamp(0., 1.) * (points.len() - 1) as f32;
    let step = (far as usize).min(points.len() - 2);
    let t = far - step as f32;
    let p = |index: isize| points[(step as isize + index).clamp(0, points.len() as isize - 1) as usize];
    let (a, b, c, d) = (p(-1), p(0), p(1), p(2));
    let curve = |a: f32, b: f32, c: f32, d: f32| {
        0.5 * (2. * b
            + (c - a) * t
            + (2. * a - 5. * b + 4. * c - d) * t * t
            + (3. * b - a - 3. * c + d) * t * t * t)
    };
    (curve(a.0, b.0, c.0, d.0), curve(a.1, b.1, c.1, d.1))
}

impl Sim {
    pub(super) fn paint_galaxy(&self, place: &Place, window: &mut Painter, cx: &mut App) {
        let Some(set) = &self.set else {
            self.paint_haze(place, window);
            return;
        };
        self.paint_firmament(place, set, window);
        self.paint_aurora(place, window);
        self.paint_great_moon(place, set, window);
        self.paint_far_line(place, window);
        self.paint_figure(place, window, cx);
        self.paint_travellers(place, set, window);
        self.paint_cloud_sea(place, set, window);
        self.paint_isles(place, set, false, window);
        self.paint_whale(place, set, window);
        let bank = set.night(Night::Bank);
        let top = place.horizon + (24. + 3. * (self.t * 0.21).sin()) * place.f;
        self.paint_bank(bank, top, 0.5 * place.f, 0.34, 1.6, window);
        self.paint_depth(top + bank.size.1 * 0.5 * place.f, window);
        self.paint_flashes(place, window);
        self.paint_isles(place, set, true, window);
        self.paint_lanterns(place, set, window);
        self.paint_fog(place, window);
        self.paint_rails(place, set, window);
        self.paint_car(place, set, window);
        self.paint_stations(place, set, window, cx);
        self.paint_girl(place, set, window);
        self.paint_bank(
            bank,
            place.foot + (62. + 4. * (self.t * 0.27 + 2.).sin()) * place.f,
            0.86 * place.f,
            1.12,
            4.,
            window,
        );
        self.paint_drift(place, window);
        self.paint_showers(place, window);
        self.paint_rising(place, window);
        self.paint_glints(window);
        self.paint_haze(place, window);
    }

    /// The painted sky, slowly turning, and stars in front of it. Those round
    /// the pointer join hands.
    fn paint_firmament(&self, place: &Place, set: &Set, window: &mut Painter) {
        let (width, sky) = (self.size.0, set.night(Night::Sky));
        let w = width * 1.06;
        let natural = w * sky.size.1 / sky.size.0;
        let h = (place.horizon / 0.8)
            .clamp(natural * 0.72, natural)
            .max(place.horizon / 0.92);
        let sway = 0.022 * width * (self.odo * 0.00011 + self.t * 0.006).sin();
        let at = rect((width - w) * 0.5 + sway, (place.horizon - h * 0.8).min(0.), w, h);
        let clip = rect(0., 0., width, place.horizon + 30.);
        let image = sky.image(w * window.scale_factor()).clone();
        window.draw_image(clip, at, image);
        let glowing = self.mood.horizon();
        down(
            window,
            rect(0., place.horizon - 170. * place.f, width, 170. * place.f + 1.),
            rgba(glowing, 0.),
            rgba(glowing, 0.26),
        );
        let mut near = Vec::new();
        for index in 0..150 {
            let (x, u) = (salt(index, 1) * width, salt(index, 2).powf(1.3));
            let y = u * place.horizon * 0.92;
            let bright = salt(index, 3).powi(3);
            let twinkle = 0.62 + 0.38 * (self.t * (0.7 + salt(index, 4) * 1.9) + index as f32).sin();
            let close = self
                .pointer
                .map_or(0., |(px, py)| smooth(130., 30., (px - x).hypot(py - y)));
            if close > 0. {
                near.push(((x, y), close));
            }
            let alpha = ((0.3 + 0.7 * bright) * (1. - u * 0.55) * twinkle).max(close);
            let r = 0.6 + bright * 1.2 + close * 0.8;
            let color = rgba(
                blend([1.; 3], hex([0xbcd4ff, 0xffe6c4, 0xe6c8ff][index % 3]), 0.6),
                alpha,
            );
            window.paint_quad(fill(rect(x - r, y - r, r * 2., r * 2.), color).corner_radii(px(r)));
            if bright > 0.62 {
                spark(window, (x, y), r * 4.4, color.opacity(0.55));
            }
        }
        for (index, (a, one)) in near.iter().enumerate() {
            for (b, other) in &near[index + 1..] {
                let far = (a.0 - b.0).hypot(a.1 - b.1);
                if far < 86. {
                    strokes(
                        window,
                        [&[*a, *b][..]],
                        0.8,
                        rgba(PALE, 0.6 * one * other * smooth(86., 50., far)),
                    );
                }
            }
        }
    }

    /// Curtains of polar light: after a bad stretch, on clear winter nights,
    /// a little of it at dawn; and an angry red one in a storm.
    fn paint_aurora(&self, place: &Place, window: &mut Painter) {
        let weather = self.air.weather;
        let cleared = smooth(0., 2.5, self.cleared) * smooth(RAINBOW, RAINBOW - 6., self.cleared);
        let dawn = super::hues::parts(self.air.hour)[1];
        // It comes and goes.
        let now = smooth(0.1, 0.7, (self.t * 0.05 + 0.4).sin());
        let calm = (cleared
            .max(self.air.season.winter * 0.8 * now)
            .max(dawn * 0.7 * now))
            * (1. - weather.rain.max(weather.storm));
        let shown = calm.max(weather.storm * 0.8);
        if shown < 0.02 {
            return;
        }
        let bands: [(u32, u32); 3] = if weather.storm > calm {
            [(0xff5f7a, 0x7a2fae), (0xff8a5c, 0xa82f6a), (0xd050c0, 0x5a2a9a)]
        } else {
            [(0x66f5c8, 0x5a7bff), (0x7fe9ff, 0xa77bff), (0xa6ffb8, 0x5ec8ff)]
        };
        let (left, wide) = (place.right - place.stage * 1.9, place.stage * 1.95);
        // Fine enough for the folds to run into one another.
        let folds = (wide / 11.) as usize;
        let step = wide / folds as f32;
        let bands = bands.into_iter().take(if shown > 0.6 { 3 } else { 2 });
        for (band, (low, high)) in bands.enumerate() {
            let seed = band as f32 * 2.1;
            for fold in 0..folds {
                let u = fold as f32 / folds as f32;
                let wave = (u * 7. + self.t * 0.16 + seed).sin() * 0.5
                    + (u * 17. - self.t * 0.23 + seed).sin() * 0.24;
                let foot = self.tab_bottom
                    + (0.5 + 0.12 * band as f32 + 0.1 * wave) * (place.horizon - self.tab_bottom);
                let tall = (172.
                    + 62. * (u * 11. + self.t * 0.31 + seed).sin()
                    + 34. * (u * 31. + self.t * 0.8).sin())
                    * place.f;
                let pulse = 0.5 + 0.5 * (u * 23. - self.t * 0.5 + seed * 3.).sin();
                let rays =
                    0.66 + 0.34 * (u * 83. + self.t * 0.8 + seed).sin() * (u * 37. - self.t * 0.5).cos();
                let much = shown * (0.1 + 0.4 * pulse) * rays * smooth(0., 0.16, u) * smooth(1., 0.84, u);
                if much < 0.012 {
                    continue;
                }
                let (from, to) = (rgba(hex(high), 0.), rgba(hex(low), much));
                let x = left + fold as f32 * step;
                down(window, rect(x, foot - tall, step, tall), from, to);
                down(window, rect(x, foot, step, 46. * place.f), to, rgba(hex(low), 0.));
            }
        }
    }

    fn great_moon(&self, place: &Place) -> (Point, f32) {
        let along = (self.air.hour / 24. * TAU).sin();
        (
            (
                place.right - place.stage * (0.135 + 0.03 * along),
                place.horizon - (158. + 26. * along) * place.f,
            ),
            60. * place.f,
        )
    }

    fn paint_great_moon(&self, place: &Place, set: &Set, window: &mut Painter) {
        let ((x, y), r) = self.great_moon(place);
        let full = 0.5 - 0.5 * (self.moon_shown() * TAU).cos();
        let much = (0.35 + 0.65 * full) * (1. - 0.6 * self.air.weather.storm);
        glow(
            window,
            x,
            y,
            r * 1.5,
            r * 3.4,
            rgba(blend(self.mood.horizon(), GOLD, 0.4), 0.42 * much),
        );
        glow(window, x, y, r * 1.02, r * 0.8, rgba(hex(0xffedc4), 0.62 * much));
        show(window, set.night(Night::Moon), rect(x - r, y - r, r * 2., r * 2.));
    }

    /// Never quite the new moon: there would be nothing to see.
    pub(super) fn moon_shown(&self) -> f32 {
        self.moon.clamp(0.13, 0.87)
    }

    /// The line further on: one great curve up into the Milky Way, and
    /// another tram on it.
    fn paint_far_line(&self, place: &Place, window: &mut Painter) {
        let (f, right, stage, horizon) = (place.f, place.right, place.stage, place.horizon);
        let points = [
            (right - stage * 1.5, horizon + 8. * f),
            (right - stage * 0.78, horizon - 14. * f),
            (right - stage * 0.26, horizon - 74. * f),
            (right - stage * 0.07, horizon - 176. * f),
            (right - stage * 0.12, horizon - 292. * f),
            (right - stage * 0.42, horizon - 420. * f),
            (right - stage * 0.86, horizon - 640. * f),
        ];
        const STEPS: usize = 84;
        let near = |u: f32| (1. - u).powf(0.8);
        for part in 0..7 {
            let (from, to) = (part * STEPS / 7, (part + 1) * STEPS / 7);
            let line: Vec<Point> = (from..=to)
                .map(|step| along(&points, step as f32 / STEPS as f32))
                .collect();
            let u = part as f32 / 7.;
            strokes(
                window,
                [&line[..]],
                (0.5 + 3.4 * near(u)) * f,
                rgba(hex(0xd6b8ff), 0.09 + 0.07 * near(u)),
            );
            strokes(
                window,
                [&line[..]],
                (0.55 + 0.9 * near(u)) * f,
                rgba(GOLD, 0.16 + 0.6 * near(u)),
            );
        }
        for index in 0..34 {
            let u = (salt(index, 201) + self.t * 0.012).fract();
            let (x, y) = along(&points, u);
            let beat = (self.t * (1. + 2. * salt(index, 202)) + index as f32)
                .sin()
                .max(0.);
            spark(
                window,
                (x, y + (salt(index, 203) - 0.5) * 7. * near(u)),
                (1. + 2.6 * near(u)) * f,
                rgba(GOLD, 0.8 * beat),
            );
        }
        let u = (self.t / 52. + 0.2).fract();
        let ((x, y), s) = (along(&points, u), (0.42 + 0.75 * near(u)) * f);
        let shown = smooth(0., 0.05, u) * smooth(1., 0.9, u);
        glow(
            window,
            x,
            y - 4. * s,
            6. * s,
            15. * s,
            rgba(hex(0xffd98c), 0.65 * shown),
        );
        let part = |window: &mut Painter, dx: f32, dy: f32, w: f32, h: f32, r: f32, c: u32| {
            window.paint_quad(
                fill(rect(x + dx * s, y + dy * s, w * s, h * s), rgba(hex(c), shown)).corner_radii(px(r * s)),
            );
        };
        part(window, -9., -11., 18., 10., 3., 0x25308a);
        part(window, -8.2, -8.6, 16.4, 4.6, 1.2, 0xffe6a6);
        for dx in [-3.6, 1.8] {
            part(window, dx, -8.6, 1.2, 4.6, 0., 0x25308a);
        }
    }

    /// Count arrivals over the entire line. Discarding old stations from the
    /// local route must never reset the constellation while it is visible.
    pub(super) fn figure(&self) -> (&'static Figure, usize, usize) {
        let mut which = (self.story.key % FIGURES.len() as u64) as usize;
        let cycle = FIGURES.iter().map(|f| f.points.len() as u64).sum::<u64>();
        let arrived = self.story.base + self.reached as u64;
        let mut left = if arrived == 0 {
            0
        } else {
            ((arrived - 1) % cycle + 1) as usize
        };
        while left > FIGURES[which].points.len() {
            left -= FIGURES[which].points.len();
            which = (which + 1) % FIGURES.len();
        }
        (&FIGURES[which], self.reached.saturating_sub(left), left)
    }

    fn star_place(&self, place: &Place, (x, y): Point) -> Point {
        let f = place.f;
        let (left, top) = (place.right - place.stage * 0.98, self.tab_bottom + 40. * f);
        let float = (self.t * 0.23).sin() * 3.;
        (left + x * 208. * f, top + float + y * 158. * f)
    }

    fn paint_figure(&self, place: &Place, window: &mut Painter, cx: &mut App) {
        let (figure, from, lit) = self.figure();
        let rising = self.heavens.rise < RISING;
        let up = lit - usize::from(rising && lit > 0);
        let whole = up == figure.points.len();
        let shine = if whole {
            0.8 + 0.2 * (self.t * 1.3).sin()
        } else {
            0.78
        };
        let at = |index: usize| self.star_place(place, figure.points[index]);
        let (mut drawn, mut hinted) = (Vec::new(), Vec::new());
        for (a, b) in figure.joins {
            let (a, b) = (usize::from(*a), usize::from(*b));
            let (p, q) = (at(a), at(b));
            let far = (p.0 - q.0).hypot(p.1 - q.1).max(1.);
            let cut = 6. * place.f / far;
            let line = [
                (mix(p.0, q.0, cut), mix(p.1, q.1, cut)),
                (mix(q.0, p.0, cut), mix(q.1, p.1, cut)),
            ];
            if a < up && b < up {
                drawn.push(line)
            } else {
                hinted.push(line)
            }
        }
        strokes(window, hinted.iter().map(|line| &line[..]), 0.8, rgba(PALE, 0.3));
        strokes(window, drawn.iter().map(|line| &line[..]), 1.3, rgba(GOLD, shine));
        let read = self.reached;
        let mut told = None;
        for index in 0..figure.points.len() {
            let (x, y) = at(index);
            if index >= up {
                disc(window, x, y, 1.9, rgba(PALE, 0.75));
                continue;
            }
            let turn = from + index;
            let near = self.pointer.is_some_and(|(px, py)| (px - x).hypot(py - y) < 13.);
            if near {
                told = Some((turn + 1, (x, y)));
            }

            let here = turn + 1 == read;
            let color = GOLD;
            let beat = 0.8 + 0.2 * (self.t * (1.1 + salt(turn, 211)) + turn as f32).sin();
            let r = (6. + if here { 2.6 } else { 0. } + if near { 2.6 } else { 0. }) * place.f * beat;
            glow(
                window,
                x,
                y,
                2.4 * place.f,
                (if here { 15. } else { 9. }) * place.f,
                rgba(color, 0.75),
            );
            spark(window, (x, y), r * 1.7, rgba(blend(color, [1.; 3], 0.45), 0.95));
            if here {
                let u = (self.t * 0.45).fract();
                ring(
                    window,
                    x,
                    y,
                    (5. + 11. * u) * place.f,
                    1.,
                    rgba(color, 0.6 * (1. - u)),
                );
            }
        }
        // Its name, for whoever comes near, and when a star has just come up.
        let (left, top) = self.star_place(place, (0., 0.));
        let (right, foot) = self.star_place(place, (1., 1.));
        let about = self
            .pointer
            .is_some_and(|(px, py)| px > left - 20. && px < right + 20. && py > top - 20. && py < foot + 20.);
        let fresh = smooth(RISING, RISING + 0.5, self.heavens.rise) * smooth(9., 7., self.heavens.rise);
        let shown = if about { 1. } else { fresh };
        if shown > 0.02 && lit > 0 && window.zoom() > 0.5 {
            let text = match told {
                Some((stop, _)) => format!("第 {} 站", self.story.base + stop as u64),
                None => format!("{} {}/{}", figure.name, up, figure.points.len()),
            };
            super::scene::write(
                &text,
                ((left + right) / 2., foot + 10. * place.f),
                11.,
                rgba(GOLD, 0.95 * shown),
                window,
                cx,
            );
        }
    }

    /// The newest star on its way from the tram to its place.
    fn paint_rising(&self, place: &Place, window: &mut Painter) {
        let u = self.heavens.rise / RISING;
        let (figure, _, lit) = self.figure();
        if u >= 1. || lit == 0 {
            return;
        }
        let to = self.star_place(place, figure.points[lit - 1]);
        let from = (place.x, place.rail - 150. * place.f);
        let at = |u: f32| {
            let t = smooth(0., 1., u);
            (
                mix(from.0, to.0, t) + (t * PI).sin() * 60. * place.f,
                mix(from.1, to.1, t),
            )
        };
        for index in 1..20 {
            let back = u - index as f32 * 0.018;
            if back > 0. {
                let (x, y) = at(back);
                spark(
                    window,
                    (
                        x + (salt(index, 215) - 0.5) * 9.,
                        y + (salt(index, 216) - 0.5) * 9.,
                    ),
                    (6.5 - index as f32 * 0.28) * place.f,
                    rgba(GOLD, 0.85 * (1. - index as f32 / 20.)),
                );
            }
        }
        let (x, y) = at(u);
        glow(window, x, y, 5. * place.f, 26. * place.f, rgba(GOLD, 0.95));
        spark(window, (x, y), 13. * place.f, rgba([1.; 3], 1.));
    }

    /// Whoever else is about: cranes of paper, a comet, and on the right days
    /// a sleigh.
    fn paint_travellers(&self, place: &Place, set: &Set, window: &mut Painter) {
        let f = place.f;
        let (u, comet) = ((self.t % 96. - 18.) / 8., set.night(Night::Comet));
        if (0. ..1.).contains(&u) {
            let w = 190. * f;
            let h = w * comet.size.1 / comet.size.0;
            let x = place.right + 60. - u * (place.stage * 1.7 + 260.);
            show(
                window,
                comet,
                rect(x, self.tab_bottom - 90. * f + (place.right + 60. - x) * 0.4, w, h),
            );
        }
        if self.feast == Some(super::almanac::Feast::Christmas) {
            let (u, sleigh) = ((self.t % 42.) / 17., set.night(Night::Sleigh));
            if u < 1. {
                let ((_, moon), _) = self.great_moon(place);
                let w = 158. * f;
                let way = |u: f32| {
                    (
                        place.right + 30. - u * (place.stage * 1.75 + w),
                        moon - 24. * f - (u * 5.).sin() * 34. * f - u * 60. * f,
                    )
                };
                for index in 0..46 {
                    let back = salt(index, 221) * 0.16;
                    let (x, y) = way((u - back).max(0.));
                    let fall = back * 170. * f * salt(index, 222);
                    let beat = (self.t * 6. + index as f32 * 2.).sin().max(0.2);
                    spark(
                        window,
                        (x + w * 0.92, y + 38. * f + fall),
                        4.2 * f * (1. - back / 0.17),
                        rgba(GOLD, 0.9 * beat * smooth(0., 0.03, u - back)),
                    );
                }
                let (x, y) = way(u);
                show(window, sleigh, rect(x, y, w, w * sleigh.size.1 / sleigh.size.0));
            }
        }
        let crane = set.night(Night::Crane);
        for (index, (x, y, size)) in self.flock().enumerate() {
            let w = size * 4.4 * f;
            // It beats its wings, now and then only gliding.
            let beat = (self.t * 4.6 + index as f32 * 1.3).sin()
                * smooth(-0.4, 0.5, (self.t * 0.6 + index as f32).sin());
            let h = w * crane.size.1 / crane.size.0 * (0.94 + 0.13 * beat);
            show(window, crane, rect(x - w / 2., y - h * (0.72 + 0.1 * beat), w, h));
        }
    }

    fn paint_cloud_sea(&self, place: &Place, set: &Set, window: &mut Painter) {
        let foot = blend(self.mood.deep, self.mood.shade[0], 0.5);
        down(
            window,
            rect(0., place.horizon, self.size.0, self.size.1 - place.horizon),
            rgba(self.mood.near, 1.),
            rgba(foot, 1.),
        );
        self.paint_bank(
            set.night(Night::Sea),
            place.horizon - 7. * place.f,
            0.78 * place.f,
            0.07,
            0.35,
            window,
        );
        let light = self.mood.horizon();
        down(
            window,
            rect(0., place.horizon - 5. * place.f, self.size.0, 44. * place.f),
            rgba(light, 0.5),
            rgba(light, 0.),
        );
        // What the moon lays on the clouds.
        let ((x, _), _) = self.great_moon(place);
        for (dy, wide, much) in [(8., 60., 0.34), (26., 96., 0.26), (52., 140., 0.18)] {
            let at = rect(
                x - wide * place.f,
                place.horizon + (dy - 5.) * place.f,
                wide * 2. * place.f,
                10. * place.f,
            );
            super::scene::halo(window, at, 26. * place.f, rgba(hex(0xffe6bc), much));
        }
        for index in 0..18 {
            let u = salt(index, 231);
            let beat = (self.t * (0.8 + salt(index, 232)) + index as f32 * 1.9)
                .sin()
                .max(0.);
            let at = (
                x + (salt(index, 233) - 0.5) * (60. + 220. * u) * place.f,
                place.horizon + (4. + 70. * u) * place.f,
            );
            spark(
                window,
                at,
                (1.6 + 2.4 * u) * place.f,
                rgba(hex(0xfff0d2), 0.9 * beat),
            );
        }
    }

    /// What lies under the clouds.
    fn paint_depth(&self, top: f32, window: &mut Painter) {
        let hue = super::hues::Hue::at(&self.air);
        // As the lowest row of the bank's picture, then deeper.
        let (from, to) = (hue.on(hex(0x112a8f), 1.), hue.on(hex(0x0c1a66), 1.));
        down(
            window,
            rect(0., top - 2., self.size.0, (self.size.1 - top + 2.).max(0.)),
            rgba(from, 1.),
            rgba(to, 1.),
        );
    }

    /// A row of clouds without an end, `k` pixels for each of its own.
    fn paint_bank(&self, piece: &Piece, top: f32, k: f32, pace: f32, drift: f32, window: &mut Painter) {
        // It carries a little of its other end at either side.
        const SPARE: f32 = 4.;
        let scale = window.scale_factor();
        let step = (piece.size.0 - SPARE * 2.) * k;
        let shift = (self.odo * pace + self.t * drift).rem_euclid(step);
        let image = piece.image(piece.size.0 * k * scale).clone();
        let whole = |x: f32| (x * scale).round() / scale;
        let top = whole(top);
        for index in 0..(self.size.0 / step) as usize + 2 {
            let (from, to) = (
                whole(index as f32 * step - shift),
                whole((index + 1) as f32 * step - shift),
            );
            if to < 0. || from > self.size.0 {
                continue;
            }
            let at = rect(from - SPARE * k, top, piece.size.0 * k, piece.size.1 * k);
            window.draw_image(
                rect(from, top, to - from, piece.size.1 * k - 1.),
                at,
                image.clone(),
            );
        }
    }

    /// Islands floating by: those that go with a station, and those met on
    /// the way, with a planet or a jellyfish among them.
    fn paint_isles(&self, place: &Place, set: &Set, close: bool, window: &mut Painter) {
        const OF_TOOL: [usize; 5] = [5, 3, 1, 2, 0];
        const OTHER: [usize; 5] = [4, 0, 5, 1, 2];
        let f = place.f;
        let mut isles: Vec<(usize, f32, f32, f32)> = Vec::new();
        for islet in self.passing.iter().filter(|islet| (islet.near > 0.5) == close) {
            let high = 40. + 120. * salt((islet.near * 9973.) as usize, 241);
            isles.push((islet.which, islet.x, place.horizon - high * f, islet.near));
        }
        for (station, offset) in self.stations_in_view(place) {
            let turn = station
                .checked_sub(1)
                .and_then(|index| self.story.turns.get(index));
            let seed = turn.map_or(self.story.key | 1, |turn| turn.seed);
            let first = turn
                .and_then(|turn| turn.works.first())
                .map_or((seed % 5) as usize, |thing| thing.islet(seed));
            let spread = (seed >> 17 & 31) as f32 - 16.;
            if close {
                isles.push((
                    OF_TOOL[first],
                    place.x + offset * 0.62 + (268. + spread * 0.4) * f,
                    place.horizon - 6. * f,
                    0.6,
                ));
            } else {
                isles.push((
                    OTHER[(first + (seed >> 9) as usize % 4) % 5],
                    place.x + offset * 0.4 - (316. - spread * 2.) * f,
                    place.horizon - (52. + spread) * f,
                    0.4,
                ));
                isles.push((
                    OF_TOOL[(first + 2) % 5],
                    place.x + offset * 0.3 - (90. + spread * 2.) * f,
                    place.horizon - (34. - spread) * f,
                    0.18,
                ));
            }
        }
        isles.sort_by(|a, b| a.3.total_cmp(&b.3));
        for (index, (which, x, y, near)) in isles.into_iter().enumerate() {
            let y = y
                + (self.t * (0.35 + 0.1 * near) + index as f32 * 2.3 + which as f32).sin()
                    * (2. + 4. * near)
                    * f;
            match which {
                6 => self.paint_afloat(set.night(Night::Planet), (x, y - 90. * f), 150. * f, window),
                7 => {
                    let pulse = (self.t * 1.7).sin();
                    self.paint_afloat(
                        set.night(Night::Jelly),
                        (x, y - 40. * f + pulse * 6. * f),
                        (74. - 4. * pulse) * f,
                        window,
                    );
                }
                _ => {
                    let m = METRE * f * (0.26 + 0.46 * near);
                    let piece = set.islet(which);
                    let (w, h) = (piece.size.0 * m, piece.size.1 * m);
                    if x + w < -20. || x - w > self.size.0 + 20. {
                        continue;
                    }
                    if which == 0 {
                        self.paint_beam((x - w / 2. + 0.527 * w, y - h / 2. + 0.115 * h), m, window);
                    }
                    show(window, piece, rect(x - w / 2., y - h / 2., w, h));
                }
            }
        }
    }

    fn paint_afloat(&self, piece: &Piece, (x, y): Point, w: f32, window: &mut Painter) {
        let h = w * piece.size.1 / piece.size.0;
        show(window, piece, rect(x - w / 2., y - h / 2., w, h));
    }

    /// The lighthouse turns its light on the clouds.
    fn paint_beam(&self, (x, y): Point, m: f32, window: &mut Painter) {
        glow(window, x, y, 0.8 * m, 2.2 * m, rgba(hex(0xffe9a8), 0.8));
        for side in [0., PI] {
            let (sin, cos) = (self.t * 0.5 + side).sin_cos();
            let (long, wide) = (cos * 15. * m, (0.5 + 1.8 * cos.abs()) * m);
            let strength = (0.16 + 0.2 * sin.max(0.)) * smooth(0.05, 0.5, cos.abs());
            let beam = [
                (x, y - 0.2 * m),
                (x + long, y - wide + sin * 0.6 * m),
                (x + long, y + wide + sin * 0.6 * m),
                (x, y + 0.2 * m),
            ];
            let light = rgba(hex(0xfff1c2), strength);
            let (near, far) = if cos > 0. {
                (light, light.opacity(0.))
            } else {
                (light.opacity(0.), light)
            };
            shape(
                window,
                &beam,
                linear_gradient(90., linear_color_stop(near, 0.), linear_color_stop(far, 1.)),
            );
        }
    }

    /// How high the whale's way lies at a place: under the clouds, but for
    /// two leaps.
    fn whale_way(&self, place: &Place, x: f32) -> f32 {
        let f = place.f;
        let leap = [place.right - place.stage * 0.5, place.right - place.stage * 1.42]
            .into_iter()
            .map(|middle| (1. - ((x - middle) / (262. * f)).powi(2)).max(0.))
            .fold(0., f32::max);
        place.horizon + (132. - 176. * leap) * f
    }

    /// Where its nose is, and how long it is, while it is about.
    fn whale_nose(&self, place: &Place) -> Option<(f32, f32)> {
        let u = self.heavens.whale / ON_SHOW;
        let long = 226. * place.f;
        (u < 1.).then(|| (place.right + 40. - u * (place.stage * 2.2 + long), long))
    }

    /// It is drawn in upright strips, each where its own part of the way
    /// lies, so that it bends along it; the tail beats.
    fn paint_whale(&self, place: &Place, set: &Set, window: &mut Painter) {
        let Some((nose, long)) = self.whale_nose(place) else {
            return;
        };
        let piece = set.night(Night::Whale);
        let high = long * piece.size.1 / piece.size.0;
        let scale = window.scale_factor();
        let image = piece.image(long * scale).clone();
        let whole = |x: f32| (x * scale).round() / scale;
        let part = (3. * scale).round().max(1.) / scale;
        let (mut x, end) = (whole(nose), nose + long);
        while x < end {
            let u = (x + part / 2. - nose) / long;
            let beat = (self.t * 2.3 - u * 3.4).sin() * 8. * place.f * u * u;
            let y = self.whale_way(place, x + part / 2.) + beat - high / 2.;
            if x + part > 0. && x < self.size.0 && y < place.horizon + 110. * place.f {
                window.draw_image(rect(x, y, part, high), rect(nose, y, long, high), image.clone());
            }
            x += part;
        }
        if self.heavens.spout < 2.4 {
            let (x, y) = (
                nose + long * 0.2,
                self.whale_way(place, nose + long * 0.2) - high * 0.46,
            );
            for index in 0..34 {
                let u = self.heavens.spout * (0.75 + 0.4 * salt(index, 251)) - 0.5 * salt(index, 252);
                if (0. ..1.).contains(&u) {
                    let side = (salt(index, 253) - 0.5) * 74. * u * place.f;
                    let up = (u * (1.75 - u) * 1.3) * 62. * place.f;
                    spark(
                        window,
                        (x + side, y - up),
                        (2. + 4.5 * salt(index, 254)) * place.f * (1. - u * 0.6),
                        rgba(if index % 3 == 0 { GOLD } else { hex(0xbfe6ff) }, 1. - u),
                    );
                }
            }
        }
    }

    /// Lightning inside the clouds.
    fn paint_flashes(&self, place: &Place, window: &mut Painter) {
        if self.flash < 0.02 {
            return;
        }
        let round = (self.since_struck().floor() + self.t) as usize / 7;
        for index in 0..3 {
            let x = place.right - place.stage * 1.5 * salt(round * 3 + index, 261);
            let y = place.horizon + (30. + 60. * salt(round * 3 + index, 262)) * place.f;
            glow(
                window,
                x,
                y,
                34. * place.f,
                120. * place.f,
                rgba(hex(0xf3d6ff), 0.75 * self.flash),
            );
        }
    }

    /// Lanterns of the new year, let go of somewhere below the clouds.
    fn paint_lanterns(&self, place: &Place, set: &Set, window: &mut Painter) {
        if self.feast != Some(super::almanac::Feast::Lanterns) {
            return;
        }
        let piece = set.night(Night::Lantern);
        for index in 0..24 {
            let far = salt(index, 271);
            let u = (self.t * (0.011 + 0.009 * far) + salt(index, 272)).fract();
            let x = place.right - salt(index, 273) * place.stage * 1.7
                + (self.t * 0.3 + index as f32).sin() * 12. * far
                - u * 50.;
            let y = mix(place.horizon + 60. * place.f, self.tab_bottom - 50., u);
            let w = (9. + 25. * far * far) * place.f;
            let flicker = 0.8 + 0.2 * (self.t * 5. + index as f32 * 3.).sin();
            glow(
                window,
                x,
                y + w * 0.3,
                w * 0.4,
                w * 0.9,
                rgba(hex(0xffb25e), 0.6 * flicker),
            );
            self.paint_afloat(piece, (x, y), w, window);
        }
    }

    /// Two threads of light with sleepers of glass between them. They shine
    /// where the tram is, and are only hinted at elsewhere.
    fn paint_rails(&self, place: &Place, set: &Set, window: &mut Painter) {
        let (f, width) = (place.f, self.size.0);
        let y = place.rail;
        let sleeper = set.night(Night::Sleeper);
        let (gap, w) = (64. * f, 46. * f);
        let h = w * sleeper.size.1 / sleeper.size.0;
        let shift = self.odo.rem_euclid(gap);
        for index in 0..(width / gap) as usize + 3 {
            let x = index as f32 * gap - shift - w * 0.5;
            show(window, sleeper, rect(x, y + 0.5 * f, w, h));
        }
        // The light they stand in, soft above and below.
        let (gold, none) = (rgba(hex(0xffcf9a), 0.3), rgba(hex(0xffcf9a), 0.));
        down(window, rect(0., y - 15. * f, width, 14. * f), none, gold);
        window.paint_quad(fill(rect(0., y - 1. * f, width, 10. * f), gold));
        down(window, rect(0., y + 9. * f, width, 18. * f), gold, none);
        let tram = self.tram(place).map(|(x, _)| x + 5. * METRE * f);
        let bright = |x: f32| tram.map_or(0.5, |at| 0.36 + 0.64 * smooth(620. * f, 170. * f, (x - at).abs()));
        const PARTS: usize = 24;
        for part in 0..PARTS {
            let (a, b) = (
                width * part as f32 / PARTS as f32,
                width * (part + 1) as f32 / PARTS as f32,
            );
            let (from, to) = (bright(a), bright(b));
            let mut thread = |y: f32, thick: f32, c: Color, much: f32| {
                let ends = (rgba(c, much * from), rgba(c, much * to));
                window.paint_quad(fill(
                    rect(a, y, b - a + 0.3, thick),
                    linear_gradient(90., linear_color_stop(ends.0, 0.), linear_color_stop(ends.1, 1.)),
                ));
            };
            for (at, thick) in [(-1.5, 1.4), (7.5, 2.2)] {
                thread(y + (at - 0.9) * f, (thick + 1.8) * f, hex(0xffd59a), 0.5);
                thread(y + at * f, thick * f, hex(0xfff6dc), 1.);
            }
        }
        for index in 0..30 {
            let rate = self.t * (0.5 + 0.5 * salt(index, 281)) + salt(index, 282);
            let (round, u) = (rate as usize, rate.fract());
            let x = (salt(index + round * 37, 283) * width - self.odo).rem_euclid(width);
            let up = (4. + 26. * salt(index, 284)) * u * f;
            spark(
                window,
                (x, y + 4. * f - up),
                (1.4 + 2.6 * salt(index, 285)) * f,
                rgba(GOLD, (1. - u) * smooth(0., 0.15, u) * (0.35 + 0.65 * bright(x))),
            );
        }
        if self.signal > 0.02 {
            // It comes up out of the clouds.
            let signal = set.night(Night::Signal);
            let (w, x) = (44. * f, place.x + 224. * f);
            let h = w * signal.size.1 / signal.size.0;
            let top = y + 5. * f - h + (1. - smooth(0., 1., self.signal)) * 150. * f;
            show(window, signal, rect(x, top, w, h));
            let lamp = (x + 0.717 * w, top + 0.425 * h);
            let beat = self.signal * (0.8 + 0.2 * (self.t * 3.4).sin());
            glow(
                window,
                lamp.0,
                lamp.1,
                14. * f,
                46. * f,
                rgba(hex(0xff4d62), 0.7 * beat),
            );
            glow(window, lamp.0, lamp.1, 8. * f, 12. * f, rgba(hex(0xff5a66), beat));
            disc(window, lamp.0, lamp.1, 8.2 * f, rgba(hex(0xff4a5c), 0.95 * beat));
            disc(
                window,
                lamp.0 - 2. * f,
                lamp.1 - 2.4 * f,
                2.4 * f,
                rgba(hex(0xffe0dc), 0.9 * beat),
            );
        }
    }

    /// The tram with its cat's ears, and the light it leaves behind.
    fn paint_car(&self, place: &Place, set: &Set, window: &mut Painter) {
        let Some((x, y)) = self.tram(place) else { return };
        let Some(journey) = &self.journey else { return };
        let (f, m) = (place.f, METRE * place.f);
        let foot = y + 6. * f;
        let pace = match journey.stage {
            Stage::Coming => (1. - journey.t / COMING).clamp(0., 1.),
            Stage::Leaving => (journey.t / LEAVING).clamp(0., 1.),
            Stage::Riding => (journey.speed / 380. / f).min(1.),
            _ => 0.,
        };
        if pace > 0.04 {
            let long = 390. * f * pace;
            // Ribbons in the colours of a rainbow, each soft at its edges.
            const STEPS: usize = 26;
            // How far behind the tram, and the middle and half the width there.
            let flow = |step: usize| {
                let u = step as f32 / STEPS as f32;
                let swing =
                    ((u * 5.2 - self.t * 2.6).sin() * 20. + (u * 9. - self.t * 3.7).sin() * 7.) * u * f;
                (
                    x + 14. * f - u * long,
                    foot - (66. - 8. * u) * f + swing,
                    50. * (1. - 0.72 * u * u) * f,
                )
            };
            let colors = [0xffdf9a, 0xffb0c8, 0xe79bff, 0xa39bff, 0x86c4ff, 0x86f0e6];
            let edge = |share: f32| (0..=STEPS).map(move |step| (step, share));
            let at = |(step, share): (usize, f32)| {
                let (x, y, half) = flow(step);
                (x, y - half + half * 2. * share)
            };
            for (index, c) in colors.into_iter().enumerate() {
                let (above, below) = (index as f32 / 6., (index + 1) as f32 / 6.);
                let outline: Vec<Point> = edge(above).map(at).chain(edge(below).map(at).rev()).collect();
                let (none, some) = (rgba(hex(c), 0.), rgba(hex(c), 0.8 * pace));
                shape(
                    window,
                    &outline,
                    linear_gradient(90., linear_color_stop(none, 0.), linear_color_stop(some, 1.)),
                );
            }
            for (share, much) in [(0., 0.8), (0.36, 0.45), (0.7, 0.45), (1., 0.8)] {
                let line: Vec<Point> = edge(share).map(at).collect();
                strokes(
                    window,
                    [&line[..]],
                    1.3 * f,
                    linear_gradient(
                        90.,
                        linear_color_stop(rgba([1.; 3], 0.), 0.),
                        linear_color_stop(rgba([1.; 3], much * pace), 1.),
                    ),
                );
            }
            for index in 0..70 {
                let u = (self.t * (0.8 + 0.7 * salt(index, 291)) + salt(index, 292)).fract();
                let at = (
                    x + 8. * f - u * long * (0.7 + 0.6 * salt(index, 293)),
                    foot - (8. + 116. * salt(index, 294)) * f + (u * 6. + index as f32).sin() * 7. * f,
                );
                let c = [GOLD, hex(0xbfe6ff), hex(0xffc2e6)][index % 3];
                spark(
                    window,
                    at,
                    (1.6 + 4.4 * salt(index, 295)) * f * (1. - 0.6 * u),
                    rgba(c, (1. - u) * pace),
                );
            }
        }
        glow(
            window,
            x + 5. * m,
            foot - 2. * f,
            100. * f,
            34. * f,
            rgba(hex(0xffd08a), 0.24),
        );
        let piece = set.train();
        let (w, h) = (piece.size.0 * m, piece.size.1 * m);
        show(window, piece, rect(x, foot - h, w, h));
        let aboard = match journey.stage {
            Stage::Boarding => journey.t > BOARDING * 0.72,
            Stage::Riding => true,
            Stage::Alighting => journey.t < ALIGHTING * 0.2,
            _ => false,
        };
        if aboard {
            let pane = rect(x + 6. * m, foot - 4.34 * m, 1.54 * m, 1.6 * m);
            self.paint_passenger((x + 6.77 * m, foot - 2.76 * m), pane, set, window);
            let glare = |a: f32, b: f32| {
                [
                    (x + a * m, foot - 4.32 * m),
                    (x + b * m, foot - 4.32 * m),
                    (x + (b - 0.8) * m, foot - 2.78 * m),
                    (x + (a - 0.8) * m, foot - 2.78 * m),
                ]
            };
            shape(window, &glare(7.1, 7.42), rgba([1.; 3], 0.16));
        }
        let (lx, ly) = (x + 9.78 * m, foot - 1.77 * m);
        glow(window, lx, ly, 0.34 * m, 1.1 * m, rgba(hex(0xffeeb8), 0.85));
        let light = rgba(hex(0xfff0c0), 0.34);
        let beam = [
            (lx, ly - 4. * f),
            (lx + 8.5 * m, ly - 1.1 * m),
            (lx + 8.5 * m, ly + 2. * m),
            (lx, ly + 4. * f),
        ];
        shape(
            window,
            &beam,
            linear_gradient(
                90.,
                linear_color_stop(light, 0.),
                linear_color_stop(light.opacity(0.), 1.),
            ),
        );
        glow(
            window,
            x + 0.16 * m,
            foot - 1.66 * m,
            0.16 * m,
            0.6 * m,
            rgba(hex(0xff5b6b), 0.8),
        );
        self.paint_riders(place, set, (x, foot), window);
    }

    /// Meteors when it rains, stardust when it snows, and those wished for.
    fn paint_showers(&self, place: &Place, window: &mut Painter) {
        let weather = self.air.weather;
        let tall = place.foot - self.tab_bottom;
        for index in 0..(26. * weather.rain) as usize {
            let rate = self.t * (0.32 + 0.3 * salt(index, 301)) + salt(index, 302);
            let (round, u) = (rate as usize, rate.fract() * 1.5);
            let seed = index + round * 53;
            let near = 0.6 + 0.9 * salt(seed, 303);
            let from = (
                place.right + 160. - salt(seed, 304) * place.stage * 1.9,
                self.tab_bottom - 30. + salt(seed, 305) * tall * 0.5,
            );
            let long = (180. + 220. * salt(seed, 306)) * near * place.f;
            meteor(
                window,
                from,
                (from.0 - long, from.1 + long * 0.55),
                u,
                near * 1.25,
                hex([0xcfe2ff, 0xffe9bc, 0xf6ccff][seed % 3]),
                0.95 * weather.rain,
            );
        }
        // Even on a clear night one falls now and then.
        let (round, u) = ((self.t / 9.) as usize, (self.t % 9.) / 1.1);
        if u < 1.4 && self.t > 4. {
            let from = (
                place.right - place.stage * 1.4 * salt(round, 5),
                self.tab_bottom + 20. + 120. * salt(round, 6),
            );
            let long = (200. + 130. * salt(round, 7)) * place.f;
            meteor(
                window,
                from,
                (from.0 - long, from.1 + long * 0.46),
                u,
                1.2,
                hex(0xfff0cc),
                1.,
            );
        }
        for wished in &self.heavens.meteors {
            meteor(
                window,
                wished.from,
                wished.to,
                wished.age / 0.9,
                1.7,
                hex(0xffe9b8),
                1.,
            );
        }
        let dust = weather.snow.max(self.air.season.winter * 0.2);
        for index in 0..(300. * dust) as usize {
            let near = salt(index, 311).powi(2);
            let u = (self.t * (0.02 + 0.035 * near) + salt(index, 312)).fract();
            let span = place.right - place.left + 60.;
            let blown = self.t * (5. + 40. * weather.wind) * (0.4 + near) + self.odo * (0.2 + 0.6 * near);
            let x = place.left - 30.
                + (salt(index, 313) * span + (self.t * 0.5 + index as f32).sin() * 12. - blown)
                    .rem_euclid(span);
            let y = self.tab_bottom + u * (self.size.1 - self.tab_bottom);
            let beat = 0.35
                + 0.65
                    * (self.t * (1.4 + 2. * salt(index, 314)) + index as f32)
                        .sin()
                        .max(0.);
            let c = [GOLD, PALE, hex(0xffcdec)][index % 3];
            let shown = beat * smooth(0., 0.05, u) * (0.6 + 0.4 * near);
            if index % 3 == 0 {
                spark(window, (x, y), (3. + 6.5 * near) * place.f, rgba(c, shown));
            } else {
                disc(window, x, y, 0.8 + 1.6 * near, rgba(c, shown));
            }
        }
    }

    fn paint_glints(&self, window: &mut Painter) {
        for glint in &self.heavens.glints {
            let t = glint.age / 1.3;
            let at = (
                glint.at.0 + glint.pace.0 * t,
                glint.at.1 + glint.pace.1 * t + 14. * t * t,
            );
            spark(
                window,
                at,
                glint.size * smooth(0., 0.12, t) * (1. - 0.5 * t),
                rgba(glint.color, (1. - t).powf(0.7)),
            );
        }
    }

    /// Moves all that on.
    pub(super) fn turn_heavens(&mut self) {
        let (dt, place) = (self.dt, self.place());
        let landing = self.heavens.rise < RISING && self.heavens.rise + dt >= RISING;
        let before = self.whale_nose(&place);
        let heavens = &mut self.heavens;
        heavens.rise += dt;
        heavens.spout += dt;
        heavens.whale = if heavens.whale + dt > ROUND {
            0.
        } else {
            heavens.whale + dt
        };
        heavens.glints.iter_mut().for_each(|glint| glint.age += dt);
        heavens.glints.retain(|glint| glint.age < 1.3);
        heavens.meteors.iter_mut().for_each(|meteor| meteor.age += dt);
        heavens.meteors.retain(|meteor| meteor.age < 1.3);
        if landing {
            let (figure, _, lit) = self.figure();
            if let Some(star) = lit.checked_sub(1).map(|index| figure.points[index]) {
                self.burst(self.star_place(&place, star), 26, 1.2);
            }
        }
        // Stardust where it breaks through the clouds.
        if let (Some((was, _)), Some((is, long))) = (before, self.whale_nose(&place)) {
            let surface = place.horizon + 34. * place.f;
            for at in [0.06, 0.94] {
                let (a, b) = (
                    self.whale_way(&place, was + long * at),
                    self.whale_way(&place, is + long * at),
                );
                if (a > surface) != (b > surface) {
                    self.burst((is + long * at, surface), 18, 1.);
                }
            }
            if was > place.right - place.stage * 0.42 && is <= place.right - place.stage * 0.42 {
                self.heavens.spout = 0.;
            }
        }
        if let Some((x, y)) = self.pointer {
            let trail = self.heavens.trail;
            let open = x > place.left && x < place.right && y > self.tab_bottom && y < place.foot;
            if open && (x - trail.0).hypot(y - trail.1) > 24. {
                self.heavens.trail = (x, y);
                if self.heavens.glints.len() < 90 {
                    let size = 3. + 3. * self.rng.next();
                    let pace = (self.rng.spread(14.), 8. + 10. * self.rng.next());
                    self.heavens.glints.push(Glint {
                        at: (x, y),
                        pace,
                        age: 0.,
                        size,
                        color: GOLD,
                    });
                }
            }
        }
    }

    fn burst(&mut self, at: Point, count: usize, wide: f32) {
        for index in 0..count {
            let (sin, cos) = (index as f32 / count as f32 * TAU + self.rng.spread(0.2)).sin_cos();
            let far = (22. + 46. * self.rng.next()) * wide;
            let color = [GOLD, [1.; 3], hex(0xbfe2ff), hex(0xffc4ea)][index % 4];
            self.heavens.glints.push(Glint {
                at,
                pace: (cos * far, sin * far),
                age: -0.1 * self.rng.next(),
                size: 3. + 5. * self.rng.next(),
                color,
            });
        }
    }

    /// A shower of meteors and a rising star mark the next station.
    pub(super) fn rejoice(&mut self) {
        self.heavens.rise = 0.;
        if self.heavens.whale > ON_SHOW {
            self.heavens.whale = ON_SHOW * 0.08;
        }
        let place = self.place();
        for index in 0..5 {
            let from = (
                place.right + 40. - self.rng.next() * place.stage * 1.1,
                self.tab_bottom + self.rng.next() * 90.,
            );
            let long = 220. + 140. * self.rng.next();
            self.heavens.meteors.push(Meteor {
                from,
                to: (from.0 - long, from.1 + long * 0.5),
                age: index as f32 * -0.35,
            });
        }
    }

    /// A pointer sweep over open sky or clouds.
    pub(super) fn touch_heavens(&mut self, x: f32, y: f32) {
        let place = self.place();
        let whale = self.whale_nose(&place).is_some_and(|(nose, long)| {
            x > nose && x < nose + long && (y - self.whale_way(&place, x)).abs() < 44. * place.f
        });
        if whale && y < place.horizon + 50. * place.f {
            self.heavens.spout = 0.;
        } else if y > place.horizon + 20. {
            for _ in 0..5 {
                self.fluffs.push(Fluff::cloud((x, y), &mut self.rng));
            }
            self.burst((x, y), 9, 0.6);
        } else {
            // It falls right there, and somebody may wish for something.
            let long = 190. + 60. * self.rng.next();
            self.heavens.meteors.push(Meteor {
                from: (x + long, y - long * 0.5),
                to: (x, y),
                age: 0.,
            });
            self.burst((x, y), 14, 0.9);
        }
    }

    /// Those who sit in the air at a station are joined by a thread of light.
    pub(super) fn paint_thread(&self, place: &Place, (from, to): (f32, f32), window: &mut Painter) {
        let gap = 8. * place.f;
        for step in 0..=((to - from) / gap) as usize {
            let x = from + step as f32 * gap;
            let y = self.wire(place, x).0 + 1. * place.f;
            let beat = 0.5 + 0.5 * (self.t * 2.2 - step as f32 * 0.55).sin();
            if step % 5 == 0 {
                spark(
                    window,
                    (x, y),
                    (2.6 + 1.6 * beat) * place.f,
                    rgba(GOLD, 0.6 + 0.4 * beat),
                );
            } else {
                disc(window, x, y, 0.95 * place.f, rgba(GOLD, 0.35 + 0.5 * beat));
            }
        }
    }

    /// Stardust running off the rock under a station.
    pub(super) fn paint_trickle(&self, (x, y): Point, f: f32, window: &mut Painter) {
        for index in 0..26 {
            let u = (self.t * (0.16 + 0.14 * salt(index, 321)) + salt(index, 322)).fract();
            // Wide where the rock is, and drifting apart below its tip.
            let side =
                (salt(index, 323) - 0.5) * (150. - 120. * smooth(0., 0.5, u) + 40. * smooth(0.5, 1., u)) * f;
            let sway = (self.t * 1.1 + index as f32).sin() * 4. * f;
            let c = [GOLD, hex(0xbfe2ff), hex(0xffc9ec)][index % 3];
            spark(
                window,
                (x + side + sway, y + u * 150. * f),
                (1.6 + 3. * salt(index, 324)) * f,
                rgba(c, smooth(0., 0.12, u) * (1. - u)),
            );
        }
    }
}
