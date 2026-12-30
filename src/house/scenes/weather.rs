//! Normalized desktop forecast. Lighting follows the local day without
//! maintaining a separate clock, network request or weather cache.
use super::{
    Bounds, Theme, Value,
    art::geometry,
    brush::{glow, rect, stroke, strokes},
    gpu::wash,
    tint,
};
use chrono::{Datelike, Local, Timelike};
use litepet_scenery::canvas::Canvas as Window;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Air {
    pub enabled: bool,
    pub season: usize,
    pub wind: f32,
    pub snow: f32,
    pub rain: f32,
    pub gloom: f32,
    pub dark: bool,
    cloud: f32,
    fog: f32,
    storm: f32,
    hour: f32,
    tint_time: bool,
    tint_season: bool,
}

impl Air {
    pub(super) fn from_config(value: &Value, theme: Theme) -> Self {
        let kind = value["kind"].as_str().unwrap_or("theme");
        let time = value["time"].as_str().unwrap_or("scene");
        let season = value["season"].as_str().unwrap_or("auto");
        if kind == "theme" && time == "scene" && season == "auto" {
            return Self::default();
        }
        let now = Local::now();
        let day = now.ordinal();
        let index = match season {
            "spring" => 0,
            "summer" => 1,
            "autumn" => 2,
            "winter" => 3,
            _ => match day {
                62..=151 => 0,
                152..=257 => 1,
                258..=337 => 2,
                _ => 3,
            },
        };
        let hour = match time {
            "clock" => daylight(day, now.hour() as f32 + now.minute() as f32 / 60.),
            "dawn" => 5.95,
            "day" => 12.,
            "sunset" => 18.15,
            "night" => 22.5,
            _ if matches!(theme, Theme::Xiaoke | Theme::Abyss) => 22.5,
            _ => 12.,
        };
        let defaults = match kind {
            "clear" => [0.15, 0.08, 0., 0., 0., 0.],
            "cloud" => [0.30, 0.68, 0., 0., 0., 0.],
            "rain" => [0.36, 0.87, 0.74, 0., 0., 0.],
            "storm" => [0.68, 1., 1., 0., 0., 0.9],
            "snow" => [0.22, 0.72, 0., 0.84, 0., 0.],
            "fog" => [0.09, 0.45, 0., 0., 0.78, 0.],
            _ => [0.; 6],
        };
        let fields = ["wind", "cloud", "rain", "snow", "fog", "storm"];
        let [wind, cloud, rain, snow, fog, storm] = std::array::from_fn(|i| {
            value[fields[i]]
                .as_f64()
                .map_or(defaults[i], |n| n.clamp(0., 1.) as f32)
        });
        let gloom = (rain * 0.89)
            .max(storm)
            .max(snow * 0.8)
            .max(cloud * 0.45)
            .max(fog * 0.55);
        let snow = if index == 3 && kind == "theme" { 0.34 } else { snow };
        Self {
            enabled: true,
            season: index,
            wind,
            snow,
            rain,
            gloom,
            dark: !(5.65..18.7).contains(&hour),
            cloud,
            fog,
            storm,
            hour,
            tint_time: time != "scene",
            tint_season: season != "auto",
        }
    }

