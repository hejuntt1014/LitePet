//! What falls, drifts and shines with the season and the weather.

use std::f32::consts::{PI, TAU};

use crate::canvas::{fill, linear_gradient};
use crate::paint::Painter;
use gpui::{Hsla, linear_color_stop, px};

use super::{
    Place, Point, Sim,
    almanac::Feast,
    life::oval,
    rgba,
    scene::salt,
    sky::{Color, blend, hex, mix, smooth},
};
use crate::ambience::brush::{disc, glow, rect, shape, strokes};

/// Seconds from one chance of lightning to the next.
const BOLT: f32 = 7.5;

impl Sim {
    /// How bright the last flash still is: a stroke, and a weaker one right
    /// after it.
    pub(super) fn lightning(&self) -> f32 {
        let storm = self.air.weather.storm;
        if storm < 0.3 {
            return 0.;
        }
        let since = self.since_struck();
        let after = |t: f32| if t > 0. { (-t * 4.6).exp() } else { 0. };
        (after(since) + 0.6 * after(since - 0.19)).min(1.) * storm
    }

    /// Seconds since this round's stroke; below zero before it.
    pub(super) fn since_struck(&self) -> f32 {
        self.t % BOLT - 1. - salt((self.t / BOLT) as usize, 71) * (BOLT - 3.)
    }

    /// Rings on the sea, under the rain.
    pub(super) fn paint_rings(&self, place: &Place, window: &mut Painter) {
        let rain = self.air.weather.rain;
        if rain < 0.04 {
            return;
        }
        for index in 0..44 {
            let rate = self.t * 1.1 + salt(index, 55);
            let (round, u) = (rate as usize, rate.fract());
            let depth = salt(index + round * 31, 56);
            let at = (
                place.right - salt(index + round * 31, 57) * (place.right - place.left),
                mix(place.horizon + 10., self.size.1 - 30., depth),
            );
            oval(
                window,
                at,
                (3. + 13. * u) * (0.4 + depth),
                1.,
                rgba([1.; 3], 0.55 * (1. - u) * rain),
            );
        }
    }

    pub(super) fn paint_lightning(&self, place: &Place, window: &mut Painter) {
        if self.flash < 0.01 {
            return;
        }
        let violet = hex(0xe6e4ff);
        window.paint_quad(fill(
            rect(0., 0., self.size.0, place.horizon),
            rgba(violet, 0.3 * self.flash),
        ));
        window.paint_quad(fill(
            rect(0., place.horizon, self.size.0, self.size.1 - place.horizon),
            rgba(violet, 0.15 * self.flash),
        ));
        if self.flash < 0.12 {
            return;
        }
        let round = (self.t / BOLT) as usize;
        let room = place.stage;
        // Out of the foot of the clouds, which light up from within.
        let high = place.horizon - self.tab_bottom;
        let from = (
            place.right - room * (0.1 + 0.5 * salt(round, 72)),
            self.tab_bottom + high * 0.26,
        );
        let at = (from.0 + (salt(round, 73) - 0.5) * 0.36 * high, place.horizon - 2.);
        glow(
            window,
            from.0,
            from.1 - high * 0.06,
            high * 0.12,
            high * 0.42,
            rgba(violet, 0.62 * self.flash),
        );
        // It is out sooner than the light it leaves in the clouds.
        let bolt = smooth(0.12, 0.5, self.flash);
        let f = place.f;
        let trunk = jagged(from, at, 0.16, round * 997);
        for point in trunk.iter().step_by(3) {
            glow(
                window,
                point.0,
                point.1,
                3. * f,
                30. * f,
                rgba(violet, 0.2 * bolt),
            );
        }
        for (index, start) in [6, 11, 15, 21].into_iter().enumerate() {
            let side = if (index + round) % 2 == 0 { 1. } else { -1. };
            let long = high * (0.12 + 0.14 * salt(round * 31 + index, 75));
            let root = trunk[start];
            let twig = jagged(
                root,
                (
                    root.0 + side * long,
                    root.1 + long * (0.5 + 0.6 * salt(round * 31 + index, 76)),
                ),
                0.2,
                round * 131 + index,
            );
            tapered(window, &twig, 1.9 * f, 0.3 * f, rgba(violet, 0.85 * bolt));
        }
        tapered(window, &trunk, 6.4 * f, 3. * f, rgba(hex(0xc9c4ff), 0.45 * bolt));
        tapered(window, &trunk, 3.6 * f, 1.3 * f, rgba([1.; 3], bolt));
        // Where it strikes, and its broken picture in the water.
        glow(window, at.0, at.1, 10. * f, 90. * f, rgba(violet, 0.5 * bolt));
        for index in 0..16 {
            let deep = (index as f32 + 0.6) * (self.size.1 - place.horizon) * 0.045;
            let wide = (10. + 34. * salt(round * 61 + index, 77)) * place.f;
            let x = at.0 + (salt(round * 61 + index, 78) - 0.5) * (14. + deep * 0.3);
            window.paint_quad(
                fill(
                    rect(x - wide / 2., place.horizon + deep, wide, 1.6 * place.f),
                    rgba(violet, 0.6 * bolt * (1. - index as f32 / 17.)),
                )
                .corner_radii(px(0.8 * place.f)),
            );
        }
    }

