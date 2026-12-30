//! Each plate has its own mix of moving objects. Velocities use seconds,
//! keeping the same paths at the lower cadence of an inactive window.
use super::{
    Air, Bounds, Playback, Theme,
    art::geometry,
    brush::{disc, glow, ring, strokes},
    details,
    shapes::{Shape, sprite},
    shoal::School,
    tint,
    weather::noise,
};
use Theme::*;
use litepet_scenery::canvas::Canvas as Window;
use std::f32::consts::TAU;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Kind {
    Petal,
    Blossom,
    Bubble,
    Leaf,
    Snow,
    Flake,
    Heart,
    Star,
    Spark,
    Glint,
    Light,
    Gold,
    Marine,
    Butterfly,
}
use Kind::*;

// Kind, density per megapixel, small/large diameter, signed vertical speed.
type Spec = (Kind, f32, f32, f32, f32);
fn mix(theme: Theme) -> &'static [Spec] {
    match theme {
        Base => &[(Spark, 7., 3., 6., -3.), (Glint, 12., 1.5, 4., -5.)],
        Pink => &[(Petal, 9., 7., 14., 15.), (Spark, 7., 3., 7., -3.)],
        Paper => &[(Light, 12., 2., 4., -4.), (Spark, 4., 3., 7., -1.)],
        Terminal => &[(Spark, 12., 3., 7., -2.), (Marine, 17., 1.4, 3., -4.)],
        Winter => &[(Snow, 54., 2., 6., 32.), (Flake, 8., 8., 17., 26.)],
        Frost => &[(Snow, 58., 2., 6., 29.), (Flake, 9., 8., 15., 24.)],
        Spring => &[(Petal, 45., 11., 19., 31.), (Blossom, 3., 17., 24., 21.)],
        Summer => &[(Bubble, 9., 12., 34., -18.), (Spark, 16., 3., 7., 0.)],
        Autumn => &[(Leaf, 24., 13., 24., 40.), (Light, 14., 2., 5., -4.)],
        Kawaii => &[
            (Heart, 8., 13., 24., -17.),
            (Star, 6., 13., 21., -16.),
            (Spark, 14., 4., 10., -3.),
        ],
        Xiaoke => &[(Gold, 52., 2., 5., -2.), (Spark, 10., 4., 8., -1.)],
        Abyss => &[(Bubble, 12., 7., 21., -24.), (Marine, 36., 1., 3., 6.)],
        Post => &[(Butterfly, 4., 14., 32., -19.), (Spark, 17., 4., 11., -3.)],
    }
}

struct Mote {
    kind: Kind,
    seed: f32,
    x: f32,
    y: f32,
    size: f32,
    alpha: f32,
    speed: f32,
    turn: f32,
}
struct Pop {
    x: f32,
    y: f32,
    age: f32,
    size: f32,
}

#[derive(PartialEq, Clone, Copy)]
struct Layout {
    theme: Theme,
    w: f32,
    h: f32,
    animated: bool,
    season: Option<usize>,
    snow: f32,
    dry: bool,
    sunny: bool,
}
#[derive(Default)]
pub(super) struct Field {
    layout: Option<Layout>,
    desktop: bool,
    items: Vec<Mote>,
    pops: Vec<Pop>,
    elapsed: f32,
    stars: Vec<(f32, f32)>,
    edges: [Vec<[(f32, f32); 2]>; 3],
    fish: School,
}

