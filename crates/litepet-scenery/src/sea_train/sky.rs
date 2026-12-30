//! The light of each hour: what colours the sky, the clouds, the sea and
//! everything standing in it take.

use super::almanac::{Air, Season};

pub(crate) type Color = [f32; 3];

pub(crate) const fn hex(c: u32) -> Color {
    [
        ((c >> 16) & 255) as f32 / 255.,
        ((c >> 8) & 255) as f32 / 255.,
        (c & 255) as f32 / 255.,
    ]
}

pub(crate) fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub(crate) fn blend(a: Color, b: Color, t: f32) -> Color {
    std::array::from_fn(|i| mix(a[i], b[i], t))
}

pub(crate) fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Mood {
    /// The sky from its top (0) to the horizon (1).
    pub sky: [(f32, Color); 6],
    /// The shadow side of clouds, deepest first.
    pub shade: [Color; 3],
    /// What a high sun and a low one paint on clouds, and how strongly.
    pub high: Color,
    pub low: Color,
    pub by_high: f32,
    pub by_low: f32,
    /// The sea's own colour, far out and close by.
    pub deep: Color,
    pub near: Color,
    /// What light and shadow do to things' own colours.
    pub lit: Color,
    pub dim: Color,
    pub lamps: f32,
    pub stars: f32,
}

const fn sky(at: [f32; 4], c: [u32; 6]) -> [(f32, Color); 6] {
    [
        (0., hex(c[0])),
        (at[0], hex(c[1])),
        (at[1], hex(c[2])),
        (at[2], hex(c[3])),
        (at[3], hex(c[4])),
        (1., hex(c[5])),
    ]
}

const fn shade(c: [u32; 3]) -> [Color; 3] {
    [hex(c[0]), hex(c[1]), hex(c[2])]
}