    /// The moon in its true phase.
    pub(super) fn paint_moon(&self, at: Point, r: f32, shown: f32, window: &mut Painter) {
        let full = 0.5 - 0.5 * (self.moon * TAU).cos();
        disc(
            window,
            at.0,
            at.1,
            r,
            rgba(
                blend(self.mood.sky_at(0.3), MOONLIGHT, 0.12),
                0.8 * shown * (0.12 + 0.88 * full),
            ),
        );
        moon(window, at, r, self.moon, shown);
    }

    /// The river of stars, clearest on summer nights.
    pub(super) fn paint_milky_way(&self, place: &Place, window: &mut Painter) {
        let shown = smooth(0.6, 1., self.mood.stars)
            * mix(0.35, 1., self.air.season.summer)
            * (1. - self.air.weather.gloom());
        if shown < 0.02 {
            return;
        }
        // From the sea on the right up to the left, corner to corner.
        let (left, right) = (place.right - place.stage * 1.3, place.right + place.stage * 0.02);
        let (top, foot) = (self.tab_bottom - 50., place.horizon);
        let (wide, high) = (right - left, foot - top);
        if let Some(river) = self.set.as_ref().and_then(|set| set.river.as_ref()) {
            super::scene::show(window, river, rect(left, top, wide, high));
        }
        let long = wide.hypot(high);
        for index in 0..300 {
            let u = salt(index, 81);
            let off = (salt(index, 82) + salt(index, 83) + salt(index, 84) - 1.5) * 0.3 * high;
            let at = (
                right - wide * u + off * high / long,
                foot - high * u - off * wide / long,
            );
            if at.1 < place.horizon - 30. {
                let r = 0.35 + 0.75 * salt(index, 85).powi(4);
                window.paint_quad(
                    fill(
                        rect(at.0 - r, at.1 - r, r * 2., r * 2.),
                        rgba(
                            [1.; 3],
                            (0.35 + 0.5 * salt(index, 86)) * shown * smooth(0.05, 0.35, u),
                        ),
                    )
                    .corner_radii(px(r)),
                );
            }
        }
    }

    /// Mist lying on the water.
    pub(super) fn paint_fog(&self, place: &Place, window: &mut Painter) {
        let fog = self
            .air
            .weather
            .fog
            .max(self.air.weather.snow * 0.45)
            .max(self.air.weather.rain * 0.3);
        if fog < 0.03 {
            return;
        }
        let c = blend(self.mood.horizon(), [1.; 3], 0.25 * (1. - self.mood.stars));
        let (clear, thick) = (rgba(c, 0.), rgba(c, 0.86 * fog));
        let (up, below) = (150. * place.f, 74. * place.f);
        window.paint_quad(fill(
            rect(0., place.horizon - up, self.size.0, up + 0.5),
            linear_gradient(180., linear_color_stop(clear, 0.), linear_color_stop(thick, 1.)),
        ));
        window.paint_quad(fill(
            rect(0., place.horizon, self.size.0, below),
            linear_gradient(180., linear_color_stop(thick, 0.), linear_color_stop(clear, 1.)),
        ));
        for index in 0..7 {
            let span = self.size.0 + 700.;
            let x = (salt(index, 91) * span + self.t * (5. + 5. * salt(index, 92)) - self.odo * 0.4)
                .rem_euclid(span)
                - 350.;
            let y = place.horizon + (12. + 88. * salt(index, 93)) * place.f;
            let wide = 190. + 170. * salt(index, 94);
            window.paint_drop_shadows(
                rect(x - wide / 2., y - 7., wide, 14.),
                gpui::Corners::all(px(7.)),
                &[gpui::BoxShadow {
                    color: rgba(c, 0.6 * fog),
                    offset: gpui::point(px(0.), px(0.)),
                    blur_radius: px(26. * place.f),
                    spread_radius: px(0.),
                    inset: false,
                }],
            );
        }
    }

