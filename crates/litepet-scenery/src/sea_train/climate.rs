//! Read the same resolved weather fields as the wallpaper and settings preview.
use super::almanac::{Air, Season, Weather};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Line {
    Sea,
    Night,
    Stars,
}
impl Line {
    pub(crate) fn from_theme(id: &str) -> Option<Self> {
        match id {
            "sea-train" => Some(Self::Sea),
            "sea-train-night" => Some(Self::Night),
            "star-train" => Some(Self::Stars),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Climate {
    line: Line,
    season: Option<Season>,
    weather: Option<Weather>,
    clock: bool,
    hour: Option<f32>,
}
impl Climate {
    pub(crate) fn from_value(line: Line, v: &Value) -> Self {
        let season = match v["season"].as_str() {
            Some("spring") => Some(Season {
                spring: 1.,
                ..Default::default()
            }),
            Some("summer") => Some(Season {
                summer: 1.,
                ..Default::default()
            }),
            Some("autumn") => Some(Season {
                autumn: 1.,
                ..Default::default()
            }),
            Some("winter") => Some(Season {
                winter: 1.,
                ..Default::default()
            }),
            _ => None,
        };
        let time = v["time"].as_str();
        let hour = match time {
            Some("dawn") => Some(6.1),
            Some("day") => Some(12.),
            Some("sunset") => Some(18.1),
            Some("night") => Some(23.),
            _ => None,
        };
        let weather = match v["kind"].as_str() {
            Some("clear") => Some(Weather {
                cloud: 0.12,
                wind: 0.2,
                ..Default::default()
            }),
            Some("cloud") => Some(Weather {
                cloud: 0.55,
                wind: 0.3,
                ..Default::default()
            }),
            Some("rain") => Some(Weather {
                cloud: 1.,
                rain: 0.7,
                wind: 0.25,
                ..Default::default()
            }),
            Some("fog") => Some(Weather {
                cloud: 0.7,
                fog: 0.65,
                wind: 0.1,
                ..Default::default()
            }),
            Some("snow") => Some(Weather {
                cloud: 0.7,
                snow: 0.8,
                wind: 0.15,
                ..Default::default()
            }),
            Some("storm") => Some(Weather::STORM),
            _ => None,
        }
        .map(|base| {
            let weight =
                |key: &str, default: f32| v[key].as_f64().map_or(default, |n| n.clamp(0., 1.) as f32);
            Weather {
                cloud: weight("cloud", base.cloud),
                rain: weight("rain", base.rain),
                wind: weight("wind", base.wind),
                storm: weight("storm", base.storm),
                snow: weight("snow", base.snow),
                fog: weight("fog", base.fog),
            }
        });
        Self {
            line,
            season,
            weather,
            clock: time == Some("clock"),
            hour,
        }
    }

    pub(super) fn apply(self, mut air: Air) -> Air {
        if let Some(season) = self.season {
            air.season = season;
        }
        if let Some(weather) = self.weather {
            air.weather = weather;
        }
        if let Some(hour) = self.hour {
            air.hour = hour;
        } else if !self.clock && self.line != Line::Stars {
            air = air.within(self.line == Line::Night);
        }
        air
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn explicit_light_and_observations_override_seasonal_weather() {
        let initial = Air {
            hour: 13.,
            ..Default::default()
        };
        let sky = Climate::from_value(
            Line::Night,
            &json!({"kind":"storm","time":"dawn","season":"summer","storm":0.85,"wind":2.}),
        )
        .apply(initial);
        assert_eq!(sky.hour, 6.1);
        assert_eq!(sky.season.summer, 1.);
        assert_eq!(sky.weather.storm, 0.85);
        assert_eq!(sky.weather.wind, 1.);
        assert!(
            Climate::from_value(Line::Night, &Value::Null)
                .apply(initial)
                .is_dark()
        );
        assert_eq!(
            Climate::from_value(
                Line::Night,
                &json!({"time":"clock","kind":"theme","season":"auto"})
            )
            .apply(initial),
            initial
        );
    }
}