    pub(super) fn paint(self, window: &mut Window, bounds: Bounds) {
        if !self.enabled {
            return;
        }
        let (x, y, w, h) = geometry(bounds);
        if self.tint_season {
            let color = [0xffc3db, 0x84dffd, 0xffba70, 0xb9dcff][self.season];
            wash(
                window,
                rect(x, y, w, h * 0.5),
                180.,
                tint(color, 0.11),
                tint(color, 0.035),
            );
            wash(
                window,
                rect(x, y + h * 0.5, w, h * 0.5),
                180.,
                tint(color, 0.035),
                tint(color, 0.11),
            );
        }
        if self.tint_time {
            let (top, mid, bottom, strength) = lighting(self.hour);
            wash(
                window,
                rect(x, y, w, h * 0.55),
                180.,
                tint(top, strength),
                tint(mid, strength),
            );
            wash(
                window,
                rect(x, y + h * 0.55, w, h * 0.45),
                180.,
                tint(mid, strength),
                tint(bottom, strength),
            );
        }
        let (shade, low) = if self.dark {
            (0x14224f, 0x5a8bb8)
        } else {
            (0x415789, 0xc9dcf2)
        };
        if self.gloom > 0.01 {
            wash(
                window,
                bounds,
                180.,
                tint(shade, self.gloom * 0.42),
                tint(low, self.gloom * 0.1),
            );
        }
        if self.cloud > 0.09 {
            for i in 0..4 {
                let cx = x + (0.12 + i as f32 * 0.27) * w;
                let cy = y + (0.08 + noise(i + 91) * 0.18) * h;
                glow(
                    window,
                    cx,
                    cy,
                    h * 0.115,
                    h * 0.185,
                    tint(shade, self.cloud * 0.18),
                );
            }
        }
        if self.fog > 0.025 {
            let color = if self.dark { 0xafc7e9 } else { 0xeff7ff };
            wash(
                window,
                rect(x, y, w, h * 0.63),
                180.,
                tint(color, 0.09 * self.fog),
                tint(color, 0.54 * self.fog),
            );
            wash(
                window,
                rect(x, y + h * 0.63, w, h * 0.28),
                180.,
                tint(color, 0.54 * self.fog),
                tint(color, 0.),
            );
        }
    }

    pub(super) fn foreground(self, window: &mut Window, bounds: Bounds, t: f32, f: f32, animated: bool) {
        if !self.enabled {
            return;
        }
        let (x, y, w, h) = geometry(bounds);
        if self.fog > 0.025 {
            let center = x + (0.5 + (t * 0.14).sin() * 0.31) * w;
            for i in -3..=3 {
                glow(
                    window,
                    center + i as f32 * w * 0.1,
                    y + h * 0.63,
                    h * 0.06,
                    h * 0.10,
                    tint(0xd8e9ff, self.fog * 0.09),
                );
            }
        }
        if animated && self.storm > 0.12 {
            self.lightning(window, bounds, t, f);
        }
        if self.rain <= 0.01 {
            return;
        }
        let lean = 0.08 + 0.4 * self.wind;
        let color = if self.dark { 0xcfddff } else { 0xf7fcff };
        // A single path per depth group. Fixed seeds keep the rain still when
        // effects are off, including when a control above the preview repaints.
        let mut lines = [[(0., 0.); 2]; 112];
        for (seed, count, width, alpha, speed, length) in [
            (0, 112., 0.73, 0.28, 1.01, 14.),
            (114, 72., 1.22, 0.47, 1.46, 28.),
        ] {
            let n = (count * (0.4 + 0.6 * self.rain)).round() as usize;
            for (i, line) in lines[..n].iter_mut().enumerate() {
                let k = (seed + i as u32) * 5;
                let u = (t * (speed + noise(k) * 0.43) + noise(k + 1)).fract();
                let length = length * (0.7 + 0.6 * noise(k + 3)) * f;
                let left = x + (noise(k + 2) * (w + 68. * f) - u * lean * h * 0.63).rem_euclid(w + 68. * f)
                    - 34. * f;
                let top = y + u * (h + 54. * f) - 44. * f;
                *line = [(left, top), (left - length * lean, top + length)];
            }
            strokes(
                window,
                lines[..n].iter().map(|line| line.as_slice()),
                (width * f).max(0.52),
                tint(color, alpha * self.rain * 0.73),
            );
        }
    }

    // One localized glow fading with the bolt, never a full-screen strobe.
    fn lightning(self, window: &mut Window, bounds: Bounds, t: f32, f: f32) {
        let (x, y, w, h) = geometry(bounds);
        let interval = (t / 13.).floor() as u32;
        let age = t % 13. - 1.8 - noise(interval + 361) * 6.;
        if !(0.0..1.35).contains(&age) {
            return;
        }
        let alpha = (age / 0.18).min((1.35 - age) / 1.17) * self.storm * 0.34;
        let seed = interval * 179;
        let left = x + (0.34 + 0.48 * noise(seed + 3)) * w;
        let points: [(f32, f32); 12] = std::array::from_fn(|i| {
            let u = i as f32 / 11.;
            (
                left + (noise(seed + i as u32) - 0.5) * 40. * f - u * 0.06 * w,
                y + (0.06 + u * 0.44) * h,
            )
        });
        glow(
            window,
            left,
            y + 0.16 * h,
            0.11 * h,
            0.2 * h,
            tint(0xcfeaff, alpha * 0.69),
        );
        stroke(window, &points, 1.55 * f, tint(0xe7f4ff, alpha));
    }
}