const DAWN: Mood = Mood {
    sky: sky(
        [0.3, 0.55, 0.76, 0.9],
        [0x5876c6, 0x8caae4, 0xd3c0e4, 0xffcdbc, 0xffe2ba, 0xfff4d6],
    ),
    shade: shade([0x7f88c8, 0xb0a8d8, 0xe2c6dc]),
    high: hex(0xffe8d8),
    low: hex(0xffd2a0),
    by_high: 0.55,
    by_low: 0.95,
    deep: hex(0x7ba0d2),
    near: hex(0xeccfca),
    lit: [1.05, 0.95, 0.88],
    dim: [0.84, 0.82, 1.],
    lamps: 0.4,
    stars: 0.,
};
const DAY: Mood = Mood {
    sky: sky(
        [0.3, 0.62, 0.78, 0.9],
        [0x1b63c4, 0x3d90e2, 0x86c8f3, 0xaedff6, 0xcdeff8, 0xeafaf6],
    ),
    shade: shade([0x7ba4dc, 0xa9caf0, 0xd6e9fb]),
    high: hex(0xfffdf7),
    low: hex(0xfff3dc),
    by_high: 1.,
    by_low: 0.25,
    deep: hex(0x2f9fc6),
    near: hex(0x8fe3df),
    lit: [1.; 3],
    dim: [1.; 3],
    lamps: 0.,
    stars: 0.,
};
const GOLD: Mood = Mood {
    sky: sky(
        [0.3, 0.55, 0.76, 0.9],
        [0x3a62bb, 0x7b95dc, 0xd9a9c9, 0xffc39a, 0xffdba6, 0xffedb8],
    ),
    shade: shade([0x7470b6, 0xa98fc8, 0xdcafca]),
    high: hex(0xffdcbb),
    low: hex(0xffc680),
    by_high: 0.5,
    by_low: 1.,
    deep: hex(0x7f7fc0),
    near: hex(0xf3b9a8),
    lit: [1.08, 0.9, 0.78],
    dim: [0.8, 0.74, 0.98],
    lamps: 0.55,
    stars: 0.,
};
const SUNSET: Mood = Mood {
    sky: sky(
        [0.3, 0.55, 0.76, 0.9],
        [0x34479c, 0x7a72c0, 0xd48ab6, 0xff9b8b, 0xffc18a, 0xffe2a6],
    ),
    shade: shade([0x5c55a2, 0x8f74b8, 0xc98fbc]),
    high: hex(0xf0b0b6),
    low: hex(0xffb57c),
    by_high: 0.42,
    by_low: 1.,
    deep: hex(0x6660ae),
    near: hex(0xe39aa2),
    lit: [1.06, 0.8, 0.74],
    dim: [0.66, 0.6, 0.92],
    lamps: 0.8,
    stars: 0.1,
};
const DUSK: Mood = Mood {
    sky: sky(
        [0.3, 0.56, 0.78, 0.92],
        [0x14194f, 0x3a3589, 0x9a4f9c, 0xf47f83, 0xffb27c, 0xffdc9a],
    ),
    shade: shade([0x35316f, 0x5e4792, 0x9565a8]),
    high: hex(0xc67fb2),
    low: hex(0xffa27a),
    by_high: 0.3,
    by_low: 1.,
    deep: hex(0x37357f),
    near: hex(0xb5659a),
    lit: [0.95, 0.68, 0.74],
    dim: [0.5, 0.44, 0.8],
    lamps: 1.,
    stars: 0.65,
};
const BLUE: Mood = Mood {
    sky: sky(
        [0.3, 0.56, 0.78, 0.92],
        [0x0b1242, 0x232c78, 0x55479a, 0xa65f9f, 0xe08c9a, 0xffc3a0],
    ),
    shade: shade([0x232a62, 0x40407f, 0x6a5698]),
    high: hex(0x9a86c4),
    low: hex(0xe88f92),
    by_high: 0.42,
    by_low: 0.8,
    deep: hex(0x1f2766),
    near: hex(0x6a568f),
    lit: [0.72, 0.64, 0.86],
    dim: [0.36, 0.38, 0.72],
    lamps: 1.,
    stars: 0.9,
};
const NIGHT: Mood = Mood {
    sky: sky(
        [0.4, 0.62, 0.78, 0.9],
        [0x060b2a, 0x122058, 0x203c7c, 0x2c5292, 0x3f6ea6, 0x5a8bb8],
    ),
    shade: shade([0x14224f, 0x24407a, 0x3b5f9c]),
    high: hex(0xa3c8f0),
    low: hex(0x6f94cf),
    by_high: 0.55,
    by_low: 0.3,
    deep: hex(0x0d1c4c),
    near: hex(0x1f4a80),
    lit: [0.5, 0.62, 0.92],
    dim: [0.26, 0.34, 0.66],
    lamps: 1.,
    stars: 1.,
};
const FIRST_LIGHT: Mood = Mood {
    sky: sky(
        [0.3, 0.56, 0.78, 0.92],
        [0x101a54, 0x2b3f90, 0x6866b8, 0xc18cbc, 0xf5b4a8, 0xffdab4],
    ),
    shade: shade([0x2f3a7c, 0x5a589c, 0x9478b4]),
    high: hex(0xc8a6d0),
    low: hex(0xffb394),
    by_high: 0.4,
    by_low: 0.9,
    deep: hex(0x2a3a80),
    near: hex(0x8d74a8),
    lit: [0.82, 0.72, 0.88],
    dim: [0.44, 0.46, 0.8],
    lamps: 0.9,
    stars: 0.55,
};

/// Bright hours, for dark text on light panels.
const BY_DAY: [(f32, Mood); 5] = [(5.6, DAWN), (7.8, DAY), (15.6, DAY), (17.2, GOLD), (18.5, SUNSET)];
/// Dark ones, counted on past midnight.
const BY_NIGHT: [(f32, Mood); 5] = [
    (18.6, DUSK),
    (19.8, BLUE),
    (21.2, NIGHT),
    (28., NIGHT),
    (29.4, FIRST_LIGHT),
];