    pub(super) fn paint_fall(&self, place: &Place, window: &mut Painter) {
        let weather = self.air.weather;
        let (top, foot) = (self.tab_bottom, self.size.1);
        if weather.rain > 0.04 {
            let lean = 0.1 + 0.34 * weather.wind;
            let pale: Color = if self.dark {
                [0.72, 0.8, 1.]
            } else {
                [0.93, 0.97, 1.]
            };
            for (count, wide, alpha, from) in [(110., 0.8, 0.34, 0), (70., 1.4, 0.55, 500)] {
                let near = from > 0;
                let count = (count * (0.55 + 0.45 * weather.storm)) as usize;
                let drops: Vec<[Point; 2]> = (from..from + count)
                    .map(|index| {
                        let u = (self.t * (if near { 1.9 } else { 1.35 } + 0.5 * salt(index, 51))
                            + salt(index, 52))
                        .fract();
                        let long = (if near { 30. } else { 15. }) * (0.7 + 0.6 * salt(index, 53));
                        let x = place.left + salt(index, 54) * (place.right - place.left + 260.)
                            - u * lean * (foot - top) * 0.6;
                        let y = top - 40. + u * (foot - top + 40.);
                        [(x, y), (x - long * lean, y + long)]
                    })
                    .collect();
                strokes(
                    window,
                    drops.iter().map(|drop| &drop[..]),
                    wide,
                    rgba(pale, alpha * weather.rain),
                );
            }
            // It leaps up where it hits the platform.
            for index in 0..14 {
                let rate = self.t * 2.3 + salt(index, 58);
                let (round, u) = (rate as usize, rate.fract());
                if u > 0.45 {
                    continue;
                }
                let u = u / 0.45;
                let (x, y) = (
                    place.right - (0.04 + 0.6 * salt(index + round * 17, 59)) * place.stage,
                    place.foot - 20. * place.f * salt(index + round * 17, 60),
                );
                let (out, up) = ((2. + 5. * u) * place.f, (1. + 6. * u * (1.6 - u)) * place.f);
                let sides = [-1., 0.15, 1.].map(|way: f32| {
                    [
                        (x + way * out * 0.6, y - up * 0.6),
                        (x + way * out, y - up * (1.2 - 0.3 * way.abs())),
                    ]
                });
                strokes(
                    window,
                    sides.iter().map(|side| &side[..]),
                    0.9,
                    rgba([1.; 3], 0.6 * (1. - u) * weather.rain),
                );
            }
        }
        if weather.snow > 0.04 {
            let count = (250. * (0.4 + 0.6 * weather.snow)) as usize;
            for index in 0..count {
                let near = salt(index, 61).powi(2);
                let pace = 0.045 + 0.075 * near;
                let u = (self.t * pace + salt(index, 62)).fract();
                let sway = (self.t * (0.6 + salt(index, 63)) + index as f32).sin() * (7. + 13. * near);
                let blown =
                    self.t * (10. + 60. * weather.wind) * (0.4 + near) + self.odo * (0.2 + 0.6 * near);
                let span = place.right - place.left + 60.;
                let x = place.left - 30. + (salt(index, 64) * span + sway - blown).rem_euclid(span);
                let r = 1.1 + 2.7 * near;
                disc(
                    window,
                    x,
                    top + u * (foot - top),
                    r,
                    rgba(
                        [1.; 3],
                        (0.55 + 0.4 * near) * weather.snow.min(0.9) * smooth(0., 0.04, u),
                    ),
                );
            }
        }
    }

