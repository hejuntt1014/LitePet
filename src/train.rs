//! A scene bundle is sent to the WebView once, separately from its HTML and
//! live state. Keep the compressed, unmodified artwork in the executable.
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{Datelike, Local};
use serde_json::{Map, Value, json};

type Art = &'static [u8];

macro_rules! art {
    ($line:literal, $name:literal) => {
        include_bytes!(concat!("../assets/train/", $line, "/", $name, ".webp")) as Art
    };
}

macro_rules! collection {
    ($line:literal, $($name:literal),+ $(,)?) => {
        [$(($name,art!($line,$name))),+]
    };
}

const SEA: &[(&str, Art)] = &collection!(
    "sea", "bank0", "bank1", "puffy0", "puffy1", "puffy2", "islet0", "islet1", "station0", "station1",
    "station2", "pole", "track", "train", "puff",
);
const DISTANT: [(&str, Art); 3] = collection!("sea", "islet2", "islet3", "islet4");
const SKY: &[(&str, Art)] = &collection!(
    "star", "sky", "sea", "bank", "whale", "moon", "sleeper", "signal", "star", "trim", "dream",
);
const COATS: [(&str, Art); 4] =
    collection!("sea", "koko-spring", "koko-summer", "koko-autumn", "koko-winter");
const TRIM: [(&str, Art); 4] = collection!("sea", "trim-spring", "trim-summer", "trim-autumn", "trim-winter");
const STATIONS: [(&str, Art); 3] = collection!("star", "station0", "station1", "station2");
const ISLES: [(&str, Art); 6] = collection!("star", "isle0", "isle1", "isle2", "isle3", "isle4", "isle5");
const TRAVELLERS: [(&str, Art); 6] =
    collection!("star", "comet", "planet", "crane", "lantern", "jelly", "sleigh");

pub fn assets(theme: &str) -> Value {
    bundle(theme, Local::now().ordinal() as usize)
}

pub fn seasonal_assets(theme: &str, season: &str) -> Value {
    let day = Local::now().ordinal() as usize;
    let index = match season {
        "spring" => 0,
        "summer" => 1,
        "autumn" => 2,
        "winter" => 3,
        _ => return assets(theme),
    };
    bundle_season(theme, day, index)
}

fn bundle(theme: &str, day: usize) -> Value {
    let season = match day {
        62..152 => 0,
        152..258 => 1,
        258..338 => 2,
        _ => 3,
    };
    bundle_season(theme, day, season)
}

fn bundle_season(theme: &str, day: usize, season: usize) -> Value {
    let station = day % 3;
    let mut images = Map::new();
    let mut add = |key: &str, art: Art| {
        let mut uri = String::with_capacity(23 + art.len().div_ceil(3) * 4);
        uri.push_str("data:image/webp;base64,");
        STANDARD.encode_string(art, &mut uri);
        images.insert(key.into(), Value::String(uri));
    };
    let guest = match day {
        354..=360 => 5,
        _ => (day / 2) % 5,
    };
    let isle = (day + day / 6) % ISLES.len();
    match theme {
        "sea-train" | "sea-train-night" => {
            for &(key, art) in SEA {
                add(key, art);
            }
            // The two near islands are permanent. The horizon rotates once per day.
            let (key, bytes) = DISTANT[day % DISTANT.len()];
            add(key, bytes);
            add(
                "tower",
                if day.is_multiple_of(2) {
                    art!("sea", "tower0")
                } else {
                    art!("sea", "tower1")
                },
            );
            add("koko", COATS[season].1);
            add("trim", TRIM[season].1);
            add("moon", art!("star", "moon"));
            if theme == "sea-train-night" {
                add("pendant", art!("sea", "lamp"));
                add("charm", art!("sea", "lantern"));
            } else {
                add("pendant", art!("sea", "chime"));
                add("charm", art!("sea", "doll"));
            }
        }
        "star-train" => {
            // A single full-size floating station is 270–330 kB. Send only
            // today's station, island and traveller, keeping IPC under 2 MB.
            for &(key, art) in SKY {
                add(key, art);
            }
            add("station", STATIONS[station].1);
            add("isle", ISLES[isle].1);
            add("guest", TRAVELLERS[guest].1);
            add("train", art!("star", "tram"));
            add("koko", art!("star", "koko-night"));
        }
        _ => return Value::Null,
    }
    let mut data = json!({
        "season":season, "station":station, "isle":isle,
        "guest":TRAVELLERS[guest].0, "day":day,
    });
    data["images"] = Value::Object(images);
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_webview_only_receives_the_selected_line() {
        assert!(assets("default").is_null());
        for (id, day) in [("sea-train", 156), ("sea-train-night", 161), ("star-train", 64)] {
            let data = bundle(id, day);
            let images = data["images"].as_object().unwrap();
            assert!(images.contains_key("moon"));
            assert_eq!(images.contains_key("whale"), id == "star-train");
            assert_eq!(images.contains_key("track"), id != "star-train");
            assert!(serde_json::to_vec(&data).unwrap().len() < 2_000_000);
            let sheet = images["koko"]
                .as_str()
                .unwrap()
                .strip_prefix("data:image/webp;base64,")
                .unwrap();
            let pixels = STANDARD.decode(sheet).unwrap();
            let (w, h) =
                image::ImageReader::with_format(std::io::Cursor::new(pixels), image::ImageFormat::WebP)
                    .into_dimensions()
                    .unwrap();
            assert_eq!((w, h), (232 * 4, 292 * 4));
        }
    }

    #[test]
    fn every_coast_contains_exactly_the_islands_on_its_route() {
        for day in [1, 2, 3, 365, 366] {
            let art = bundle("sea-train", day);
            let images = art["images"].as_object().unwrap();
            for i in 0..5 {
                assert_eq!(
                    images.contains_key(&format!("islet{i}")),
                    i < 2 || i == 2 + day % 3
                );
            }
        }
    }

    #[test]
    fn the_star_scene_cannot_exceed_the_transport_budget() {
        let largest = |items: &[(&str, Art)]| items.iter().map(|(_, art)| art.len()).max().unwrap();
        let total = SKY.iter().map(|(_, art)| art.len()).sum::<usize>()
            + largest(&STATIONS)
            + largest(&ISLES)
            + largest(&TRAVELLERS)
            + art!("star", "tram").len()
            + art!("star", "koko-night").len();
        assert!(total.div_ceil(3) * 4 + 4096 < 2_000_000);
    }
}
