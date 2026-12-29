//! Local calendar, light and seasonal weather when the host supplies no overrides.

use chrono::{DateTime, Datelike, Local, Timelike};

use super::{
    sky::{mix, smooth},
    story::hash,
};

/// How much of each season there is; two share the days between them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Season {
    pub spring: f32,
    pub summer: f32,
    pub autumn: f32,
    pub winter: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Weather {
    pub cloud: f32,
    pub rain: f32,
    pub snow: f32,
    pub storm: f32,
    pub fog: f32,
    pub wind: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Feast {
    Christmas,
    /// Red lanterns, from the eve of the lunar new year to the fifteenth.
    Lanterns,
}

/// What it is like out at some moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Air {
    /// The hour of the light, as `sky` counts it: the sun comes up at 5.6
    /// and goes down at 18.6 whatever the season, and the small hours follow
    /// on past 24.
    pub hour: f32,
    pub season: Season,
    pub weather: Weather,
}

pub(crate) const RISE: f32 = 5.6;
pub(crate) const SET: f32 = 18.6;

impl Season {
    fn of(day: f32) -> Self {
        let within = |from: f32, to: f32| smooth(from - 9., from + 9., day) * smooth(to + 9., to - 9., day);
        let (spring, summer, autumn) = (within(62., 152.), within(152., 258.), within(258., 338.));
        Self {
            spring,
            summer,
            autumn,
            winter: (1. - spring - summer - autumn).clamp(0., 1.),
        }
    }

    pub fn towards(self, to: Self, t: f32) -> Self {
        Self {
            spring: mix(self.spring, to.spring, t),
            summer: mix(self.summer, to.summer, t),
            autumn: mix(self.autumn, to.autumn, t),
            winter: mix(self.winter, to.winter, t),
        }
    }

    pub fn apart(self, other: Self) -> f32 {
        (self.spring - other.spring)
            .abs()
            .max((self.summer - other.summer).abs())
            .max((self.autumn - other.autumn).abs())
            .max((self.winter - other.winter).abs())
    }
}

impl Weather {
    pub const STORM: Self = Self {
        cloud: 1.,
        rain: 1.,
        snow: 0.,
        storm: 1.,
        fog: 0.,
        wind: 0.8,
    };

    /// How much of the sky's own light is lost.
    pub fn gloom(self) -> f32 {
        self.rain
            .max(self.storm)
            .max(self.snow * 0.8)
            .max(self.cloud * 0.45)
            .max(self.fog * 0.4)
    }

    /// Whether what hides the sky is snow cloud, pale, or rain cloud.
    pub fn pale(self) -> f32 {
        let grey = self.rain + self.storm + 0.3 * self.cloud;
        let light = self.snow + self.fog * 0.7;
        light / (light + grey).max(0.001)
    }

    pub fn towards(self, to: Self, t: f32) -> Self {
        let near = |a: f32, b: f32| {
            let next = mix(a, b, t);
            if (b - next).abs() < 0.006 { b } else { next }
        };
        Self {
            cloud: near(self.cloud, to.cloud),
            rain: near(self.rain, to.rain),
            snow: near(self.snow, to.snow),
            storm: near(self.storm, to.storm),
            fog: near(self.fog, to.fog),
            wind: near(self.wind, to.wind),
        }
    }
}

/// Steady noise over time: `period` hours from one value to the next.
fn drift(hours: f64, period: f64, which: u64) -> f32 {
    let at = hours / period;
    let step = at.floor();
    let value = |n: f64| {
        (hash((n as i64 as u64).wrapping_mul(0x9e37).wrapping_add(which * 7919)) >> 40) as f32
            / (1u64 << 24) as f32
    };
    mix(value(step), value(step + 1.), smooth(0., 1., (at - step) as f32))
}

/// The hour of the light, from that of the clock and the length of the day.
fn hour_of_light(clock: f32, day: f32) -> f32 {
    let half = 6.1 + 1.2 * ((day - 80.) / 365.25 * std::f32::consts::TAU).sin();
    let (rise, set) = (12. - half, 12. + half);
    // Dawn and dusk last as long all year; noon and midnight stretch.
    let keys = [
        (set - 24., SET - 24.),
        (set - 21.4, 21.2 - 24.),
        (rise - 1.6, 28. - 24.),
        (rise, RISE),
        (rise + 2.2, 7.8),
        (set - 3., 15.6),
        (set, SET),
        (set + 2.6, 21.2),
        (rise + 22.4, 28.),
        (rise + 24., 24. + RISE),
    ];
    let next = keys
        .iter()
        .position(|(at, _)| *at > clock)
        .unwrap_or(keys.len() - 1)
        .max(1);
    let ((from, a), (to, b)) = (keys[next - 1], keys[next]);
    let hour = mix(a, b, (clock - from) / (to - from));
    if hour < RISE { hour + 24. } else { hour }
}