impl Field {
    fn populate(&mut self, layout: Layout, f: f32) {
        if self.layout == Some(layout) {
            return;
        }
        self.layout = Some(layout);
        self.items.clear();
        self.pops.clear();
        let Layout {
            theme,
            w,
            h,
            animated,
            season,
            snow,
            dry,
            sunny,
        } = layout;
        let area = if self.desktop {
            (w * h / 1_000_000.).min(3.5)
        } else {
            (w * h / (1_000_000. * f * f)).clamp(0.35, 2.0)
        };
        let mut add = |(kind, density, low, high, speed): Spec| {
            let count = (area * density).round().max(1.) as u32;
            for i in 0..count {
                let seed = kind as u32 * 9919 + i * 13;
                self.items.push(Mote {
                    kind,
                    seed: noise(seed),
                    x: noise(seed + 1) * w,
                    y: noise(seed + 2) * h,
                    size: (low + (high - low) * noise(seed + 3)) * f,
                    alpha: 0.51 + 0.44 * noise(seed + 4),
                    speed: speed * (0.72 + 0.58 * noise(seed + 5)) * f,
                    turn: 0.5 + 1.2 * noise(seed + 6),
                });
            }
        };
        if animated {
            for &spec in mix(theme) {
                // The forecast replaces seasonal particles rather than doubling them.
                if season.is_some() && matches!(spec.0, Petal | Blossom | Leaf | Snow | Flake) {
                    continue;
                }
                add(spec);
            }
        }
        if self.desktop {
            return;
        }
        match season {
            Some(0) => add((Petal, 21., 8., 16., 27.)),
            Some(1) if sunny => add((Light, 17., 2., 4., -3.)),
            Some(2) => add((Leaf, 14., 10., 19., 31.)),
            Some(3) if dry => add((Spark, 15., 2., 5., 1.)),
            _ => {}
        }
        if snow > 0.01 {
            add((Snow, 120. * snow, 1.8, 5.7, 53.));
            add((Flake, 13. * snow, 7., 15., 36.));
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn paint(
        &mut self,
        theme: Theme,
        air: Air,
        playback: Playback,
        bounds: Bounds,
        dt: f32,
        window: &mut Window,
    ) {
        let animated = playback.effects;
        let (x, y, w, h) = geometry(bounds);
        self.desktop = matches!(window, Window::Gpu(..));
        let fit = (w / 1280.).min(h / 810.);
        let f = if self.desktop { 1. } else { fit.clamp(0.45, 1.) };
        let layout = Layout {
            theme,
            w,
            h,
            animated,
            season: air.enabled.then_some(air.season),
            snow: air.snow,
            dry: air.rain < 0.01 && air.snow < 0.01,
            sunny: air.gloom < 0.54,
        };
        self.populate(layout, f);
        self.elapsed += dt;
        let t = if animated { self.elapsed } else { 0. };
        let mouse = window.mouse_position();
        let pointer =
            (animated && playback.interactive && window.is_window_hovered() && bounds.contains(&mouse))
                .then(|| (f32::from(mouse.x) - x, f32::from(mouse.y) - y));
        match theme {
            Abyss => {
                if animated {
                    self.fish.paint(window, bounds, f, dt, pointer);
                }
                details::rays(window, bounds, t, f);
            }
            Winter if animated => details::aurora(window, bounds, t, f, playback.busy),
            Xiaoke if animated => details::night(window, bounds, t, f, pointer),
            _ => {}
        }
        air.foreground(
            window,
            bounds,
            t,
            if self.desktop { fit.clamp(0.47, 1.8) } else { f },
            animated,
        );
        self.stars.clear();
        for p in &mut self.items {
            if animated {
                let speed = if playback.busy { 1.28 } else { 1. };
                p.advance(layout, dt * speed, t, f, air.wind, pointer, &mut self.pops);
            }
            if p.kind == Gold {
                self.stars.push((x + p.x, y + p.y));
            }
        }
        if animated && theme == Xiaoke {
            if let Some((u, v)) = pointer {
                self.stars.push((x + u, y + v));
            }
            links(window, &self.stars, &mut self.edges, t, f);
        }
        for p in &self.items {
            p.draw(window, x, y, t, theme, air);
        }
        self.pops.retain_mut(|pop| {
            pop.age += dt;
            ring(
                window,
                x + pop.x,
                y + pop.y,
                pop.size * (0.5 + pop.age),
                1.5 * f,
                tint(0xffffff, 1. - 3. * pop.age),
            );
            pop.age < 0.34
        });
    }
}

impl Mote {
    #[allow(clippy::too_many_arguments)]
    fn advance(
        &mut self,
        layout: Layout,
        dt: f32,
        t: f32,
        f: f32,
        wind: f32,
        pointer: Option<(f32, f32)>,
        pops: &mut Vec<Pop>,
    ) {
        let sway = if self.kind == Butterfly { 32. } else { 10. };
        let dx = (t * 0.8 + self.seed * TAU).sin() * sway + 2. - wind * (14. + self.seed * 40.);
        let pad = 28. * f;
        self.x = (self.x + dt * dx * f + pad).rem_euclid(layout.w + 2. * pad) - pad;
        self.y = (self.y + dt * self.speed + pad).rem_euclid(layout.h + 2. * pad) - pad;
        let Some((x, y)) = pointer else {
            return;
        };
        let (dx, dy) = (self.x - x, self.y - y);
        let d = dx * dx + dy * dy;
        if self.kind == Bubble && d < self.size * self.size * 0.35 {
            pops.push(Pop {
                x: self.x,
                y: self.y,
                size: self.size,
                age: 0.,
            });
            self.y = layout.h + 24. * f;
            self.x = (t * 0.37 + self.seed * 9.81).fract() * layout.w;
        } else if d < (86. * f).powi(2) {
            let k = (1. - d / (86. * f).powi(2)) * dt * if layout.theme == Xiaoke { -0.48 } else { 2.1 };
            self.x += dx * k;
            self.y += dy * k;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw(&self, window: &mut Window, x: f32, y: f32, t: f32, theme: Theme, air: Air) {
        let (x, y) = (x + self.x, y + self.y);
        let phase = t * self.turn + self.seed * TAU;
        let tumble = matches!(self.kind, Petal | Leaf);
        let angle = if tumble || self.kind == Flake {
            phase
        } else {
            0.22 * phase.sin()
        };
        let squash = if tumble {
            0.18 + 0.82 * (phase * 0.85).cos().abs()
        } else {
            1.
        };
        let a = self.alpha * (0.88 + 0.12 * phase.sin());
        let s = self.size;
        let color = |set: &[u32]| set[(self.seed * set.len() as f32) as usize];
        let mut ink = |mask, hex, alpha, grow| {
            sprite(window, mask, x, y, s * grow, angle, squash, tint(hex, a * alpha))
        };
        match self.kind {
            Petal => {
                let c = if theme == Pink {
                    color(&[0xdc739f, 0xf5a1bd, 0xffebf2])
                } else {
                    color(&[0xffb7ca, 0xfbc6dc, 0xffe3ec])
                };
                ink(Shape::Petal, c, 1., 1.);
                ink(Shape::PetalShade, 0xec81a4, 0.54, 1.);
                ink(Shape::PetalShine, 0xffffff, 0.69, 1.);
            }
            Blossom => {
                ink(Shape::Blossom, 0xfcd5e1, 1., 1.);
                ink(Shape::BlossomHeart, 0xe55a8f, 1., 1.);
            }
            Leaf => {
                let gold = self.seed < 0.3;
                let c = if gold {
                    0xf8c02a
                } else if self.seed < 0.7 {
                    0xe32c24
                } else {
                    0xf47524
                };
                ink(if gold { Shape::Ginkgo } else { Shape::Maple }, c, 1., 1.);
                ink(
                    if gold {
                        Shape::GinkgoVeins
                    } else {
                        Shape::MapleVeins
                    },
                    0x922c1a,
                    0.48,
                    1.,
                );
            }
            Flake => ink(Shape::Snowflake, 0xffffff, 1., 1.),
            Bubble => {
                ink(Shape::BubbleFilm, 0xd8f6ff, 0.16, 1.);
                ink(Shape::BubbleIrisWarm, 0xf59cdb, 0.74, 1.);
                ink(Shape::BubbleIrisCool, 0x5fe8d1, 0.76, 1.);
                ink(Shape::Bubble, 0xf5fcff, 0.92, 1.);
                ink(Shape::BubbleShine, 0xffffff, 1., 1.);
            }
            Heart | Star => {
                let (body, shine, c) = if self.kind == Heart {
                    (Shape::Heart, Shape::HeartShine, color(&[0xf477a8, 0xd294ea]))
                } else {
                    (Shape::Star, Shape::StarShine, color(&[0xfacc62, 0x72ddbd]))
                };
                ink(body, 0xffffff, 1., 1.18);
                ink(body, c, 1., 1.);
                ink(shine, 0xffffff, 0.76, 1.);
            }
            Spark => {
                let c = match theme {
                    Xiaoke => 0xffdc99,
                    Post => color(&[0xfffefa, 0xf1ae3a, 0xea6a9a]),
                    _ => color(&[0xffffff, 0xffefb6, 0xccf5ff]),
                };
                ink(Shape::Sparkle, c, 1., 1.);
            }
            Butterfly => details::butterfly(window, (x, y), s, a, t + self.seed * TAU),
            Snow | Glint | Gold | Marine | Light => {
                let c = match self.kind {
                    Glint => color(&[0xf0f9ff, 0xe9f0ff]),
                    Light if air.dark => 0xedffb8,
                    Light => color(&[0xffdea3, 0xffeecc]),
                    Gold => color(&[0xffdb93, 0xffc781]),
                    Marine => color(&[0xa0fbef, 0xd0f9ff]),
                    _ => 0xffffff,
                };
                if matches!(self.kind, Light | Gold | Marine) {
                    glow(window, x, y, s * 0.92, s * 1.6, tint(c, a * 0.33));
                }
                disc(window, x, y, s * 0.42, tint(c, a));
            }
        }
    }
}

fn links(window: &mut Window, points: &[(f32, f32)], tiers: &mut [Vec<[(f32, f32); 2]>; 3], t: f32, f: f32) {
    for lines in tiers.iter_mut() {
        lines.clear();
    }
    let radius = (155. * f).powi(2);
    for (i, &(x, y)) in points.iter().enumerate() {
        for (j, &(u, v)) in points.iter().enumerate().skip(i + 1) {
            let d = (x - u).powi(2) + (y - v).powi(2);
            if d >= radius {
                continue;
            }
            let k = 1. - d / radius;
            tiers[((k * 3.) as usize).min(2)].push([(x, y), (u, v)]);
            if (i + j) % 3 == 0 {
                let p = (t * 0.46 + i as f32 * 0.17 + j as f32 * 0.58).fract();
                disc(
                    window,
                    x + (u - x) * p,
                    y + (v - y) * p,
                    1.3 * f,
                    tint(0xffeabc, k),
                );
            }
        }
    }
    for (tier, lines) in tiers.iter().enumerate() {
        if !lines.is_empty() {
            let alpha = [0.12, 0.24, 0.38][tier];
            strokes(
                window,
                lines.iter().map(|line| &line[..]),
                0.8 * f,
                tint(0xffd694, alpha),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preview(theme: Theme) -> Layout {
        Layout {
            theme,
            w: 1200.,
            h: 810.,
            animated: true,
            season: None,
            snow: 0.,
            dry: true,
            sunny: true,
        }
    }

    #[test]
    fn forecast_replaces_theme_snow_and_preserves_nonseasonal_details() {
        let mut field = Field::default();
        let storm = Layout {
            season: Some(3),
            snow: 0.81,
            dry: false,
            ..preview(Winter)
        };
        field.populate(storm, 1.);
        let n = field.items.len();
        assert!(field.items.iter().all(|m| matches!(m.kind, Snow | Flake)));
        field.populate(
            Layout {
                theme: Summer,
                ..storm
            },
            1.,
        );
        assert_eq!(
            n,
            field
                .items
                .iter()
                .filter(|p| matches!(p.kind, Snow | Flake))
                .count()
        );
        assert!(field.items.iter().any(|p| p.kind == Bubble));
        field.populate(
            Layout {
                theme: Summer,
                animated: false,
                ..storm
            },
            1.,
        );
        assert_eq!(n, field.items.len());
        field.populate(
            Layout {
                animated: false,
                ..preview(Spring)
            },
            1.,
        );
        assert!(field.items.is_empty());
    }

    #[test]
    fn touching_bubble_creates_one_ring_and_returns_it_below_the_frame() {
        let mut field = Field::default();
        let layout = preview(Summer);
        field.populate(layout, 1.);
        let bubble = field.items.iter_mut().find(|p| p.kind == Bubble).unwrap();
        let pointer = Some((bubble.x, bubble.y));
        bubble.advance(layout, 0.01, 2., 1., 0., pointer, &mut field.pops);
        assert!(bubble.y > layout.h);
        bubble.advance(layout, 0.01, 2.01, 1., 0., pointer, &mut field.pops);
        assert_eq!(field.pops.len(), 1);
        field.populate(
            Layout {
                animated: false,
                ..layout
            },
            1.,
        );
        assert!(field.pops.is_empty());
    }

    #[test]
    fn motion_stays_bounded_in_a_thumbnail_with_wind() {
        let mut field = Field::default();
        for theme in [
            Base, Pink, Paper, Terminal, Spring, Summer, Autumn, Winter, Frost, Kawaii, Xiaoke, Abyss, Post,
        ] {
            let layout = Layout {
                w: 300.,
                h: 175.,
                ..preview(theme)
            };
            let f = 0.45;
            field.populate(layout, f);
            assert!(!field.items.is_empty());
            for frame in 0..225 {
                for p in &mut field.items {
                    p.advance(layout, 0.1, frame as f32 / 10., f, 1., None, &mut field.pops);
                    assert!((-13.0..313.).contains(&p.x));
                    assert!((-13.0..188.).contains(&p.y));
                }
            }
        }
    }
}
