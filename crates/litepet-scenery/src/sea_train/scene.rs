//! The painting, far to near: sky, clouds, sea, islets, wires and rails, the
//! tram, the platform.

use std::{
    f32::consts::{PI, TAU},
    sync::Arc,
};

use crate::canvas::{fill, linear_gradient};
use gpui::{FontWeight, RenderImage, SharedString, TextAlign, TextRun, font, linear_color_stop, point, px};

use super::{
    METRE, Place, Point, RAINBOW, Sim,
    journey::{ALIGHTING, BOARDING, COMING, LEAVING, Stage},
    life::{Face, Guise, Look, puff},
    rgba,
    sky::{Color, blend, hex, mix, smooth},
    story::{Thing, hash},
    studio::{Piece, Set},
};
use crate::ambience::brush::{Bounds, disc, glow, rect, shape, strokes};
use crate::paint::Painter;

/// Where things are on a platform, in metres from its left end and above the
/// water, or what would be the water.
pub(super) struct Yard {
    /// The middle of it, which is what stands in the middle of the view.
    pub middle: f32,
    pub seat: f32,
    lamp: (f32, f32),
    sign: (f32, f32),
    /// How far its picture reaches in front of that end, and down below.
    pub(super) margin: f32,
    low: f32,
}

const YARDS: [Yard; 3] = [
    Yard {
        middle: 6.9,
        seat: 10.9,
        lamp: (12.93, 5.56),
        sign: (2.76, 3.62),
        margin: 0.5,
        low: 0.3,
    },
    Yard {
        middle: 6.9,
        seat: 7.3,
        lamp: (9.83, 5.56),
        sign: (11.46, 3.62),
        margin: 0.5,
        low: 0.3,
    },
    Yard {
        middle: 6.9,
        seat: 8.6,
        lamp: (5.23, 5.56),
        sign: (2.76, 3.62),
        margin: 0.5,
        low: 0.3,
    },
];
/// Those that float.
const AFLOAT: [Yard; 3] = [
    Yard {
        middle: 7.1,
        seat: 6.55,
        lamp: (7.1, 5.6),
        sign: (3.74, 3.6),
        margin: 0.,
        low: 3.16,
    },
    Yard {
        middle: 7.3,
        seat: 7.02,
        lamp: (8., 4.8),
        sign: (10.8, 3.76),
        margin: 0.,
        low: 3.6,
    },
    Yard {
        middle: 6.6,
        seat: 4.92,
        lamp: (4.34, 5.2),
        sign: (1.68, 3.5),
        margin: 0.,
        low: 3.33,
    },
];
/// Places on the roof, and how high it is there.
const ROOF: [(f32, f32); 7] = [
    (3.2, 4.92),
    (8.3, 4.55),
    (1.5, 4.55),
    (4.75, 4.55),
    (2.45, 4.92),
    (7.35, 4.55),
    (3.95, 4.92),
];
/// Between and beside the tram's ears.
const EARED: [(f32, f32); 7] = [
    (4.9, 5.84),
    (3.75, 5.84),
    (6.05, 5.84),
    (7.05, 5.5),
    (2.85, 5.5),
    (9.35, 5.1),
    (0.62, 5.1),
];
/// Places on the wire, beside the middle of the platform.
const WIRE: [f32; 7] = [-150., -104., 128., -196., 174., -58., 220.];

pub(super) fn show(window: &mut Painter, piece: &Piece, at: Bounds) {
    // Its very edge would let through a little of what lies next to it in the
    // atlas.
    let clip = rect(
        f32::from(at.left()) + 0.8,
        f32::from(at.top()) + 0.8,
        f32::from(at.size.width) - 1.6,
        f32::from(at.size.height) - 1.6,
    );
    let image = piece
        .image(f32::from(at.size.width) * window.scale_factor())
        .clone();
    window.draw_image(clip, at, image);
}

pub(super) fn down(window: &mut Painter, at: Bounds, from: gpui::Hsla, to: gpui::Hsla) {
    window.paint_quad(fill(
        at,
        linear_gradient(180., linear_color_stop(from, 0.), linear_color_stop(to, 1.)),
    ));
}

/// Scattered but steady numbers for the many small things.
pub(super) fn salt(index: usize, which: u64) -> f32 {
    (hash(index as u64 * 7 + which * 1031 + 17) >> 40) as f32 / (1u64 << 24) as f32
}

impl Sim {
    pub(crate) fn paint_back(&self, window: &mut Painter) {
        let place = self.place();
        if self.starlit {
            self.paint_galaxy(&place, window);
        } else {
            self.paint_seaside(&place, window);
        }
    }

    fn paint_seaside(&self, place: &Place, window: &mut Painter) {
        let place = *place;
        self.paint_sky(&place, window);
        self.paint_milky_way(&place, window);
        self.paint_lights(&place, window);
        if let Some(set) = &self.set {
            self.paint_clouds(&place, set, window);
        }
        self.paint_rainbow(&place, window);
        self.paint_gulls(window);
        self.paint_fireworks(place.horizon, window);
        self.paint_sea(&place, window);
        self.paint_lightning(&place, window);
        self.paint_rings(&place, window);
        if let Some(set) = &self.set {
            self.paint_islets(&place, set, window);
            self.paint_fog(&place, window);
            self.paint_line(&place, set, window);
            self.paint_feast(&place, window);
            self.paint_tram(&place, set, window);
            self.paint_stations(&place, set, window);
            self.paint_girl(&place, set, window);
        }
        self.paint_planes(window);
        self.paint_ripples(window);
        self.paint_drift(&place, window);
        self.paint_fall(&place, window);
        self.paint_flare(&place, window);
        self.paint_haze(&place, window);
    }

