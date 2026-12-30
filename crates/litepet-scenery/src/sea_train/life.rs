//! What moves in the scene besides the tram: cloud puffs, gulls, fireworks,
//! paper planes, rings on the water and cloud wisps.

use std::f32::consts::{PI, TAU};

use crate::paint::Painter;

use super::{
    Point, Sim, rgba,
    sky::{Color, hex, mix, smooth},
    story::Thing,
    studio::Set,
};
use crate::ambience::{
    Rng,
    brush::{disc, glow, rect, shape, strokes},
};

/// A puff riding on the roof, with what it brought.
pub(super) struct Rider {
    pub thing: Thing,
    pub born: f32,
}

pub(super) struct Islet {
    pub which: usize,
    pub x: f32,
    /// 0 at the horizon, 1 by the rails: its pace and its size.
    pub near: f32,
}

pub(super) struct Gull {
    x: f32,
    y: f32,
    size: f32,
    pace: f32,
    phase: f32,
}

impl Gull {
    pub fn new(index: usize, width: f32, top: f32, rng: &mut Rng) -> Self {
        Self {
            x: width + 30. + index as f32 * 34. + rng.next() * 26.,
            y: top + 120. + rng.next() * 150.,
            size: 9. + rng.next() * 7.,
            pace: 46. + rng.next() * 26.,
            phase: rng.next() * 6.,
        }
    }
}

pub(super) struct Firework {
    at: Point,
    /// Negative while the shell is still on its way up.
    age: f32,
    hue: f32,
}

impl Firework {
    pub fn new(at: Point, age: f32, hue: f32) -> Self {
        Self {
            at,
            age: age - 0.7,
            hue,
        }
    }
}

pub(super) struct Plane {
    pub from: Point,
    pub age: f32,
    pub lift: f32,
}

pub(super) struct Ripple {
    pub at: Point,
    pub age: f32,
    pub big: bool,
}

/// A bit of cloud off the keys, or a heart.
pub(super) struct Fluff {
    at: Point,
    age: f32,
    drift: f32,
    size: f32,
    heart: bool,
}

impl Fluff {
    pub fn cloud(at: Point, rng: &mut Rng) -> Self {
        Self {
            at: (at.0 + rng.spread(10.), at.1),
            age: 0.,
            drift: rng.spread(26.),
            size: 3. + rng.next() * 3.5,
            heart: false,
        }
    }