    /// Petals in spring, leaves in autumn, fireflies on summer nights.
    pub(super) fn paint_drift(&self, place: &Place, window: &mut Painter) {
        let (season, weather) = (self.air.season, self.air.weather);
        let room = place.stage;
        let wet = 1. - 0.7 * weather.rain;
        let gust = 0.5 + 1.6 * weather.wind;
        for (much, count, autumn) in [(season.spring, 26., false), (season.autumn, 18., true)] {
            for index in 0..(count * much * wet * (0.6 + 0.6 * weather.wind)) as usize {
                let (u, phase) = (
                    (self.t * (0.05 + 0.04 * salt(index, 101)) * gust.sqrt() + salt(index, 102)).fract(),
                    self.t * (1.1 + salt(index, 103)) + index as f32 * 1.7,
                );
                let x = place.right + 60.
                    - salt(index, 104) * room * 1.15
                    - u * (90. + 130. * salt(index, 105)) * gust
                    + phase.sin() * 13.;
                let y = self.tab_bottom + (0.1 + 0.95 * u) * (place.foot - self.tab_bottom);
                let shown = smooth(0., 0.08, u) * smooth(1., 0.93, u);
                let size = (3. + 2.4 * salt(index, 106)) * place.f;
                if autumn {
                    let c = [0xe0552f, 0xf0a22e, 0xc93a34, 0xf6c04a][index % 4];
                    leaf(window, (x, y), size * 1.75, phase, self.in_light(hex(c), shown));
                } else {
                    petal(
                        window,
                        (x, y),
                        size,
                        phase,
                        self.in_light(
                            hex(if index % 3 == 0 { 0xffd9e6 } else { 0xffb0cd }),
                            0.95 * shown,
                        ),
                    );
                }
            }
        }
        let flies =
            season.summer * smooth(18.9, 19.9, self.air.hour) * smooth(27.5, 26., self.air.hour) * wet;
        for index in 0..(17. * flies) as usize {
            let t = self.t * (0.13 + 0.1 * salt(index, 111)) + index as f32 * 2.3;
            let x = place.right - room * (0.06 + 0.84 * salt(index, 112))
                + (t * 1.9).sin() * 34.
                + (t * 0.7).cos() * 22.;
            let y = place.foot - (24. + 170. * salt(index, 113)) * place.f + (t * 1.4).cos() * 20.;
            let beat = (self.t * (0.9 + 0.6 * salt(index, 114)) + index as f32)
                .sin()
                .max(0.)
                .powf(1.6);
            glow(window, x, y, 2.4, 11., rgba(hex(0xd8ff7a), 0.75 * beat * flies));
            disc(window, x, y, 1.5, rgba(hex(0xf6ffd0), beat * flies));
            let under = place.foot + (place.foot - y) * 0.25;
            disc(window, x, under, 1.2, rgba(hex(0xd8ff7a), 0.3 * beat * flies));
        }
    }

    /// Leaves or petals off the tree on the platform.
    pub(super) fn paint_petals(&self, x: f32, place: &Place, window: &mut Painter) {
        let season = self.air.season;
        let (much, autumn) = if season.spring > season.autumn {
            (season.spring, false)
        } else {
            (season.autumn, true)
        };
        for index in 0..(13. * much) as usize {
            let u = (self.t * (0.075 + 0.04 * salt(index, 41)) + salt(index, 42)).fract();
            let phase = self.t * 1.7 + index as f32 * 1.9;
            let at = (
                x + (salt(index, 43) - 0.5) * 110. * place.f - u * (90. + 70. * salt(index, 44)) * place.f
                    + phase.sin() * 8.,
                place.foot - (165. - 175. * u) * place.f,
            );
            let shown = smooth(0., 0.08, u) * smooth(1., 0.9, u);
            if autumn {
                leaf(
                    window,
                    at,
                    5.4 * place.f,
                    phase,
                    self.in_light(hex([0xe0552f, 0xf0a22e][index % 2]), shown),
                );
            } else {
                petal(
                    window,
                    at,
                    3.4 * place.f,
                    phase,
                    self.in_light(hex(0xffb3cf), 0.95 * shown),
                );
            }
        }
    }

    /// A colour as the hour shows it.
    pub(super) fn in_light(&self, c: Color, alpha: f32) -> Hsla {
        rgba(
            std::array::from_fn(|i| c[i] * mix(1., self.mood.lit[i], 0.8)),
            alpha,
        )
    }