/// Gradient stops for the wallpaper lighting pass. The sky and reflected
/// water share the train scene's colour keys but use the photo exposure curve.
pub struct PhotoLight {
    pub sky: [u32; 4],
    pub shade: [u32; 3],
    pub horizon: u32,
}
pub fn photo_light(hour: f32, season: usize, gloom: f32, snow: f32, storm: f32) -> PhotoLight {
    const KEYS: [(f32, Mood); 12] = [
        (0., NIGHT),
        (4., NIGHT),
        (5.22, FIRST_LIGHT),
        (5.95, DAWN),
        (7.8, DAY),
        (15.6, DAY),
        (17.2, GOLD),
        (18.15, SUNSET),
        (19.1, DUSK),
        (19.9, BLUE),
        (21.2, NIGHT),
        (24., NIGHT),
    ];
    let end = KEYS.partition_point(|(h, _)| *h <= hour).clamp(1, KEYS.len() - 1);
    let (t0, a) = &KEYS[end - 1];
    let (t1, b) = &KEYS[end];
    let light = a.towards(b, ((hour - t0) / (t1 - t0)).clamp(0., 1.));
    let grey = blend(
        blend([0.64, 0.73, 0.84], [0.89, 0.98, 1.12], snow),
        [0.72, 0.84, 1.24],
        light.stars,
    );
    let cloud = |c: Color, weight: f32| {
        let value = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
        let col = blend(c, grey.map(|v| v * value), gloom * mix(0.82, 1., snow));
        blend(
            col,
            [col[0] * 0.42, col[1] * 0.5, col[2] * 0.64],
            weight * storm * mix(1., 0.45, light.stars),
        )
    };
    let shade: [Color; 3] = std::array::from_fn(|i| cloud(light.shade[i], 1. - 0.2 * i as f32));
    let (high, low, amount) = [
        (0xbfd0f2, 0xffe3ea, 0.2),
        (0x58b8ff, 0xffffd8, 0.),
        (0x1673c4, 0xfff0d8, 0.2),
        (0x9fbbdc, 0xf2f3f8, 0.34),
    ][season.min(3)];
    let sky = [0., 0.32, 0.57, 0.77, 0.91, 1.];
    let stops: [Color; 6] = std::array::from_fn(|i| {
        let k = sky[i];
        let ambient = blend(
            light.sky[i].1,
            blend(hex(high), hex(low), k),
            amount * (1. - light.stars),
        );
        blend(cloud(ambient, 1. - k * 0.9), shade[1], gloom * mix(0.64, 0.2, k))
    });
    let reflection = blend(stops[1], stops[2], (0.37 - 0.32) / (0.57 - 0.32));
    let water = blend(
        reflection,
        blend(cloud(light.deep, 0.75), cloud(light.near, 0.37), 0.7),
        0.62,
    );
    let pack = |c: Color| {
        c.into_iter()
            .fold(0u32, |n, v| n << 8 | (v.clamp(0., 1.) * 255.).round() as u32)
    };
    PhotoLight {
        sky: [stops[0], stops[2], stops[4], water].map(pack),
        shade: shade.map(pack),
        horizon: pack(blend(stops[5], hex(0xf3f1dc), storm * 0.42 * (1. - light.stars))),
    }
}

impl Mood {
    pub fn at(air: &Air) -> Self {
        let hour = air.hour;
        let keys = if air.is_dark() { &BY_NIGHT } else { &BY_DAY };
        let next = keys
            .iter()
            .position(|(at, _)| *at > hour)
            .unwrap_or(keys.len() - 1)
            .max(1);
        let ((from, a), (to, b)) = (&keys[next - 1], &keys[next]);
        a.towards(b, ((hour - from) / (to - from)).clamp(0., 1.))
            .in_season(air.season)
            .overcast(air.weather.gloom(), air.weather.pale())
            .stormy(air.weather.storm)
    }

    /// Spring air is soft, summer's deep, autumn's high and clear with a
    /// warmer sun, winter's thin and pale.
    fn in_season(mut self, season: Season) -> Self {
        let day = 1. - self.stars;
        let sky = |c: Color, low: f32| {
            let c = blend(
                c,
                blend(hex(0xbfd0f2), hex(0xffe3ea), low),
                season.spring * 0.2 * day,
            );
            let c = blend(
                c,
                blend(hex(0x1673c4), hex(0xfff0d8), low),
                season.autumn * 0.2 * day,
            );
            blend(
                c,
                blend(hex(0x9fbbdc), hex(0xf2f3f8), low),
                season.winter * 0.34 * day,
            )
        };
        self.sky.iter_mut().for_each(|(at, c)| *c = sky(*c, *at));
        self.low = blend(self.low, hex(0xffc98a), season.autumn * 0.3 * day);
        self.by_low = mix(
            self.by_low,
            0.8,
            (season.autumn * 0.5 + season.winter * 0.4) * day,
        );
        self.deep = blend(self.deep, hex(0x5f94bd), season.winter * 0.45 * day);
        self.near = blend(self.near, hex(0xbfe0ea), season.winter * 0.45 * day);
        self.deep = blend(self.deep, hex(0x2b86b4), season.autumn * 0.3 * day);
        self
    }