fn moment(when: Option<i64>) -> DateTime<Local> {
    when.and_then(|at| DateTime::from_timestamp(at, 0))
        .map_or_else(Local::now, |at| at.with_timezone(&Local))
}

impl Air {
    /// The air at a moment, or now.
    pub fn at(when: Option<i64>) -> Self {
        let at = moment(when);
        let day = at.ordinal() as f32;
        let clock = at.hour() as f32 + at.minute() as f32 / 60.;
        let season = Season::of(day);
        let hour = hour_of_light(clock, day);
        Self {
            hour,
            season,
            weather: weather(at.timestamp() as f64 / 3600., hour, season),
        }
    }

    pub fn feast(when: Option<i64>) -> Option<Feast> {
        /// The first day of the lunar year, as days into the year.
        const NEW_YEARS: [(i32, u32); 11] = [
            (2025, 29),
            (2026, 48),
            (2027, 37),
            (2028, 26),
            (2029, 44),
            (2030, 34),
            (2031, 23),
            (2032, 42),
            (2033, 31),
            (2034, 50),
            (2035, 39),
        ];
        let at = moment(when);
        if at.month() == 12 && (20..=26).contains(&at.day()) {
            return Some(Feast::Christmas);
        }
        let (_, first) = NEW_YEARS.iter().find(|(year, _)| *year == at.year())?;
        (first - 1..first + 15)
            .contains(&at.ordinal())
            .then_some(Feast::Lanterns)
    }

    /// Where the moon is in its month: 0 new, 0.5 full.
    pub fn moon(when: Option<i64>) -> f32 {
        const NEW_MOON: f64 = 947_182_440.;
        const MONTH: f64 = 29.530_588_853 * 86_400.;
        ((moment(when).timestamp() as f64 - NEW_MOON) / MONTH).rem_euclid(1.) as f32
    }

    /// How thick the snow lies.
    pub fn snow(&self) -> f32 {
        (smooth(0.3, 0.95, self.season.winter) * (0.62 + 0.38 * self.weather.snow))
            .max(self.weather.snow * 0.5)
    }

    pub fn is_dark(&self) -> bool {
        self.hour >= SET
    }

    /// The same air in the light, or in the dark, that the interface is
    /// dressed for.
    pub fn within(mut self, dark: bool) -> Self {
        self.hour = match (dark, self.is_dark()) {
            (false, false) | (true, true) => self.hour,
            (false, true) => {
                if self.hour < 24. {
                    SET - 0.1
                } else {
                    RISE
                }
            }
            // Always night, by choice: the daytime is spent watching it fall.
            (true, false) => SET + 0.1 + (self.hour - RISE) / (SET - RISE) * 2.2,
        };
        self
    }
}

fn weather(hours: f64, light: f32, season: Season) -> Weather {
    let wet = 0.62 * drift(hours, 19., 1) + 0.38 * drift(hours, 6.5, 2);
    let dry = 0.6 * season.spring + 0.62 * season.summer + 0.66 * season.autumn + 0.6 * season.winter;
    let falls = smooth(dry, dry + 0.1, wet);
    let cloud = smooth(dry - 0.17, dry - 0.02, wet);
    let cold = season.winter * smooth(0.3, 0.42, drift(hours, 37., 3));
    let afternoon = smooth(12.5, 14.5, light) * smooth(23., 20., light);
    let thunder = season.summer * mix(0.45, 1., afternoon) + season.spring * 0.4;
    let storm = falls * smooth(0.42, 0.6, thunder * (0.45 + 0.75 * drift(hours, 5., 4)));
    let early = smooth(27., 29., light) + smooth(9.4, 7.4, light);
    let damp = season.autumn + 0.8 * season.spring + 0.5 * season.winter;
    let fog = (early * damp * smooth(0.46, 0.66, drift(hours, 13., 5))).min(1.) * (1. - falls);
    let wind = smooth(0.52, 0.8, drift(hours, 8., 6) + 0.12 * season.autumn).max(storm * 0.8);
    Weather {
        cloud,
        rain: falls * (1. - cold),
        snow: falls * cold,
        storm,
        fog,
        wind,
    }
}