    /// Bulbs or lanterns strung along the nearer wire.
    pub(super) fn paint_feast(&self, place: &Place, window: &mut Painter) {
        let Some(feast) = self.feast else { return };
        let gap = match feast {
            Feast::Christmas => 25. * place.f,
            Feast::Lanterns => 78. * place.f,
        };
        let first = (self.odo / gap).floor() as i64;
        for index in first - 1..first + (self.size.0 / gap) as i64 + 2 {
            let x = index as f32 * gap - self.odo;
            let y = self.wire(place, x).0;
            let lamps = 0.35 + 0.65 * self.mood.lamps;
            match feast {
                Feast::Christmas => {
                    let which = index.rem_euclid(5) as usize;
                    let c = hex([0xff6b6b, 0xffd45e, 0x6fd39a, 0x6bb8ff, 0xff9ad0][which]);
                    let on = 0.55 + 0.45 * (self.t * 1.7 + which as f32 * 1.26).sin();
                    let r = 3.4 * place.f;
                    window.paint_quad(fill(
                        rect(x - 0.9, y, 1.8, 4. * place.f),
                        rgba(hex(0x39405c), 0.9),
                    ));
                    glow(
                        window,
                        x,
                        y + 6.5 * place.f,
                        r,
                        9. * place.f,
                        rgba(c, 0.8 * on * lamps),
                    );
                    disc(
                        window,
                        x,
                        y + 6.5 * place.f,
                        r,
                        rgba(blend(c, [1.; 3], 0.35 * on), 1.),
                    );
                }
                Feast::Lanterns => {
                    let f = place.f;
                    let x = x + (self.t * 1.2 + index as f32).sin() * 1.6;
                    let red = blend(hex(0xd8382f), hex(0xff6a45), lamps * 0.8);
                    glow(
                        window,
                        x,
                        y + 16. * f,
                        10. * f,
                        22. * f,
                        rgba(hex(0xff7a4a), 0.7 * lamps),
                    );
                    window.paint_quad(fill(rect(x - 0.6, y, 1.2, 7. * f), rgba(hex(0x5a3a30), 1.)));
                    window.paint_quad(
                        fill(rect(x - 11. * f, y + 7. * f, 22. * f, 18. * f), rgba(red, 1.))
                            .corner_radii(px(9. * f)),
                    );
                    window.paint_quad(
                        fill(
                            rect(x - 4.5 * f, y + 7. * f, 9. * f, 18. * f),
                            rgba(blend(red, hex(0xffc27a), 0.4), 0.8),
                        )
                        .corner_radii(px(4.5 * f)),
                    );
                    for top in [6., 24.] {
                        window.paint_quad(
                            fill(
                                rect(x - 6. * f, y + top * f, 12. * f, 2.4 * f),
                                rgba(hex(0xf6c65c), 1.),
                            )
                            .corner_radii(px(1.2 * f)),
                        );
                    }
                    window.paint_quad(
                        fill(
                            rect(x - 1.2 * f, y + 26. * f, 2.4 * f, 9. * f),
                            rgba(hex(0xf0b04a), 1.),
                        )
                        .corner_radii(px(1.2 * f)),
                    );
                }
            }
        }
    }
}

fn petal(window: &mut Painter, at: Point, r: f32, phase: f32, color: Hsla) {
    let (sin, cos) = phase.sin_cos();
    let thin = 0.35 + 0.65 * (phase * 0.8).cos().abs();
    let p = |a: f32, b: f32| {
        (
            at.0 + (a * cos - b * thin * sin) * r,
            at.1 + (a * sin + b * thin * cos) * r,
        )
    };
    shape(
        window,
        &[
            p(-1.2, 0.),
            p(-0.5, 0.75),
            p(0.6, 0.7),
            p(1.2, 0.2),
            p(0.85, 0.),
            p(1.2, -0.2),
            p(0.6, -0.7),
            p(-0.5, -0.75),
        ],
        color,
    );
}

