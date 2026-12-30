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
    exposure: f32,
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
            exposure: match time {
                "scene" => 0.,
                "day" => 0.12,
                _ if !(5.65..18.7).contains(&hour) => 0.40,
                _ => 0.27,
            },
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
        let pale = self.snow / (self.snow + self.rain + self.storm + 0.3 * self.cloud).max(0.001);
        let light = litepet_scenery::photo_light(self.hour, self.season, self.gloom, pale, self.storm);
        if self.exposure > 0. {
            for (i, pair) in light.sky.windows(2).enumerate() {
                wash(
                    window,
                    rect(x, y + h * i as f32 / 3., w, h / 3.),
                    180.,
                    tint(pair[0], self.exposure),
                    tint(pair[1], self.exposure),
                );
            }
        }
        if self.gloom > 0.01 {
            let [a, b, _] = light.shade;
            let mid = tint(b, self.gloom * 0.22);
            wash(
                window,
                rect(x, y, w, h * 0.5),
                180.,
                tint(a, self.gloom * 0.42),
                mid,
            );
            wash(
                window,
                rect(x, y + h * 0.5, w, h * 0.5),
                180.,
                mid,
                tint(light.horizon, self.gloom * 0.1),
            );
        }
        if self.cloud > 0.09 {
            let color = tint(light.shade[2], self.cloud * 0.18);
            for i in 0..4 {
                let cx = x + (0.12 + i as f32 * 0.27) * w;
                let cy = y + (0.08 + noise(i * 5 + 2) * 0.18) * h;
                if let Window::Gpu(frame, _) = window {
                    frame.radial(
                        [cx - w * 0.26, cy - h * 0.19, w * 0.52, h * 0.38],
                        litepet_scenery::canvas::color(color),
                    );
                } else {
                    glow(window, cx, cy, h * 0.115, h * 0.185, color);
                }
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
        if matches!(window, Window::Gpu(..)) {
            self.seasonal(window, w, h, t, f);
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
            let n = (count * (0.4 + 0.6 * self.rain)).ceil() as usize;
            for (i, line) in lines[..n].iter_mut().enumerate() {
                let k = (seed + i as u32) * 5;
                let u = (t * (speed + noise(k) * 0.43) + noise(k + 1)).fract();
                let length = length * (0.7 + 0.6 * noise(k + 3)) * f;
                let left = x + (noise(k + 2) * (w + 68. * f) - u * lean * h * 0.63).rem_euclid(w + 68. * f)
                    - 34. * f;
                let top = y + u * (h + 54. * f) - 44. * f;
                *line = [(left, top), (left - length * lean, top + length)];
            }
            let size = (width * f).max(0.52);
            let ink = tint(color, alpha * self.rain * 0.73);
            if let Window::Gpu(frame, _) = window {
                let col = litepet_scenery::canvas::color(ink);
                for &[a, b] in &lines[..n] {
                    frame.streak(a.into(), b.into(), size, col);
                }
            } else {
                strokes(window, lines[..n].iter().map(|line| line.as_slice()), size, ink);
            }
        }
    }

    // Use the same stable point field for all windows, independent of the refresh rate.
    fn seasonal(self, window: &mut Window, w: f32, h: f32, t: f32, f: f32) {
        use super::shapes::{Shape, sprite};
        use litepet_scenery::canvas::color;
        if matches!(self.season, 0 | 2) {
            let autumn = self.season == 2;
            let count = if autumn { 20. } else { 29. } * (1. - 0.78 * self.rain) * (1. - self.snow);
            let gust = 0.52 + 1.54 * self.wind;
            let palette = if autumn {
                [0xcc4225, 0xec7b2d, 0xffb32e, 0xe04d26]
            } else {
                [0xffb8d6, 0xffdae4, 0xff9fc0, 0xffe6ee]
            };
            for i in 0..count.ceil() as u32 {
                let k = (i + 40) * 5;
                let z = noise(k + 4);
                let phase = t * (1.05 + noise(k) * 0.76) + noise(k + 1) * TAU;
                let u = (t * (0.037 + noise(k + 3) * 0.045) * gust.sqrt() + noise(k + 1)).fract();
                let x = (noise(k + 2) * (w + 58.) + phase.sin() * 13. - u * (130. + 108. * z) * gust)
                    .rem_euclid(w + 58.)
                    - 29.;
                let y = u * (h + 54.) - 27.;
                let size = if autumn { 14.4 } else { 9.8 } * f * (0.64 + 0.72 * z);
                sprite(
                    window,
                    if autumn { Shape::Maple } else { Shape::Petal },
                    x,
                    y,
                    size,
                    phase * 0.74,
                    0.24 + 0.76 * phase.cos().abs(),
                    tint(palette[i as usize % 4], 0.686),
                );
            }
        }
        let Window::Gpu(frame, _) = window else {
            return;
        };
        if self.season == 1 && self.gloom < 0.54 {
            for i in 0..19 {
                let k = (i + 20) * 5;
                let pulse = (0.48 + 0.52 * (t * (1.18 + noise(k + 4)) + i as f32).sin()).max(0.);
                let x = noise(k + 2) * w + (t * 0.29 + noise(k + 3) * 9.).sin() * 28. * f;
                let y = h * (0.64 + noise(k + 1) * 0.25) + (t * 0.42 + i as f32).cos() * 14. * f;
                let r = (0.94 + noise(k)) * f;
                if self.dark {
                    frame.radial(
                        [x - 9. * f, y - 9. * f, 18. * f, 18. * f],
                        color(tint(0xd6ff8a, pulse * 0.46)),
                    );
                }
                frame.rect(
                    [x - r, y - r, r * 2., r * 2.],
                    color(tint(if self.dark { 0xedffb8 } else { 0xfffbcd }, pulse * 0.59)),
                    r,
                    0.,
                    0.,
                );
            }
        }
        if self.season == 3 && self.snow < 0.01 && self.rain < 0.01 {
            for i in 0..18 {
                let k = (i + 55) * 5;
                let alpha = (0.15 + 0.52 * (t * (0.64 + noise(k + 2)) + i as f32).sin().powi(4)) * 0.73;
                let x = (noise(k) * w - t * (2. + self.wind * 6.)).rem_euclid(w);
                let y = noise(k + 1) * h + 5. * (t * 0.49 + i as f32).sin();
                let col = color(tint(if self.dark { 0xbff1ff } else { 0xfffef8 }, alpha));
                frame.rect([x, y, (1.3 + noise(k + 3) * 2.) * f, 1.2 * f], col, 0., 0., 0.);
                frame.rect([x + 1.2 * f, y - 0.85 * f, 0.85 * f, 3. * f], col, 0., 0., 0.);
            }
        }
        if self.snow > 0.01 {
            for i in 0..((0.36 + 0.64 * self.snow) * 190.) as u32 {
                let k = i * 5;
                let group = (i % 3) as f32;
                let near = (group + noise(k)) / 3.;
                let y = (t * (0.038 + 0.072 * near) + noise(k + 1)).fract() * (h + 16.) - 8.;
                let blow = t * (7. + 63. * self.wind) * (0.34 + near);
                let dx = (t * (0.67 + noise(k + 3)) + noise(k + 4) * 29.).sin() * (6. + 13. * near) * f;
                let x = (noise(k + 2) * (w + 36.) + dx - blow).rem_euclid(w + 36.) - 18.;
                let r = (f * (0.95 + 2.1 * near)).max(0.68);
                frame.rect(
                    [x - r, y - r, 2. * r, 2. * r],
                    color(tint(0xf8fcff, (0.5 + 0.18 * group) * self.snow * 0.73)),
                    r,
                    0.,
                    0.,
                );
            }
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