    /// The platform a station has.
    pub(super) fn yard(&self, station: usize) -> &'static Yard {
        let yards: &[Yard; 3] = if self.starlit { &AFLOAT } else { &YARDS };
        &yards[self.kind(station)]
    }

    // The sidebar and the card leave a moving strip of scenery at the right.
    // Each platform puts its seat at a different point and has a different
    // overhang. Interpolate between stops while the passenger is aboard.
    pub(super) fn home_station(&self, gap: f32, scale: f32) -> (f32, f32) {
        let geometry = |station| {
            let yard = self.yard(station);
            let width = self
                .set
                .as_ref()
                .map_or(15.2, |set| set.station(self.kind(station)).size.0);
            let seat = (yard.seat - yard.middle) * METRE;
            let end = (width - yard.middle - yard.margin) * METRE;
            (seat, end)
        };
        let (seat, end) = if let Some(train) = &self.journey {
            let progress = match train.stage {
                Stage::Coming | Stage::Boarding => 0.,
                Stage::Riding => smooth(0.1, 0.9, train.gone / train.gap.max(1.)),
                _ => 1.,
            };
            let from = geometry(train.from);
            let to = geometry(train.from + 1);
            (mix(from.0, to.0, progress), mix(from.1, to.1, progress))
        } else {
            geometry(self.reached)
        };
        let pad = (8. * scale).min(0.05 * gap);
        // Aim one third of the way into the strip. Let the seat move a little
        // towards the card before scaling down, keeping the full pier on screen.
        let room = end - seat;
        let f = scale
            .min((gap * 0.74 - pad) / room)
            .min((gap - 2. * pad) / (room + super::koko::HALF_WIDTH));
        let inset = (gap * 0.32).max(super::koko::HALF_WIDTH * f + pad);
        let target = self.size.0 - gap + inset - seat * f;
        let edge = self.size.0 - end * f - pad;
        (target.max(self.size.0 - 235. * f).min(edge), f)
    }

    /// The sky's colours over an area, from `top` to its horizon.
    fn wash(&self, top: f32, horizon: f32, alpha: f32, window: &mut Painter) {
        for pair in self.mood.sky.windows(2) {
            let (from, to) = (mix(top, horizon, pair[0].0), mix(top, horizon, pair[1].0));
            down(
                window,
                rect(0., from, self.size.0, to - from + 0.6),
                rgba(pair[0].1, alpha),
                rgba(pair[1].1, alpha),
            );
        }
    }

    fn paint_sky(&self, place: &Place, window: &mut Painter) {
        self.wash(0., place.horizon, 1., window);
        let stars = self.mood.stars;
        if stars < 0.02 {
            return;
        }
        for index in 0..230 {
            let (x, u) = (salt(index, 1) * self.size.0, salt(index, 2).powf(1.4));
            let y = u * place.horizon * 0.86;
            let bright = salt(index, 3).powi(3);
            let twinkle = 0.7 + 0.3 * (self.t * (0.6 + salt(index, 4) * 1.6) + index as f32).sin();
            let alpha = stars * (0.28 + 0.72 * bright) * (1. - u * 0.7) * twinkle;
            let r = 0.55 + bright * 1.15;
            let color = rgba(blend([1.; 3], hex([0xbcd4ff, 0xffe6c4][index % 2]), 0.6), alpha);
            window.paint_quad(fill(rect(x - r, y - r, r * 2., r * 2.), color).corner_radii(px(r)));
            if bright > 0.72 {
                let long = r * 4.2;
                window.paint_quad(fill(rect(x - long, y - 0.35, long * 2., 0.7), color.opacity(0.4)));
                window.paint_quad(fill(rect(x - 0.35, y - long, 0.7, long * 2.), color.opacity(0.4)));
            }
        }
        // One falls every so often.
        let (round, fall) = ((self.t / 11.) as usize, (self.t % 11.) / 0.9);
        if fall < 1. && self.t > 5. {
            let from = (
                place.right - place.stage * salt(round, 5),
                self.tab_bottom + 40. + 130. * salt(round, 6),
            );
            let long = 190. + 120. * salt(round, 7);
            let point = |t: f32| (from.0 - long * t, from.1 + long * 0.46 * t);
            let tail = (fall - 0.4).max(0.);
            for (share, width) in [(1., 0.8), (0.5, 1.5), (0.2, 2.2)] {
                let line = [point(fall), point(mix(fall, tail, share))];
                strokes(
                    window,
                    [&line[..]],
                    width,
                    rgba([1.; 3], 0.5 * stars * (1. - fall)),
                );
            }
        }
    }

    /// Where the sun or the moon is, and how much of it shows.
    fn sun(&self, place: &Place) -> (Point, bool, f32) {
        let room = place.stage;
        if self.air.hour < 18.6 {
            let high = ((self.air.hour - 5.3) / 2.2).min((18.75 - self.air.hour) / 2.3);
            let y = place.horizon - (high * mix(235., 150., self.air.season.winter) - 6.) * place.f;
            return ((place.right - room * 0.82, y), false, smooth(1.7, 1.2, high));
        }
        let along = ((self.air.hour - 19.6) / 9.4).clamp(0., 1.);
        let y = place.horizon - (0.62 + 0.24 * (along * PI).sin()) * (place.horizon - self.tab_bottom);
        (
            (place.right - room * mix(0.68, 0.42, along), y),
            true,
            smooth(19.4, 20.6, self.air.hour) * smooth(29.4, 28.4, self.air.hour),
        )
    }

    fn paint_lights(&self, place: &Place, window: &mut Painter) {
        let ((x, y), moon, shown) = self.sun(place);
        let shown = shown * (1. - smooth(0.3, 0.85, self.air.weather.gloom()));

        if shown > 0.01 && moon {
            self.paint_moon((x, y), 22. * place.f, shown, window);
        } else if shown > 0.01 {
            let (r, warm) = (25. * place.f, self.mood.low);
            glow(window, x, y, r * 2.2, r * 4.5, rgba(warm, 0.42 * shown));
            glow(window, x, y, r * 1.1, r * 1.5, rgba(warm, 0.6 * shown));
            disc(window, x, y, r, rgba(hex(0xfffbe4), shown));
        }
        // The last of the sun, below the horizon.
        let ember = smooth(18.55, 18.7, self.air.hour) * smooth(20.6, 19.2, self.air.hour)
            + smooth(28.4, 29.4, self.air.hour);
        if ember > 0.01 {
            let at = place.right - place.stage * 0.8;
            glow(
                window,
                at,
                place.horizon,
                90. * place.f,
                150. * place.f,
                rgba(self.mood.low, 0.4 * ember * (1. - self.air.weather.gloom())),
            );
        }
    }

    fn paint_clouds(&self, place: &Place, set: &Set, window: &mut Painter) {
        let tall = place.horizon - self.tab_bottom;
        let (odo, width) = (self.odo, self.size.0);
        let mut shapes: Vec<(&Piece, f32, f32, f32)> = Vec::new();
        for (index, (at, up, k)) in [
            (0.08, 0.50, 0.36),
            (0.46, 0.80, 0.27),
            (0.80, 0.62, 0.31),
            (0.30, 0.90, 0.2),
        ]
        .into_iter()
        .enumerate()
        {
            let piece = set.puffy(index);
            let (w, h) = (piece.size.0 * k * place.f, piece.size.1 * k * place.f);
            let span = width + w + 200.;
            let x = (at * span - self.t * (1.1 + index as f32 * 0.5) - odo * 0.015).rem_euclid(span) - w;
            shapes.push((piece, x, place.horizon - up * tall - h * 0.5, k * place.f));
        }
        let bank = tall * 0.31 / 400.;
        let step = 2000. * bank * 0.84;
        let slide = (odo * 0.035 + self.t * 0.35).rem_euclid(step * 2.);
        for index in 0..(width / step) as usize + 4 {
            let piece = set.bank(index);
            let k = bank * [1., 0.74][index % 2];
            shapes.push((
                piece,
                index as f32 * step - slide - step * 0.4,
                place.horizon - 400. * k + 4.,
                k,
            ));
        }
        // The great cloud, off one shoulder of the platform: a summer thing.
        let k = tall * self.tower_height() / 1000.;
        let sway = 110. * (odo * 0.00013).sin();
        let peak = place.right - place.stage * 0.3 - sway;
        let tower = set.tower((self.story.key % 2) as usize);
        shapes.insert(
            4,
            (
                tower,
                peak - 0.6 * tower.size.0 * k,
                place.horizon - 1000. * k + 6.,
                k,
            ),
        );
        self.add_high_cloud(place, set, &mut shapes);
        for (piece, x, y, k) in shapes {
            if x < width && x + piece.size.0 * k > 0. {
                show(window, piece, rect(x, y, piece.size.0 * k, piece.size.1 * k));
            }
        }
    }

    fn tower_height(&self) -> f32 {
        let season = self.air.season;
        let usual = season.summer + 0.7 * season.spring + 0.5 * season.autumn + 0.46 * season.winter;
        mix(usual.min(1.), 1.04, self.air.weather.storm)
    }

    /// Autumn's small flecks, high up in rows, and the lid that rain and snow
    /// come from.
    fn add_high_cloud<'a>(&self, place: &Place, set: &'a Set, shapes: &mut Vec<(&'a Piece, f32, f32, f32)>) {
        let (tall, width) = (place.horizon - self.tab_bottom, self.size.0);
        let flecks = 150. * self.air.season.autumn * (1. - self.air.weather.cloud);
        let mut high = Vec::with_capacity(flecks as usize);
        let span = width.max(900. * place.f) + 220.;
        for index in 0..flecks as usize {
            // Spread evenly, then thinned out into shoals that lie aslant;
            // smaller and closer together the further off they are.
            let (u, far) = (
                (index as f32 * 0.618_034).fract(),
                (index as f32 * 0.754_877_7 + 0.1 * salt(index, 121)).fract(),
            );
            let shoal = 0.5 + 0.5 * (TAU * (u * 2. + far * 0.7 + 0.12)).sin();
            if salt(index, 123) > smooth(0.3, 0.8, shoal) {
                continue;
            }
            let near = 1. - far;
            let k = (0.035 + 0.12 * near * near)
                * (0.45 + 0.75 * salt(index, 122))
                * (0.55 + 0.5 * shoal)
                * place.f;
            let x = (u * span - self.t * (0.4 + 0.5 * near) - self.odo * 0.01).rem_euclid(span) - 150.;
            let y = self.tab_bottom + (0.03 + 0.5 * far.powf(0.75)) * tall;
            let piece = set.puffy(index);
            high.push((piece, x, y - piece.size.1 * k * 0.4, k));
        }
        high.sort_by(|a, b| a.3.total_cmp(&b.3));
        shapes.splice(0..0, high);
        let lid = smooth(0.15, 0.95, self.air.weather.cloud);
        if lid <= 0. {
            return;
        }
        for (row, (level, k, pace)) in [(0.34, 0.92, 5.), (0.2, 1.15, 7.), (0.03, 1.4, 9.)]
            .into_iter()
            .enumerate()
        {
            let k = k * place.f;
            let step = 470. * k;
            let count = (width / step) as usize + 3;
            let span = count as f32 * step;
            for index in 0..count {
                let piece = set.puffy(index * 2 + row);
                let h = piece.size.1 * k;
                let x = (index as f32 * step + salt(index + row * 40, 124) * 130.
                    - self.t * pace
                    - self.odo * 0.02)
                    .rem_euclid(span)
                    - step;
                let settled =
                    self.tab_bottom + (level + 0.07 * salt(index + row * 40, 125)) * tall - h * 0.62;
                shapes.push((piece, x, mix(-h - 20., settled, lid), k));
            }
        }
    }

    fn paint_rainbow(&self, place: &Place, window: &mut Painter) {
        let shown = smooth(0., 2.5, self.cleared)
            * smooth(RAINBOW, RAINBOW - 6., self.cleared)
            * (1. - self.air.weather.gloom());
        if shown < 0.01 || self.cleared >= RAINBOW {
            return;
        }
        let (x, r) = (place.right - place.stage * 0.72, 330. * place.f);
        for (index, color) in [0xff6f7d, 0xffa95c, 0xffe36b, 0x86e08d, 0x72c4ff, 0xa78bff]
            .into_iter()
            .enumerate()
        {
            let r = r - index as f32 * 7.5 * place.f;
            let arc: Vec<Point> = (0..=44)
                .map(|step| {
                    let (sin, cos) = (step as f32 / 44. * PI).sin_cos();
                    (x + cos * r, place.horizon - sin * r)
                })
                .collect();
            strokes(window, [&arc[..]], 7.8 * place.f, rgba(hex(color), 0.3 * shown));
        }
    }

    /// The sea: the sky upside down and broken up, more its own colour the
    /// closer it gets.
    fn paint_sea(&self, place: &Place, window: &mut Painter) {
        let (top, bottom, width) = (place.horizon, self.size.1, self.size.0);
        let tint = |u: f32| {
            blend(
                self.mood.sky_at(1. - u * 0.9),
                blend(self.mood.deep, self.mood.near, u),
                0.34 + 0.4 * u,
            )
        };
        for slice in 0..10 {
            let (a, b) = (slice as f32 / 10., (slice + 1) as f32 / 10.);
            let (from, to) = (mix(top, bottom, a), mix(top, bottom, b));
            down(
                window,
                rect(0., from, width, to - from + 0.6),
                rgba(tint(a), 1.),
                rgba(tint(b), 1.),
            );
        }
        if let Some(set) = &self.set {
            self.paint_cloud_mirror(place, set, window);
        }
        let horizon = self.mood.horizon();
        down(
            window,
            rect(0., top, width, 20. * place.f),
            rgba(horizon, 0.75),
            rgba(horizon, 0.),
        );
        // Light lying on the water in level flecks, streaming by on the way.
        let ((sun, _), _, shown) = self.sun(place);
        let shown = shown * (1. - self.air.weather.gloom());
        for index in 0..150 {
            let u = salt(index, 11).powf(1.5);
            let y = top + 7. + u * (bottom - top - 8.);
            let pulse = 0.5 + 0.5 * (self.t * (0.5 + salt(index, 12)) + index as f32 * 2.4).sin();
            let long = (8. + 62. * u) * (0.35 + 0.65 * salt(index, 13)) * (0.7 + 0.3 * pulse);
            let span = width + 160.;
            let x = (salt(index, 14) * span - self.odo * (0.25 + 0.95 * u) - self.t * 3. * u)
                .rem_euclid(span)
                - 80.;
            let thick = 0.7 + 1.5 * u;
            window.paint_quad(
                fill(
                    rect(x, y, long, thick),
                    rgba(blend(horizon, [1.; 3], 0.35), 0.42 * pulse),
                )
                .corner_radii(px(thick / 2.)),
            );
        }
        if shown > 0.01 {
            for index in 0..90 {
                let u = salt(index, 21);
                let y = top + 3. + u * u * (bottom - top) * 0.8;
                let lean = salt(index, 22) + salt(index, 23) - 1.;
                let x = sun + lean * (26. + 120. * u) * place.f;
                let pulse = (self.t * (1.4 + 2. * salt(index, 24)) + index as f32 * 1.7)
                    .sin()
                    .max(0.);
                let long = (5. + 26. * u) * place.f * (0.4 + 0.6 * pulse);
                window.paint_quad(fill(
                    rect(x - long / 2., y, long, 1. + 1.3 * u),
                    rgba(blend(self.mood.low, [1.; 3], 0.6), 0.9 * pulse * shown),
                ));
            }
        }
    }

    fn paint_cloud_mirror(&self, place: &Place, set: &Set, window: &mut Painter) {
        let tall = place.horizon - self.tab_bottom;
        let k = tall * self.tower_height() / 1000.;
        let sway = 110. * (self.odo * 0.00013).sin();
        let peak = place.right - place.stage * 0.3 - sway;
        let tower = set.tower((self.story.key % 2) as usize);
        let mut shapes = vec![(tower, peak - 0.6 * tower.size.0 * k, k)];
        let bank = tall * 0.31 / 400.;
        let step = 2000. * bank * 0.84;
        let slide = (self.odo * 0.035 + self.t * 0.35).rem_euclid(step * 2.);
        for index in 0..(self.size.0 / step) as usize + 4 {
            shapes.push((
                set.bank(index),
                index as f32 * step - slide - step * 0.4,
                bank * [1., 0.74][index % 2],
            ));
        }
        for (piece, x, k) in shapes {
            let Some(mirror) = &piece.mirror else { continue };
            let (w, h) = (piece.size.0 * k, piece.size.1 * k * 0.62);
            if x < self.size.0 && x + w > 0. {
                self.waver(window, mirror, rect(x, place.horizon, w, h), self.size.1, 1.);
            }
        }
    }

    /// Draws a mirrored picture in level strips, each slipping its own way.
    fn waver(&self, window: &mut Painter, image: &Arc<RenderImage>, at: Bounds, floor: f32, strength: f32) {
        let (x, w) = (f32::from(at.left()), f32::from(at.size.width));
        let (top, bottom) = (f32::from(at.top()), f32::from(at.bottom()).min(floor));
        // Whole pixels, or two strips would meet in a line.
        let scale = window.scale_factor();
        let mut y = (top * scale).round() / scale;
        while y < bottom {
            let deep = (y - top) / 150.;
            let tall = ((1.2 + deep * 1.6).min(2.6) * scale).round().max(1.) / scale;
            let slip = ((y * 0.3 + self.t * 1.9).sin() * 0.45 + (y * 0.11 - self.t * 1.2).sin())
                * (0.4 + deep * 2.4).min(3.8)
                * strength;
            let strip = rect(x - 6., y, w + 12., tall);
            let whole = rect(x + slip, top, w, f32::from(at.size.height));
            window.draw_image(strip, whole, image.clone());
            y += tall;
        }
    }

    /// Something standing in the water, `size` metres at `m` pixels each, its
    /// left end at `x`; `low` metres of the picture are below the surface.
    fn stand(&self, window: &mut Painter, piece: &Piece, x: f32, foot: f32, m: f32, low: f32) {
        let (w, h) = (piece.size.0 * m, piece.size.1 * m);
        if x > self.size.0 + 10. || x + w < -10. {
            return;
        }
        if let Some(mirror) = &piece.mirror {
            self.waver(
                window,
                mirror,
                rect(x, foot - low * m, w, h),
                foot + h * super::studio::DEEPEST,
                m / METRE,
            );
        }
        show(window, piece, rect(x, foot + low * m - h, w, h));
    }

    fn paint_islets(&self, place: &Place, set: &Set, window: &mut Painter) {
        let mut islets: Vec<(usize, f32, f32)> = self
            .passing
            .iter()
            .map(|islet| (islet.which, islet.x, islet.near))
            .collect();
        for (station, offset) in self.stations_in_view(place) {
            let turn = station
                .checked_sub(1)
                .and_then(|index| self.story.turns.get(index));
            let seed = turn.map_or(self.story.key | 1, |turn| turn.seed);
            let first = turn
                .and_then(|turn| turn.works.first())
                .map_or((seed % 5) as usize, |thing| thing.islet(seed));
            let second = (first + 1 + (seed >> 9) as usize % 4) % 5;
            let spread = (seed >> 17 & 31) as f32 - 16.;
            islets.push((second, place.x + offset * 0.4 - (165. - spread) * place.f, 0.36));
            islets.push((first, place.x + offset * 0.62 + (176. + spread) * place.f, 0.62));
        }
        islets.sort_by(|a, b| a.2.total_cmp(&b.2));
        for (which, x, near) in islets {
            let m = METRE * place.f * (0.3 + 0.6 * near);
            let foot = place.horizon + (10. + 72. * near) * place.f;
            let piece = set.islet(which);
            let left = x - piece.size.0 * m / 2.;
            self.stand(window, piece, left, foot, m, 0.4);
            self.paint_islet_life(which, (left, foot), m, window);
        }
    }

    /// The lighthouse's beam, the windmill's sails, smoke from the house.
    fn paint_islet_life(&self, which: usize, (left, foot): Point, m: f32, window: &mut Painter) {
        let at = |x: f32, y: f32| (left + x * m, foot - y * m);
        let color = |c: u32, a: f32| {
            let c = hex(c);
            rgba(std::array::from_fn(|i| c[i] * self.mood.lit[i]), a)
        };
        match which {
            0 if self.mood.lamps > 0.3 => {
                let (x, y) = at(7.59, 8.34);
                glow(
                    window,
                    x,
                    y,
                    0.7 * m,
                    1.6 * m,
                    rgba(hex(0xffe9a8), 0.75 * self.mood.lamps),
                );
                let turn = self.t * 0.55;
                for side in [0., PI] {
                    let (sin, cos) = (turn + side).sin_cos();
                    let (long, wide) = (cos * 19. * m, (0.5 + 2.2 * cos.abs()) * m);
                    let strength =
                        self.mood.lamps * (0.2 + 0.25 * sin.max(0.)) * smooth(0.05, 0.5, cos.abs());
                    let beam = [
                        (x, y - 0.22 * m),
                        (x + long, y - wide + sin * 0.6 * m),
                        (x + long, y + wide + sin * 0.6 * m),
                        (x, y + 0.22 * m),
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
            1 => {
                let (x, y) = at(6.93, 6.02);
                let turn = self.t * 0.5 + self.odo * 0.0006;
                for blade in 0..4 {
                    let (sin, cos) = (turn + blade as f32 * PI / 2.).sin_cos();
                    let p = |a: f32, b: f32| (x + (a * cos - b * sin) * m, y + (a * sin + b * cos) * m);
                    shape(
                        window,
                        &[p(0.7, 0.04), p(2.95, 0.04), p(2.95, 0.72), p(0.7, 0.62)],
                        color(0xfff7e2, 0.96),
                    );
                    let ribs: Vec<[Point; 2]> = (0..5)
                        .map(|rib| [p(0.8 + rib as f32 * 0.52, 0.04), p(0.8 + rib as f32 * 0.52, 0.68)])
                        .collect();
                    strokes(
                        window,
                        ribs.iter().map(|rib| &rib[..]),
                        (0.045 * m).max(0.6),
                        color(0x9b7350, 0.8),
                    );
                    strokes(
                        window,
                        [&[p(0., 0.), p(3., 0.)][..]],
                        (0.12 * m).max(1.),
                        color(0x8a6242, 1.),
                    );
                }
                disc(window, x, y, 0.2 * m, color(0x7c573b, 1.));
            }
            2 => {
                let (x, y) = at(8.28, 7.25);
                for index in 0..6 {
                    let u = (self.t * 0.13 + index as f32 / 6.).fract();
                    let wind = (u * 2.6 + self.t * 0.3).sin() * 0.3;
                    disc(
                        window,
                        x + (u * 1.9 + wind) * m,
                        y - u * 3.4 * m,
                        (0.16 + 0.42 * u) * m,
                        rgba(
                            blend(self.mood.horizon(), [1.; 3], 0.5),
                            0.55 * (1. - u) * smooth(0., 0.12, u),
                        ),
                    );
                }
            }
            _ => {}
        }
    }

    /// Height of the nearer wire over a place on the line, and the poles.
    pub(super) fn wire(&self, place: &Place, x: f32) -> (f32, f32) {
        if self.starlit {
            // There is none: they float in the air, some higher than others.
            return (
                place.rail - (212. + 17. * (x * 0.043 / place.f).sin()) * place.f,
                0.,
            );
        }
        let span = 380. * place.f;
        let from = place.x + 205. * place.f - self.odo;
        let u = (x - from).rem_euclid(span) / span;
        (place.rail - 176. * place.f + 118. * place.f * u * (1. - u), from)
    }

    fn paint_line(&self, place: &Place, set: &Set, window: &mut Painter) {
        let (f, m, width) = (place.f, METRE * place.f, self.size.0);
        let span = 380. * f;
        let first = self.wire(place, 0.).1.rem_euclid(span) - span;
        let ink = rgba(blend(hex(0x39405c), self.mood.dim, 0.18), 0.85);
        let mut lines = Vec::new();
        for (dx, dy) in [(0., 0.), (11., -9.)] {
            let line: Vec<Point> = (0..=(width / 16.) as usize + 1)
                .map(|step| {
                    let x = step as f32 * 16.;
                    (x + dx * f, self.wire(place, x).0 + dy * f)
                })
                .collect();
            lines.push(line);
        }
        strokes(window, lines.iter().map(|line| &line[..]), 1.1, ink);
        let track = set.track();
        let tile = 7.5 * m;
        let shift = self.odo.rem_euclid(tile);
        for index in 0..(width / tile) as usize + 2 {
            let at = rect(
                index as f32 * tile - shift,
                place.rail + 0.3 * m - track.size.1 * m,
                track.size.0 * m + 0.5,
                track.size.1 * m,
            );
            let image = track
                .image(f32::from(at.size.width) * window.scale_factor())
                .clone();
            window.draw_image(at, at, image);
        }
        let mut x = first;
        while x < width + span {
            self.stand(window, set.pole(), x - 0.95 * m, place.rail - 6. * f, m, 0.2);
            x += span;
        }
        if self.signal > 0.02 {
            self.paint_signal(place, window);
        }
    }

    /// A signal by the line, red for as long as someone has to say yes.
    fn paint_signal(&self, place: &Place, window: &mut Painter) {
        let (f, shown) = (place.f, self.signal);
        let (x, y) = (place.x + 214. * f, place.rail - 4. * f);
        let dark = rgba(hex(0x39405c), shown);
        window.paint_quad(fill(rect(x - 2. * f, y - 118. * f, 4. * f, 118. * f), dark));
        window.paint_quad(
            fill(rect(x - 11. * f, y - 158. * f, 22. * f, 44. * f), dark).corner_radii(px(8. * f)),
        );
        let beat = 0.6 + 0.4 * (self.t * 3.4).sin();
        glow(
            window,
            x,
            y - 147. * f,
            9. * f,
            22. * f,
            rgba(hex(0xff5b5b), 0.8 * shown * beat),
        );
        disc(
            window,
            x,
            y - 147. * f,
            7. * f,
            rgba(blend(hex(0xb5383f), hex(0xff6b62), beat), shown),
        );
        disc(window, x, y - 126. * f, 7. * f, rgba(hex(0x3f6b62), shown));
    }

    /// Left end of the tram and how it rides, when it is about.
    pub(super) fn tram(&self, place: &Place) -> Option<Point> {
        let journey = self.journey.as_ref()?;
        let away = match journey.stage {
            Stage::Coming => -(place.x + 420. * place.f) * (1. - (journey.t / COMING).min(1.)).powi(3),
            Stage::Leaving => {
                (self.size.0 - place.x + 420. * place.f) * (journey.t / LEAVING).min(1.).powf(2.3)
            }
            Stage::Over => return None,
            _ => 0.,
        };
        let pace = if journey.stage == Stage::Riding {
            journey.speed / 380. / place.f
        } else {
            0.5
        };
        let bob = ((self.t * 11.).sin() * 0.5 + (self.t * 4.3).sin() * 0.7) * pace.min(1.2) * place.f;
        Some((place.x - self.half() * METRE * place.f + away, place.rail + bob))
    }

    /// How far the tram's left end is from its middle, in metres.
    fn half(&self) -> f32 {
        if self.starlit { 5. } else { 5.2 }
    }

    fn paint_tram(&self, place: &Place, set: &Set, window: &mut Painter) {
        let Some((x, y)) = self.tram(place) else { return };
        let Some(journey) = &self.journey else { return };
        let m = METRE * place.f;
        let piece = set.train();
        self.stand(window, piece, x - 0.4 * m, y, m, 0.1);
        let aboard = match journey.stage {
            Stage::Boarding => journey.t > BOARDING * 0.72,
            Stage::Riding => true,
            Stage::Alighting => journey.t < ALIGHTING * 0.2,
            _ => false,
        };
        if aboard {
            let pane = rect(x + 5.52 * m, y - 3.36 * m, 1.32 * m, 1.28 * m);
            self.paint_passenger((x + 6.18 * m, y - 2.08 * m), pane, set, window);
            let glare = |a: f32, b: f32| {
                [
                    (x + a * m, y - 3.36 * m),
                    (x + b * m, y - 3.36 * m),
                    (x + (b - 0.72) * m, y - 2.08 * m),
                    (x + (a - 0.72) * m, y - 2.08 * m),
                ]
            };
            shape(window, &glare(6.5, 6.8), rgba([1.; 3], 0.22));
        }
        if self.mood.lamps > 0.3 {
            let (lx, ly) = (x + 9.95 * m, y - 1.82 * m);
            glow(
                window,
                lx,
                ly,
                0.3 * m,
                0.9 * m,
                rgba(hex(0xffeeb8), 0.8 * self.mood.lamps),
            );
            let light = rgba(hex(0xfff0c0), 0.3 * self.mood.lamps);
            let beam = [
                (lx, ly - 3.),
                (lx + 8. * m, ly - 0.4 * m),
                (lx + 8. * m, ly + 1.9 * m),
                (lx, ly + 3.),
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
        }
        if journey.speed > 60. {
            // Spray off the wheels.
            let strength = (journey.speed / 380. / place.f).min(1.);
            for index in 0..16 {
                let u = (self.t * 1.9 + salt(index, 31)).fract();
                let from = x + [1.3, 2.7, 6.8, 8.2][index % 4] * m;
                let at = (
                    from - u * (30. + 40. * salt(index, 32)) * place.f,
                    y - 2. - (u * PI).sin() * (5. + 10. * salt(index, 33)) * place.f,
                );
                disc(
                    window,
                    at.0,
                    at.1,
                    (1.2 + 1.3 * salt(index, 34)) * (1. - u * 0.5),
                    rgba([1.; 3], 0.75 * (1. - u) * strength),
                );
            }
        }
        self.paint_riders(place, set, (x, y), window);
    }

    /// Who came along on the roof of the tram, whose left end is at `x`.
    pub(super) fn paint_riders(&self, place: &Place, set: &Set, (x, y): Point, window: &mut Painter) {
        let Some(journey) = &self.journey else { return };
        let m = METRE * place.f;
        let roof = if self.starlit { &EARED } else { &ROOF };
        for (index, rider) in self.riders.iter().enumerate().take(roof.len()) {
            let age = self.t - rider.born;
            if age < 0. {
                continue;
            }
            let (rx, ry) = roof[index];
            let seat = (x + rx * m, y - ry * m);
            // Down from the clouds, with a bounce.
            let fall = (age / 0.7).min(1.);
            let bounce = if age > 0.7 {
                (-(age - 0.7) * 4.).exp() * ((age - 0.7) * 11.).sin().abs() * 11.
            } else {
                0.
            };
            let mut at = (
                seat.0,
                seat.1 - (1. - fall * fall) * 210. * place.f - bounce * place.f,
            );
            if journey.stage == Stage::Alighting || journey.stage == Stage::Leaving {
                let hop = if journey.stage == Stage::Leaving {
                    1.
                } else {
                    smooth(
                        0.25 + index as f32 * 0.07,
                        0.72 + index as f32 * 0.07,
                        journey.t / ALIGHTING,
                    )
                };
                let from = (seat.0 - (x - (place.x - self.half() * m)), seat.1);
                let wire = place.x + WIRE[index] * place.f;
                let to = (wire, self.wire(place, wire).0 + 3. * place.f);
                at = (
                    mix(from.0, to.0, hop),
                    mix(from.1, to.1, hop) - (hop * PI).sin() * 46. * place.f,
                );
            }
            let face = if age < 1.6 || journey.stage == Stage::Alighting {
                Face::Glad
            } else {
                Face::Smile
            };
            puff(
                window,
                set,
                at,
                26. * place.f,
                Guise {
                    thing: Some(rider.thing),
                    face,
                    look: Look::default(),
                    wear: self.wear(),
                },
                self.t + index as f32 * 3.7,
            );
        }
    }

    /// The stations near enough to be seen, and how far they are off.
    pub(super) fn stations_in_view(&self, place: &Place) -> impl Iterator<Item = (usize, f32)> + '_ {
        let far = (self.size.0 + 300.) / 0.4;
        let place = *place;
        (0..=self.story.turns.len())
            .map(move |station| (station, self.offset(station, place.f)))
            .filter(move |(_, offset)| offset.abs() < far)
    }

    pub(super) fn kind(&self, station: usize) -> usize {
        station
            .checked_sub(1)
            .and_then(|index| self.story.turns.get(index))
            .map_or(0, |turn| (turn.seed >> 23) as usize % 3)
    }

    pub(super) fn paint_stations(&self, place: &Place, set: &Set, window: &mut Painter) {
        let m = METRE * place.f;
        for (station, offset) in self.stations_in_view(place) {
            let yard = self.yard(station);
            let left = place.x + offset - yard.middle * m;
            if left > self.size.0 + 60. || left + 16. * m < -60. {
                continue;
            }
            let kind = self.kind(station);
            if self.starlit {
                self.paint_trickle((left + yard.middle * m, place.foot + 1.9 * m), place.f, window);
            }
            self.stand(
                window,
                set.station(kind),
                left - yard.margin * m,
                place.foot,
                m,
                yard.low,
            );
            if self.mood.lamps > 0.25 {
                let (x, y) = (left + yard.lamp.0 * m, place.foot - yard.lamp.1 * m);
                glow(
                    window,
                    x,
                    y,
                    0.35 * m,
                    1.3 * m,
                    rgba(hex(0xffe3a0), 0.85 * self.mood.lamps),
                );
                let light = rgba(hex(0xffdf9c), 0.2 * self.mood.lamps);
                let cone = [
                    (x - 0.25 * m, y),
                    (x + 0.25 * m, y),
                    (x + 1.7 * m, y + 3.6 * m),
                    (x - 1.7 * m, y + 3.6 * m),
                ];
                shape(
                    window,
                    &cone,
                    linear_gradient(
                        180.,
                        linear_color_stop(light, 0.),
                        linear_color_stop(light.opacity(0.), 1.),
                    ),
                );
            }
            self.paint_sign(
                station,
                (left + yard.sign.0 * m, place.foot - yard.sign.1 * m),
                place.f,
                window,
            );
            // Puffs from the previous ride sit along the wire.
            let riding = self
                .journey
                .as_ref()
                .is_some_and(|journey| station == journey.from + 1);
            if let Some(turn) = station
                .checked_sub(1)
                .and_then(|index| self.story.turns.get(index))
                .filter(|_| !riding)
            {
                let seats = &WIRE[..turn.works.len().min(WIRE.len())];
                if self.starlit && seats.len() > 1 {
                    let ends = seats
                        .iter()
                        .fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
                    self.paint_thread(
                        place,
                        (
                            place.x + offset + ends.0 * place.f,
                            place.x + offset + ends.1 * place.f,
                        ),
                        window,
                    );
                }
                for (index, thing) in turn.works.iter().enumerate().take(WIRE.len()) {
                    let x = place.x + offset + WIRE[index] * place.f;
                    self.perch(place, set, x, *thing, index, window);
                }
            }
            if kind == 1 {
                self.paint_petals(left + 4.3 * m, place, window);
            }
        }
    }

    fn perch(&self, place: &Place, set: &Set, x: f32, thing: Thing, index: usize, window: &mut Painter) {
        let y = self.wire(place, x).0 + 3. * place.f + (self.t * 1.3 + index as f32).sin() * 1.2;
        let near = self
            .pointer
            .is_some_and(|(px, py)| (px - x).abs() < 34. && (py - y + 16.).abs() < 34.);
        let hop = if near { (self.t * 9.).sin().abs() * 7. } else { 0. };
        let face = match () {
            () if near || self.landed < 3. => Face::Glad,
            () if self.dozing() || (self.mood.stars > 0.98 && !self.starlit) => Face::Asleep,
            () => Face::Smile,
        };
        let look = self
            .pointer
            .map_or(Look::default(), |to| Look::towards((x, y - 14.), to));
        puff(
            window,
            set,
            (x, y - hop),
            23. * place.f,
            Guise {
                thing: Some(thing),
                face,
                look,
                wear: self.wear(),
            },
            self.t + index as f32 * 5.3,
        );
    }

    /// The station's name, and which stop it is.
    fn paint_sign(&self, station: usize, at: Point, f: f32, window: &mut Painter) {
        if window.zoom() * f < 0.54 {
            return;
        }
        let title: String = self.story.title.to_owned();
        let ink = if self.starlit {
            hex(0x2b2a6e)
        } else {
            blend(hex(0x24506a), hex(0x4a3520), self.mood.lamps * 0.6)
        };
        let board = if self.starlit { 64. } else { 78. } * f;
        let stop = if station == 0 && self.story.base == 0 {
            "始发站".to_owned()
        } else {
            format!("第 {} 站", self.story.base + station as u64)
        };
        let title = if title.is_empty() { stop.clone() } else { title };
        let lone = if title == stop { 4.5 } else { 0. };
        label(
            &title,
            (at.0, at.1 + (lone - 11.) * f),
            board,
            11.5 * f,
            14. * f,
            FontWeight::BOLD,
            rgba(ink, 1.),
            window,
        );
        if title != stop {
            label(
                &stop,
                (at.0, at.1 + 2.5 * f),
                board,
                7. * f,
                9. * f,
                FontWeight::MEDIUM,
                rgba(ink, 0.8),
                window,
            );
        }
    }

    /// Discs of light thrown across the picture by a low sun.
    fn paint_flare(&self, place: &Place, window: &mut Painter) {
        let (at, moon, shown) = self.sun(place);
        let strength = shown * (1. - self.air.weather.gloom()) * self.mood.by_low;
        if moon || strength < 0.3 {
            return;
        }
        let through = (place.right - place.stage * 0.42, place.horizon - 40. * place.f);
        for (t, r, c, a) in [
            (0.32, 15., 0xffe3a6, 0.10),
            (0.62, 32., 0xffb58c, 0.08),
            (0.9, 9., 0xfff3c8, 0.16),
            (1.35, 52., 0xff9fb0, 0.06),
            (1.7, 20., 0xb9d8ff, 0.09),
        ] {
            let (x, y) = (mix(at.0, through.0, t), mix(at.1, through.1, t));
            disc(window, x, y, r * place.f, rgba(hex(c), a * strength));
        }
    }

    pub(super) fn paint_haze(&self, place: &Place, window: &mut Painter) {
        if self.haze <= 0.004 {
            return;
        }
        let alpha = smooth(0., 1., self.haze);
        self.wash(0., place.horizon, alpha, window);
        let (a, b): (Color, Color) = (self.mood.horizon(), blend(self.mood.deep, self.mood.near, 0.6));
        down(
            window,
            rect(0., place.horizon, self.size.0, self.size.1 - place.horizon),
            rgba(a, alpha),
            rgba(b, alpha),
        );
    }
}

/// Light spread softly round a box.
pub(super) fn halo(window: &mut Painter, at: Bounds, blur: f32, color: gpui::Hsla) {
    let shadow = gpui::BoxShadow {
        color,
        offset: point(px(0.), px(0.)),
        blur_radius: px(blur),
        spread_radius: px(0.),
        inset: false,
    };
    window.paint_drop_shadows(at, gpui::Corners::all(at.size.height / 2.), &[shadow]);
}

/// A few small words, by the middle of their upper edge.
pub(super) fn write(text: &str, at: Point, size: f32, color: gpui::Hsla, window: &mut Painter) {
    label(
        text,
        at,
        260.,
        size,
        size * 1.5,
        FontWeight::MEDIUM,
        color,
        window,
    );
}
fn label(
    text: &str,
    at: Point,
    most: f32,
    size: f32,
    height: f32,
    weight: FontWeight,
    color: gpui::Hsla,
    p: &mut Painter,
) {
    use crate::canvas::Canvas;
    let center = p.at(at.0, at.1);
    let z = p.zoom();
    match &mut p.inner {
        Canvas::Gpu(f, _) => f.label(
            text,
            [center.x.into(), center.y.into()],
            size * z,
            most * z,
            weight == FontWeight::BOLD,
            crate::canvas::color(color),
        ),
        Canvas::Ui(w, cx) => {
            let (line, width) = fitted(text, most * z, size * z, weight, color, w);
            let _ = line.paint(
                gpui::point(center.x - px(width / 2.), center.y),
                px(height * z),
                TextAlign::Left,
                None,
                w,
                cx,
            );
        }
    }
}

/// A line no wider than `most`: smaller at first, then cut short.
fn fitted(
    text: &str,
    most: f32,
    size: f32,
    weight: FontWeight,
    color: gpui::Hsla,
    window: &mut gpui::Window,
) -> (gpui::ShapedLine, f32) {
    let shape = |text: &str, size: f32, window: &mut gpui::Window| {
        let text = SharedString::from(text.to_owned());
        let mut face = font("Microsoft YaHei UI");
        face.weight = weight;
        let run = TextRun {
            len: text.len(),
            font: face,
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = window.text_system().shape_line(text, px(size), &[run], None);
        let width = f32::from(line.width);
        (line, width)
    };
    let mut kept: Vec<char> = text.chars().take(24).collect();
    let (line, width) = shape(text, size, window);
    if width <= most && text.chars().count() <= 24 {
        return (line, width);
    }
    let size = size * 0.86;
    loop {
        let cut: String = if kept.len() < text.chars().count() {
            kept.iter().collect::<String>() + "…"
        } else {
            kept.iter().collect()
        };
        let (line, width) = shape(&cut, size, window);
        if width <= most || kept.len() < 3 {
            return (line, width);
        }
        kept.pop();
    }
}