/// A maple leaf, turning as it falls.
fn leaf(window: &mut Painter, at: Point, r: f32, phase: f32, color: Hsla) {
    let (sin, cos) = (phase * 0.7).sin_cos();
    let thin = 0.4 + 0.6 * (phase * 0.9).cos().abs();
    let p = |angle: f32, far: f32| {
        let (s, c) = (angle * PI).sin_cos();
        let (a, b) = (c * far, s * far * thin);
        (at.0 + (a * cos - b * sin) * r, at.1 + (a * sin + b * cos) * r)
    };
    let outline = [
        p(0., 1.),
        p(0.12, 0.45),
        p(0.28, 0.95),
        p(0.4, 0.42),
        p(0.58, 0.8),
        p(0.78, 0.36),
        p(1., 0.3),
        p(-0.78, 0.36),
        p(-0.58, 0.8),
        p(-0.4, 0.42),
        p(-0.28, 0.95),
        p(-0.12, 0.45),
    ];
    shape(window, &outline, color);
    strokes(
        window,
        [&[p(1., 0.25), p(1., 0.95)][..]],
        (r * 0.14).max(0.8),
        color,
    );
}

const MOONLIGHT: Color = hex(0xfffbea);

/// The lit part of the moon, and the light round it.
pub(super) fn moon(window: &mut Painter, (x, y): Point, r: f32, phase: f32, shown: f32) {
    let full = 0.5 - 0.5 * (phase * TAU).cos();
    let much = shown * (0.25 + 0.75 * full);
    glow(window, x, y, r * 3.4, r * 8., rgba(hex(0xb4c8ff), 0.42 * much));
    glow(window, x, y, r * 1.7, r * 2.6, rgba(hex(0xe8ecff), 0.4 * much));
    glow(window, x, y, r * 1.08, r * 0.9, rgba(hex(0xfff2d0), 0.85 * much));
    let side = if phase < 0.5 { 1. } else { -1. };
    let edge = (phase * TAU).cos() * side;
    let along = |step: usize| (step as f32 / 24. * PI).sin_cos();
    let rim = (0..=24).map(|step| (x + side * along(step).0 * r, y - along(step).1 * r));
    let inner = (0..=24)
        .rev()
        .map(|step| (x + edge * along(step).0 * r, y - along(step).1 * r));
    shape(
        window,
        &rim.chain(inner).collect::<Vec<Point>>(),
        rgba(MOONLIGHT, shown),
    );
    for (dx, dy, k) in [(-0.35, -0.2, 0.2), (0.25, 0.3, 0.26), (0.32, -0.36, 0.13)] {
        if if side > 0. { dx > edge } else { dx < edge } {
            disc(
                window,
                x + dx * r,
                y + dy * r,
                k * r,
                rgba(hex(0xe9dfc2), 0.5 * shown),
            );
        }
    }
}

/// A crooked line between two points; `rough` is how far it strays for its
/// length.
fn jagged(from: Point, to: Point, rough: f32, seed: usize) -> Vec<Point> {
    let mut line = vec![from, to];
    for level in 0..5 {
        line = line
            .windows(2)
            .enumerate()
            .flat_map(|(index, ends)| {
                let ((ax, ay), (bx, by)) = (ends[0], ends[1]);
                let off = (salt(seed + index + level * 57, 79) - 0.5) * 2. * rough;
                let t = 0.38 + 0.24 * salt(seed + index + level * 57, 80);
                [
                    ends[0],
                    (mix(ax, bx, t) + (by - ay) * off, mix(ay, by, t) - (bx - ax) * off),
                ]
            })
            .chain([to])
            .collect();
    }
    line
}

/// A line that thins out from its first point to its last.
fn tapered(window: &mut Painter, line: &[Point], from: f32, to: f32, color: Hsla) {
    let half = |index: usize| mix(from, to, index as f32 / (line.len() - 1) as f32) / 2.;
    let across = |index: usize| {
        let (a, b) = (
            line[index.saturating_sub(1)],
            line[(index + 1).min(line.len() - 1)],
        );
        let long = (b.0 - a.0).hypot(b.1 - a.1).max(0.01);
        ((a.1 - b.1) / long * half(index), (b.0 - a.0) / long * half(index))
    };
    let side = |way: f32| {
        move |index: usize| {
            (
                line[index].0 + way * across(index).0,
                line[index].1 + way * across(index).1,
            )
        }
    };
    let edge: Vec<Point> = (0..line.len())
        .map(side(1.))
        .chain((0..line.len()).rev().map(side(-1.)))
        .collect();
    shape(window, &edge, color);
}
