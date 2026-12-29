//! Translate WMO observations and manual presets to the scene's unit weights.
use super::{Current, Options};
use serde::Serialize;

#[derive(Default, Serialize, Debug)]
pub(super) struct Atmosphere<'a> {
    pub season: &'a str,
    pub time: &'a str,
    pub kind: &'a str,
    pub wind: f64,
    pub cloud: f64,
    pub rain: f64,
    pub snow: f64,
    pub fog: f64,
    pub storm: f64,
}

// Label, scene kind, and the intensity of that kind's main effect.
pub(super) fn condition(code: u8) -> Option<(&'static str, &'static str, f64)> {
    Some(match code {
        0 => ("晴", "clear", 0.08),
        1 => ("晴间多云", "clear", 0.2),
        2 => ("多云", "cloud", 0.5),
        3 => ("阴", "cloud", 1.0),
        45 => ("雾", "fog", 0.6),
        48 => ("雾凇", "fog", 0.8),
        51 => ("毛毛雨", "rain", 0.22),
        53 => ("毛毛雨", "rain", 0.3),
        55 => ("细雨", "rain", 0.4),
        56 => ("冻毛毛雨", "rain", 0.3),
        57 => ("冻毛毛雨", "rain", 0.5),
        61 => ("小雨", "rain", 0.5),
        63 => ("中雨", "rain", 0.7),
        65 => ("大雨", "rain", 0.95),
        66 => ("冻雨", "rain", 0.5),
        67 => ("强冻雨", "rain", 0.85),
        71 => ("小雪", "snow", 0.42),
        73 => ("中雪", "snow", 0.68),
        75 => ("大雪", "snow", 0.95),
        77 => ("雪粒", "snow", 0.5),
        80 => ("阵雨", "rain", 0.5),
        81 => ("阵雨", "rain", 0.7),
        82 => ("强阵雨", "rain", 0.95),
        85 => ("阵雪", "snow", 0.55),
        86 => ("强阵雪", "snow", 0.9),
        95 => ("雷雨", "storm", 0.85),
        96 => ("雷雨伴冰雹", "storm", 0.93),
        97 => ("强雷雨", "storm", 1.0),
        99 => ("强雷雨伴冰雹", "storm", 1.0),
        _ => return None,
    })
}

// Match the wardrobe and trim boundaries in train::bundle. The train is
// also built by the offline scene-test fixture without the HTTP client.
fn calendar(opts: &Options, day: u32) -> &str {
    // The unmodified scene is the only preset that bypasses all seasonal overlays.
    if opts.season != "auto" || (opts.mode == "theme" && opts.time == "scene") {
        return &opts.season;
    }
    match day {
        62..152 => "spring",
        152..258 => "summer",
        258..338 => "autumn",
        _ => "winter",
    }
}

fn offline(hour: i64, season: &str) -> &'static str {
    // One stable choice for the whole hour, shared across monitors, previews
    // and relaunches. The offline mix follows the Sea Wall scene.
    let mut n = (hour as u32 ^ 0x9e37_79b9).wrapping_mul(0x85eb_ca6b);
    n = (n ^ (n >> 13)).wrapping_mul(0xc2b2_ae35);
    let value = f64::from(n ^ (n >> 16)) / 4_294_967_296.0;
    if value < 0.66 {
        "clear"
    } else if value < 0.86 {
        "cloud"
    } else if season == "winter" {
        "snow"
    } else {
        "rain"
    }
}

pub(super) fn resolve<'a>(
    opts: &'a Options,
    current: Option<&Current>,
    day: u32,
    hour: i64,
) -> Atmosphere<'a> {
    let season = calendar(opts, day);
    let mut sky = Atmosphere {
        season,
        time: &opts.time,
        ..Default::default()
    };
    if opts.mode == "live"
        && let Some(data) = current
        && let Some((_, kind, power)) = condition(data.code)
    {
        sky.kind = kind;
        sky.wind = (0.1 + data.wind_speed / 45.).clamp(0., 1.);
        let cover = (data.cloud_cover / 100.).clamp(0., 1.);
        sky.cloud = match kind {
            "clear" | "cloud" => (power + cover) / 2.,
            "fog" => cover.max(0.7),
            _ => cover.max(0.85),
        };
        match kind {
            "rain" => sky.rain = power,
            "snow" => sky.snow = power,
            "storm" => {
                sky.rain = 1.;
                sky.storm = power;
            }
            "fog" => sky.fog = power,
            _ => {}
        }
        return sky;
    }
    sky.kind = match opts.mode.as_str() {
        "auto" | "live" => offline(hour, season),
        "clear" | "cloud" | "rain" | "storm" | "snow" | "fog" => opts.mode.as_str(),
        _ => "theme",
    };
    (sky.cloud, sky.wind) = match sky.kind {
        "clear" => (0.12, 0.2),
        "cloud" => (0.55, 0.3),
        "rain" => {
            sky.rain = 0.7;
            (1., 0.25)
        }
        "storm" => {
            sky.rain = 1.;
            sky.storm = 1.;
            (1., 0.55)
        }
        "snow" => {
            sky.snow = 0.8;
            (0.7, 0.15)
        }
        "fog" => {
            sky.fog = 0.65;
            (0.7, 0.1)
        }
        _ => (0., 0.),
    };
    sky
}