fn daylight(ordinal: u32, local: f32) -> f32 {
    let half = 6.1 + 1.2 * ((ordinal as f32 - 80.) / 365.25 * TAU).sin();
    let (rise, set) = (12. - half, 12. + half);
    let knots = [
        (0., 0.),
        (rise - 1.6, 4.),
        (rise, 5.6),
        (rise + 2.2, 7.8),
        (set - 3., 15.6),
        (set, 18.6),
        (set + 2.6, 21.2),
        (24., 24.),
    ];
    for pair in knots.windows(2) {
        let ((a, from), (b, to)) = (pair[0], pair[1]);
        if local <= b {
            return from + (to - from) * (local - a) / (b - a);
        }
    }
    24.
}

fn lighting(hour: f32) -> (u32, u32, u32, f32) {
    let night = (0x060b2a, 0x203c7c, 0x2c5292, 0.40);
    let morning = (0x5876c6, 0xd3c0e4, 0xffe2ba, 0.27);
    let day = (0x1b63c4, 0x86c8f3, 0xeafaf6, 0.12);
    let gold = (0x3a62bb, 0xd9a9c9, 0xffdba6, 0.24);
    let sunset = (0x34479c, 0xd48ab6, 0xffc18a, 0.27);
    let blue = (0x0b1242, 0x55479a, 0xe08c9a, 0.38);
    let keys = [
        (4., night),
        (5.95, morning),
        (7.8, day),
        (15.6, day),
        (17., gold),
        (18.15, sunset),
        (19.6, blue),
        (21.2, night),
    ];
    for pair in keys.windows(2) {
        let ((a, from), (b, to)) = (pair[0], pair[1]);
        if hour <= b {
            let u = ((hour - a) / (b - a)).clamp(0., 1.);
            let mix = |v: u32, w: u32| {
                let channel = |shift: u32| {
                    let n = ((v >> shift) & 255) as f32;
                    (n + (((w >> shift) & 255) as f32 - n) * u).round() as u32
                };
                (channel(16) << 16) | (channel(8) << 8) | channel(0)
            };
            return (
                mix(from.0, to.0),
                mix(from.1, to.1),
                mix(from.2, to.2),
                from.3 + (to.3 - from.3) * u,
            );
        }
    }
    night
}

pub(super) fn noise(n: u32) -> f32 {
    let h = (n.wrapping_add(119) ^ 0x9e3779b9).wrapping_mul(0x85ebca6b);
    let h = (h ^ (h >> 13)).wrapping_mul(0xc2b2ae35);
    ((h ^ (h >> 16)) >> 8) as f32 / 16_777_216.
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn theme_air_is_idle_but_explicit_forecast_is_sampled() {
        assert_eq!(Air::from_config(&Value::Null, Theme::Winter), Air::default());
        let snow = Air::from_config(&json!({"season":"winter","time":"night"}), Theme::Summer);
        assert!(snow.dark && snow.snow > 0. && snow.enabled);
        let rain = Air::from_config(
            &json!({"kind":"rain","rain":1.2,"wind":-4,"season":"winter"}),
            Theme::Winter,
        );
        assert_eq!((rain.rain, rain.wind, rain.snow), (1., 0., 0.));
    }

    #[test]
    fn clock_shift_gives_longer_summer_days() {
        assert!(daylight(172, 6.) > daylight(354, 6.));
        assert!(daylight(172, 18.) < daylight(354, 18.));
        for day in [1, 172, 354, 366] {
            assert!((1..=1440).all(|m| daylight(day, (m - 1) as f32 / 60.) < daylight(day, m as f32 / 60.)));
        }
    }
}