    fn towards(&self, other: &Self, t: f32) -> Self {
        let m = |a, b| mix(a, b, t);
        let c = |a, b| blend(a, b, t);
        Self {
            sky: std::array::from_fn(|i| {
                (m(self.sky[i].0, other.sky[i].0), c(self.sky[i].1, other.sky[i].1))
            }),
            shade: std::array::from_fn(|i| c(self.shade[i], other.shade[i])),
            high: c(self.high, other.high),
            low: c(self.low, other.low),
            by_high: m(self.by_high, other.by_high),
            by_low: m(self.by_low, other.by_low),
            deep: c(self.deep, other.deep),
            near: c(self.near, other.near),
            lit: c(self.lit, other.lit),
            dim: c(self.dim, other.dim),
            lamps: m(self.lamps, other.lamps),
            stars: m(self.stars, other.stars),
        }
    }

    /// The same hour under rain cloud, or under snow cloud, which is pale.
    fn overcast(mut self, gloom: f32, pale: f32) -> Self {
        if gloom <= 0. {
            return self;
        }
        let night = self.stars;
        let grey = |c: Color| {
            let l = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
            let day = blend(
                [l * 0.64, l * 0.73, l * 0.84],
                [l * 0.89, l * 0.98, l * 1.12],
                pale,
            );
            blend(
                c,
                blend(day, [l * 0.72, l * 0.84, l * 1.24], night),
                gloom * mix(0.82, 1.14, pale),
            )
        };
        self.shade.iter_mut().for_each(|c| *c = grey(*c));
        // What shows between the clouds is more cloud.
        let lid = self.shade[1];
        self.sky
            .iter_mut()
            .for_each(|(at, c)| *c = blend(grey(*c), lid, gloom * mix(0.85, 0.3, *at)));
        for c in [&mut self.high, &mut self.low, &mut self.deep, &mut self.near] {
            *c = grey(*c);
        }
        let kept = mix(mix(0.8, 0.95, pale), 1., 1. - gloom);
        let even = self.lit[0] * 0.3 + self.lit[1] * 0.59 + self.lit[2] * 0.11;
        self.lit = blend(
            self.lit,
            [even * 0.95, even, even * 1.08],
            gloom * mix(0.55, 0.85, pale),
        )
        .map(|v| v * kept);
        self.dim = self.dim.map(|v| v * kept);
        self.lamps = self.lamps.max(gloom * 0.75);
        self.stars *= 1. - gloom;
        self
    }

    /// Under a thunderhead: heavy and blue-black overhead, with a strip of
    /// clear light left along the horizon.
    fn stormy(mut self, storm: f32) -> Self {
        if storm <= 0. {
            return self;
        }
        let day = 1. - self.stars;
        let heavy = |c: Color, much: f32| {
            blend(
                c,
                std::array::from_fn(|i| c[i] * [0.42, 0.5, 0.64][i]),
                much * storm * mix(0.4, 1., day),
            )
        };
        self.sky
            .iter_mut()
            .for_each(|(at, c)| *c = heavy(*c, 1. - *at * 0.9));
        for (index, c) in self.shade.iter_mut().enumerate() {
            *c = heavy(*c, [1., 0.85, 0.6][index]);
        }
        self.high = heavy(self.high, 0.42);
        self.low = heavy(self.low, 0.2);
        self.deep = heavy(self.deep, 0.7);
        self.near = heavy(self.near, 0.35);
        let gap = &mut self.sky[5].1;
        *gap = blend(*gap, hex(0xf3f1dc), 0.6 * storm * day);
        self.lamps = self.lamps.max(storm);
        self
    }

    pub fn sky_at(&self, t: f32) -> Color {
        ramp(&self.sky, t)
    }

    pub fn horizon(&self) -> Color {
        self.sky[5].1
    }
}

pub(crate) fn ramp(stops: &[(f32, Color)], t: f32) -> Color {
    let next = stops
        .iter()
        .position(|(at, _)| *at >= t)
        .unwrap_or(stops.len() - 1)
        .max(1);
    let ((from, a), (to, b)) = (stops[next - 1], stops[next]);
    blend(a, b, ((t - from) / (to - from).max(1e-4)).clamp(0., 1.))
}
