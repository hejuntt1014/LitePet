//! The colours of the Milky Way, which has no day: the tram passes through
//! four parts of it as the clock goes round. Indigo at night, a green dawn
//! nebula, blue star fields at noon and a rose one in the evening.

use super::{
    almanac::{Air, RISE, SET, Weather},
    sky::{Color, Mood, blend, hex, mix, smooth},
};

/// How much of each part there is at an hour of light: night, dawn, noon and
/// evening.
pub(super) fn parts(hour: f32) -> [f32; 4] {
    // From one middle to the next, round the clock.
    const AT: [(f32, usize); 6] = [
        (0.5, 0),
        (RISE + 0.6, 1),
        (11.5, 2),
        (SET - 0.4, 3),
        (22., 0),
        (24.5, 0),
    ];
    let hour = hour.rem_euclid(24.);
    let hour = if hour < AT[0].0 { hour + 24. } else { hour };
    let next = AT
        .iter()
        .position(|(at, _)| *at > hour)
        .unwrap_or(AT.len() - 1)
        .max(1);
    let ((from, a), (to, b)) = (AT[next - 1], AT[next]);
    let t = smooth(0.12, 0.88, (hour - from) / (to - from));
    let mut out = [0.; 4];
    out[a] += 1. - t;
    out[b] += t;
    out
}

/// One value of four, in the proportions of the hour.
fn of<const N: usize>(parts: [f32; 4], four: [[f32; N]; 4]) -> [f32; N] {
    std::array::from_fn(|i| (0..4).map(|part| four[part][i] * parts[part]).sum())
}

/// What the hour does to the blues and violets of the painted pictures; what
/// is lit warmly stays as it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hue {
    /// Red out of red and blue, green out of green and blue, and blue.
    turn: [f32; 5],
    light: f32,
}

impl Hue {
    pub fn at(air: &Air) -> Self {
        let parts = parts(air.hour);
        let mut turn = of(
            parts,
            [
                [1., 0., 1., 0., 1.],
                [0.72, 0.01, 1., 0.27, 0.95],
                [0.66, 0.06, 1.02, 0.21, 1.12],
                [1.1, 0.24, 0.9, 0., 0.9],
            ],
        );
        // A bad night turns it a stormy crimson.
        let Weather { storm, fog, .. } = air.weather;
        turn = std::array::from_fn(|i| mix(turn[i], [1.05, 0.3, 0.72, 0., 0.74][i], storm * 0.85));
        Self {
            turn,
            light: mix(1., 0.8, storm) * mix(1., 1.08, fog),
        }
    }

    pub fn on(&self, c: Color, much: f32) -> Color {
        let cool = smooth(0., 0.24, c[2] - c[0]) * much;
        let [r, br, g, bg, b] = self.turn;
        let turned = [c[0] * r + c[2] * br, c[1] * g + c[2] * bg, c[2] * b];
        blend(c, turned, cool).map(|v| v * mix(1., self.light, much))
    }

    pub fn apart(&self, other: &Self) -> f32 {
        self.turn
            .iter()
            .zip(other.turn)
            .map(|(a, b)| (a - b).abs())
            .fold((self.light - other.light).abs(), f32::max)
    }
}

impl Mood {
    /// The light out there, for everything that is not a painted picture.
    pub fn starlit(air: &Air) -> Self {
        let hue = Hue::at(air);
        let c = |c: u32| hue.on(hex(c), 1.);
        Self {
            sky: [
                (0., c(0x0b0d40)),
                (0.34, c(0x11145c)),
                (0.6, c(0x23257f)),
                (0.8, c(0x4b3fae)),
                (0.93, c(0x9a62cf)),
                (1., c(0xe79ac6)),
            ],
            shade: [c(0x2f2f8c), c(0x5f50bd), c(0xa57fe0)],
            high: c(0xe7c6f4),
            low: hex(0xffc3ac),
            by_high: 0.5,
            by_low: 0.85,
            deep: c(0x23257f),
            near: c(0x6a55c0),
            lit: [1., 0.98, 1.],
            dim: [0.94, 0.92, 1.],
            lamps: 1.,
            stars: 1.,
        }
    }
}