    pub fn heart(at: Point, index: usize) -> Self {
        Self {
            at,
            age: index as f32 * -0.09,
            drift: (index as f32 - 2.) * 7.,
            size: 5.5,
            heart: true,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Face {
    Smile,
    Glad,
    Asleep,
}

/// Where a puff's eyes go, each way from -1 to 1.
#[derive(Clone, Copy, Default)]
pub(super) struct Look(f32, f32);

impl Look {
    pub fn towards(from: Point, to: Point) -> Self {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let far = dx.hypot(dy).max(1.);
        let much = (far / 90.).min(1.);
        Self(dx / far * much, dy / far * much)
    }
}

const INKY: Color = hex(0x3a3454);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Wear {
    Santa,
    Knit,
    Straw,
    Leaf,
    Flower,
}

/// How a puff looks at the moment.
#[derive(Clone, Copy)]
pub(super) struct Guise {
    pub thing: Option<Thing>,
    pub face: Face,
    pub look: Look,
    pub wear: Option<Wear>,
}

/// One cloud puff, or star child, standing at `at`, `s` pixels to its metre.
pub(super) fn puff(window: &mut Painter, set: &Set, at: Point, s: f32, guise: Guise, t: f32) {
    let Guise {
        thing,
        face,
        look,
        wear,
    } = guise;
    let (x, y) = at;
    let breath = 1. + (t * 2.1).sin() * 0.025;
    let body = set.puff();
    let (w, h) = (body.size.0 * s, body.size.1 * s * breath);
    // The star's face is higher up, and so is its top.
    let starry = set.starry();
    let (left, face_up, crown) = if starry {
        (w / 2., 0.8, 1.5)
    } else {
        (1.0 * s, 0.66, 1.24)
    };
    if starry {
        glow(
            window,
            x,
            y - h * 0.5,
            0.5 * s,
            0.7 * s,
            rgba(hex(0xffd98a), 0.55),
        );
    }
    super::scene::show(window, body, rect(x - left, y - h + 0.05 * s, w, h));
    let (cx, cy) = (x + look.0 * 0.09 * s, y - (face_up - look.1 * 0.06) * s * breath);
    let ink = rgba(INKY, 0.92);
    let blink = (t * 0.31).fract() < 0.035;
    for side in [-0.2, 0.2] {
        let ex = cx + side * s;
        match face {
            Face::Smile if !blink => {
                window.paint_quad(
                    crate::canvas::fill(rect(ex - 0.05 * s, cy - 0.09 * s, 0.1 * s, 0.15 * s), ink)
                        .corner_radii(gpui::px(0.05 * s)),
                );
                disc(window, ex + 0.015 * s, cy - 0.05 * s, 0.018 * s, gpui::white());
            }
            _ => {
                let up = if face == Face::Glad { -0.06 } else { 0.03 };
                let line = [
                    (ex - 0.07 * s, cy),
                    (ex - 0.03 * s, cy + up * s),
                    (ex + 0.03 * s, cy + up * s),
                    (ex + 0.07 * s, cy),
                ];
                strokes(window, [&line[..]], (0.035 * s).max(1.), ink);
            }
        }
        disc(
            window,
            cx + side * 1.75 * s,
            cy + 0.11 * s,
            0.07 * s,
            rgba(hex(0xff8fae), 0.62),
        );
    }
    let mouth = if face == Face::Asleep {
        vec![(cx - 0.02 * s, cy + 0.08 * s), (cx + 0.02 * s, cy + 0.08 * s)]
    } else {
        vec![
            (cx - 0.065 * s, cy + 0.045 * s),
            (cx - 0.02 * s, cy + 0.09 * s),
            (cx + 0.02 * s, cy + 0.09 * s),
            (cx + 0.065 * s, cy + 0.045 * s),
        ]
    };
    strokes(window, [&mouth[..]], (0.032 * s).max(1.), ink);
    if let Some(wear) = wear {
        dress(
            window,
            wear,
            (x, y - crown * s * breath),
            s * if starry { 0.8 } else { 1. },
        );
    }
    if let Some(thing) = thing {
        let piece = set.thing(thing as usize);
        let k = s * 0.8;
        let (w, h) = (piece.size.0 * k, piece.size.1 * k);
        let bob = (t * 2.6).sin() * 0.03 * s;
        super::scene::show(window, piece, rect(x + 0.42 * s, y - 1.02 * s + bob, w, h));
    }
}

/// Something for a puff's head; `(x, y)` is its crown.
fn dress(window: &mut Painter, wear: Wear, (x, y): Point, s: f32) {
    let p = |a: f32, b: f32| (x + a * s, y + b * s);
    let bar = |window: &mut Painter, a: f32, b: f32, w: f32, h: f32, c: u32| {
        window.paint_quad(
            crate::canvas::fill(rect(x + a * s, y + b * s, w * s, h * s), rgba(hex(c), 1.))
                .corner_radii(gpui::px(h.min(w) * s / 2.)),
        );
    };
    match wear {
        Wear::Santa => {
            shape(
                window,
                &[
                    p(-0.36, 0.12),
                    p(-0.22, -0.28),
                    p(0.06, -0.5),
                    p(0.42, -0.42),
                    p(0.5, -0.2),
                    p(0.3, -0.26),
                    p(0.34, 0.12),
                ],
                rgba(hex(0xe8504a), 1.),
            );
            bar(window, -0.42, 0.02, 0.84, 0.2, 0xffffff);
            disc(window, x + 0.5 * s, y - 0.14 * s, 0.1 * s, gpui::white());
        }
        Wear::Knit => {
            shape(
                window,
                &[
                    p(-0.38, 0.14),
                    p(-0.34, -0.14),
                    p(-0.16, -0.32),
                    p(0.14, -0.32),
                    p(0.32, -0.14),
                    p(0.36, 0.14),
                ],
                rgba(hex(0x6fa8e6), 1.),
            );
            bar(window, -0.44, 0.02, 0.86, 0.2, 0x4f86cc);
            disc(window, x - 0.01 * s, y - 0.38 * s, 0.13 * s, gpui::white());
        }
        Wear::Straw => {
            bar(window, -0.62, 0.02, 1.22, 0.17, 0xf0cf83);
            shape(
                window,
                &[
                    p(-0.32, 0.08),
                    p(-0.27, -0.22),
                    p(-0.12, -0.31),
                    p(0.12, -0.31),
                    p(0.26, -0.22),
                    p(0.31, 0.08),
                ],
                rgba(hex(0xf7dc98), 1.),
            );
            bar(window, -0.32, -0.05, 0.63, 0.11, 0x5cb0d6);
        }
        Wear::Leaf => {
            shape(
                window,
                &[
                    p(-0.3, 0.02),
                    p(-0.12, -0.2),
                    p(-0.08, -0.4),
                    p(0.06, -0.24),
                    p(0.32, -0.26),
                    p(0.2, -0.06),
                    p(0.3, 0.1),
                    p(0.02, 0.1),
                ],
                rgba(hex(0xe5672f), 1.),
            );
            strokes(
                window,
                [&[p(-0.2, 0.06), p(0.16, -0.18)][..]],
                (0.035 * s).max(0.8),
                rgba(hex(0xffc07a), 1.),
            );
        }
        Wear::Flower => {
            for petal in 0..5 {
                let (sin, cos) = (petal as f32 / 5. * TAU).sin_cos();
                disc(
                    window,
                    x + (0.18 + sin * 0.13) * s,
                    y + (0.02 + cos * 0.13) * s,
                    0.1 * s,
                    rgba(hex(0xffa3c4), 1.),
                );
            }
            disc(
                window,
                x + 0.18 * s,
                y + 0.02 * s,
                0.07 * s,
                rgba(hex(0xffe27a), 1.),
            );
        }
    }
}

/// A flattened ring, as one lies on the water.
pub(super) fn oval(window: &mut Painter, at: Point, r: f32, width: f32, color: gpui::Hsla) {
    if color.a <= 0.01 || r < 1. {
        return;
    }
    let points: Vec<Point> = (0..=22)
        .map(|step| {
            let (sin, cos) = (step as f32 / 22. * TAU).sin_cos();
            (at.0 + cos * r, at.1 + sin * r * 0.3)
        })
        .collect();
    strokes(window, [&points[..]], width, color);
}

fn heart(window: &mut Painter, at: Point, r: f32, color: gpui::Hsla) {
    let points: Vec<Point> = (0..20)
        .map(|step| {
            let a = step as f32 / 20. * TAU;
            let (x, y) = (
                16. * a.sin().powi(3),
                13. * a.cos() - 5. * (2. * a).cos() - 2. * (3. * a).cos() - (4. * a).cos(),
            );
            (at.0 + x / 16. * r, at.1 - y / 16. * r)
        })
        .collect();
    shape(window, &points, color);
}

impl Sim {
    /// Moves the small things on, and lets the pointer and the keys play.
    pub(super) fn live(&mut self, pointer: Option<Point>) {
        let dt = self.dt;
        let place = self.place();
        if let (Some(now), Some(before)) = (pointer, self.pointer) {
            let on_water = !self.starlit
                && now.1 > place.horizon + 12.
                && now.1 < place.foot + 14.
                && now.0 > place.right - place.stage
                && now.0 < place.right;
            let last = self.ripples.last().map_or((-99., -99.), |ripple| ripple.at);
            let moved = (now.0 - before.0).hypot(now.1 - before.1) > 0.5;
            // A first sweep after a pause can stir the sky. Nothing here
            // registers a hitbox or changes the host's mouse event routing.
            if moved && self.alone > 4. && now.0 > place.right - place.stage && now.1 < place.foot {
                if self.starlit {
                    self.touch_heavens(now.0, now.1);
                } else if now.1 < place.horizon {
                    if self.mood.stars > 0.4 {
                        self.fireworks.push(Firework::new(now, 0., self.rng.next()));
                    } else {
                        self.planes.push(Plane {
                            from: now,
                            age: 0.,
                            lift: 0.6 + self.rng.next() * 0.6,
                        });
                    }
                }
            }
            if on_water && moved && (now.0 - last.0).hypot(now.1 - last.1) > 26. {
                self.ripples.push(Ripple {
                    at: now,
                    age: 0.,
                    big: false,
                });
            }
            let (x, y) = self.girl_at(&place);
            if moved
                && self.greeted > 5.
                && (now.0 - x).abs() < 42. * place.f
                && (now.1 - y + 34. * place.f).abs() < 56. * place.f
            {
                self.greeted = 0.;
                self.fluffs
                    .extend((0..4).map(|i| Fluff::heart((x + (i as f32 - 1.5) * 8., y - 70. * place.f), i)));
            }
        }
        if pointer.is_some() && pointer != self.pointer {
            self.alone = 0.;
        }
        self.pointer = pointer;
        self.ripples.iter_mut().for_each(|ripple| ripple.age += dt);
        self.ripples.retain(|ripple| ripple.age < 2.4);
        self.fluffs.iter_mut().for_each(|fluff| fluff.age += dt);
        self.fluffs.retain(|fluff| fluff.age < 1.5);
        self.planes.iter_mut().for_each(|plane| plane.age += dt);
        self.planes.retain(|plane| plane.age < 7.);
        self.fireworks.iter_mut().for_each(|burst| burst.age += dt);
        self.fireworks.retain(|burst| burst.age < 2.6);
        self.gulls.iter_mut().for_each(|gull| gull.x -= gull.pace * dt);
        if self.starlit {
            self.turn_heavens();
        }
        let left = place.left - 40.;
        self.gulls.retain(|gull| gull.x > left);
        self.next_gull -= dt;
        if self.next_gull < 0. {
            self.next_gull = 14. + self.rng.next() * 22.;
            if (self.starlit || self.mood.stars < 0.3) && self.air.weather.gloom() < 0.5 {
                let count = 1 + (self.rng.next() * 3.) as usize;
                self.gulls.extend(
                    (0..count).map(|index| Gull::new(index, self.size.0, self.tab_bottom, &mut self.rng)),
                );
            }
        }
    }

    /// Where each of the birds is, and how large.
    pub(super) fn flock(&self) -> impl Iterator<Item = (f32, f32, f32)> + '_ {
        self.gulls
            .iter()
            .map(|gull| (gull.x, gull.y + (self.t * 0.8 + gull.phase).sin() * 7., gull.size))
    }

    pub(super) fn paint_gulls(&self, window: &mut Painter) {
        let color = rgba(
            super::sky::blend([1.; 3], self.mood.shade[0], self.mood.stars * 0.6),
            0.95,
        );
        for gull in &self.gulls {
            let beat = (self.t * 5.4 + gull.phase).sin();
            let glide = smooth(-0.4, 0.5, (self.t * 0.7 + gull.phase).sin());
            let up = mix(0.1, 0.1 + beat * 0.34, glide);
            let (x, y, s) = (gull.x, gull.y + (self.t * 0.8 + gull.phase).sin() * 7., gull.size);
            let line = [
                (x - s, y - s * up),
                (x - s * 0.45, y - s * (up * 0.9 + 0.16)),
                (x, y),
                (x + s * 0.45, y - s * (up * 0.9 + 0.16)),
                (x + s, y - s * up),
            ];
            strokes(window, [&line[..]], (s * 0.17).max(1.2), color);
        }
    }

    pub(super) fn paint_fireworks(&self, horizon: f32, window: &mut Painter) {
        const COLORS: [u32; 6] = [0xff8fb0, 0xffd46b, 0x8fe0ff, 0xb79bff, 0x9ff0b8, 0xffa56b];
        for burst in &self.fireworks {
            let (x, y) = burst.at;
            if burst.age < 0. {
                let rise = 1. + burst.age / 0.7;
                if rise > 0. {
                    let at = mix(horizon, y, 1. - (1. - rise).powi(2));
                    strokes(
                        window,
                        [&[(x, at), (x, at + 16.)][..]],
                        1.6,
                        rgba(hex(0xffe9b8), 0.8),
                    );
                }
                continue;
            }
            let spread = 1. - (-burst.age * 2.6).exp();
            let fade = (1. - burst.age / 2.4).max(0.).powf(0.8);
            let first = (burst.hue * 5.99) as usize;
            glow(
                window,
                x,
                y,
                26.,
                60.,
                rgba(hex(COLORS[first]), 0.3 * (1. - burst.age * 2.).max(0.)),
            );
            for ring in 0..3 {
                let color = hex(COLORS[(first + ring) % 6]);
                let (count, reach) = ([26, 18, 11][ring], [92., 62., 34.][ring]);
                for index in 0..count {
                    let a = index as f32 / count as f32 * TAU + ring as f32 * 0.3 + burst.hue * 5.;
                    let twinkle = if (index + ring) % 3 == 0 {
                        0.6 + 0.4 * (self.t * 22. + index as f32).sin()
                    } else {
                        1.
                    };
                    let (px, py) = (
                        x + a.cos() * reach * spread,
                        y + a.sin() * reach * spread + burst.age * burst.age * 13.,
                    );
                    disc(
                        window,
                        px,
                        py,
                        1.9 * (0.5 + 0.5 * fade),
                        rgba(color, fade * twinkle),
                    );
                    if index % 2 == 0 {
                        let below = horizon + (horizon - py) * 0.42;
                        disc(
                            window,
                            px + (self.t * 5. + py).sin() * 2.5,
                            below,
                            1.5,
                            rgba(color, fade * 0.34),
                        );
                    }
                }
            }
        }
    }

    pub(super) fn paint_planes(&self, window: &mut Painter) {
        for plane in &self.planes {
            let at = |age: f32| {
                let x = plane.from.0 + age * 105. + (age * 1.2).sin() * 12.;
                (
                    x,
                    plane.from.1 - plane.lift * 58. * (age * 0.85).sin() * age.min(2.2) - age * 5.,
                )
            };
            let fade = (1. - (plane.age - 5.5).max(0.) / 1.5) * smooth(0., 0.2, plane.age);
            let trail: Vec<Vec<Point>> = (0..9)
                .filter(|index| plane.age > *index as f32 * 0.13 + 0.15)
                .map(|index| {
                    let age = plane.age - 0.15 - index as f32 * 0.13;
                    vec![at(age), at((age - 0.06).max(0.))]
                })
                .collect();
            strokes(
                window,
                trail.iter().map(|line| &line[..]),
                1.2,
                rgba([1.; 3], 0.5 * fade),
            );
            let ((x, y), ahead) = (at(plane.age), at(plane.age + 0.05));
            let (sin, cos) = (ahead.1 - y).atan2(ahead.0 - x).sin_cos();
            let p = |a: f32, b: f32| (x + a * cos - b * sin, y + a * sin + b * cos);
            shape(
                window,
                &[p(15., 0.), p(-9., -8.), p(-5., 0.)],
                rgba([1.; 3], fade),
            );
            shape(
                window,
                &[p(15., 0.), p(-5., 0.), p(-8., 6.)],
                rgba(hex(0xcfe0f2), fade),
            );
        }
    }

    pub(super) fn paint_ripples(&self, window: &mut Painter) {
        for ripple in &self.ripples {
            let (rings, reach) = if ripple.big { (3, 46.) } else { (1, 24.) };
            for index in 0..rings {
                let age = ripple.age - index as f32 * 0.22;
                if age > 0. {
                    let fade = (1. - age / 1.8).max(0.);
                    oval(
                        window,
                        ripple.at,
                        4. + age * reach,
                        1.4,
                        rgba([1.; 3], 0.75 * fade * fade),
                    );
                }
            }
            if ripple.big && ripple.age < 0.6 {
                for index in 0..6 {
                    let a = (index as f32 / 5. - 0.5) * 1.8;
                    let t = ripple.age / 0.6;
                    let at = (
                        ripple.at.0 + a * 26. * t,
                        ripple.at.1 - (t * PI).sin() * (24. - a.abs() * 9.),
                    );
                    disc(
                        window,
                        at.0,
                        at.1,
                        1.9 * (1. - t * 0.5),
                        rgba([1.; 3], 0.9 * (1. - t)),
                    );
                }
            }
        }
    }

    pub(super) fn paint_fluffs(&self, window: &mut Painter) {
        for fluff in self.fluffs.iter().filter(|fluff| fluff.age > 0.) {
            let t = fluff.age / 1.5;
            let at = (
                fluff.at.0 + fluff.drift * t,
                fluff.at.1 - 40. * (1. - (1. - t).powi(2)),
            );
            let fade = (1. - t).powf(0.8);
            if fluff.heart {
                heart(
                    window,
                    at,
                    fluff.size * smooth(0., 0.15, t),
                    rgba(hex(0xff7d9f), fade),
                );
                continue;
            }
            if self.starlit {
                super::galaxy::spark(
                    window,
                    at,
                    fluff.size * (1.9 - 0.7 * t) * smooth(0., 0.15, t),
                    rgba(hex(0xffe8b4), fade),
                );
                continue;
            }
            let (r, white) = (fluff.size * (0.7 + 0.6 * t), rgba([1.; 3], 0.85 * fade));
            for (dx, dy, k) in [
                (0., 0., 1.),
                (-0.9, 0.3, 0.66),
                (0.95, 0.25, 0.7),
                (0.2, -0.6, 0.66),
            ] {
                disc(window, at.0 + dx * r, at.1 + dy * r, r * k, white);
            }
        }
    }
}
