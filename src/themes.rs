//! Embedded Lite palettes and scene art. The menu only receives miniature
//! cards; the full-resolution picture is sent for the active theme alone.
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{Datelike, Local};
use serde_json::{Value, json};

type Colors = [u32; 14];
const KEYS: [&str; 14] = [
    "bg",
    "surface",
    "chrome",
    "line",
    "selection",
    "message",
    "accent",
    "primary",
    "ink",
    "muted",
    "link",
    "positive",
    "warning",
    "red",
];

enum Palette {
    Fixed(Colors),
    SeaDay,
    SeaNight,
}
enum Art {
    Plain,
    Picture(&'static [u8], &'static [u8]),
    Rail(&'static [u8]),
}
struct Theme {
    id: &'static str,
    name: &'static str,
    dark: bool,
    art: Art,
    colors: Palette,
}

macro_rules! wallpaper {
    ($name:literal) => {
        Art::Picture(
            include_bytes!(concat!("../assets/scenes/", $name, ".jpg")),
            include_bytes!(concat!("../assets/scenes/thumbs/", $name, ".jpg")),
        )
    };
}
use Art::{Plain, Rail};
use Palette::{Fixed, SeaDay, SeaNight};

// Ordered in the gallery. Fixed colors use the same order as KEYS.
#[rustfmt::skip]
const THEMES:[Theme;16]=[
    Theme { id:"default", name:"默认", dark:false, art:Plain, colors: Fixed([
        0xfdfdfd, 0xffffff, 0xf4f5f7, 0xe4e7ed, 0xe2e9f7, 0xf0f6fd, 0x185aff,
        0x185aff, 0x353b41, 0x707983, 0x185aff, 0x248365, 0x95611f, 0x9d3c32]) },
    Theme { id:"pink", name:"粉色", dark:false, art:Plain, colors: Fixed([
        0xfdf4f8, 0xfff8fb, 0xf5dee8, 0xe7bfce, 0xf3dce7, 0xf9e7f0, 0xc45c8c,
        0x9b3864, 0x513441, 0x795464, 0x9b3864, 0x248365, 0x95611f, 0x9d3c32]) },
    Theme { id:"paper", name:"纸黄", dark:false, art:Plain, colors: Fixed([
        0xfff8e7, 0xfffbef, 0xf0e2bd, 0xdfcda7, 0xf0e2bd, 0xf7ebca, 0x9f732d,
        0x80561e, 0x463724, 0x715b40, 0x80561e, 0x248365, 0x95611f, 0x9d3c32]) },
    Theme { id:"terminal", name:"蓝调时刻", dark:true, art:wallpaper!("blue-hour"), colors: Fixed([
        0x282c34, 0x303641, 0x262a31, 0x464d5a, 0x3b485a, 0x394354, 0x61afef,
        0x2f6ba0, 0xdcdfe4, 0xa8b3c5, 0x8ac9fa, 0x7ed6b6, 0xe4bd75, 0xf09d9a]) },
    Theme { id:"spring", name:"春樱", dark:false, art:wallpaper!("spring"), colors: Fixed([
        0xfdf3f6, 0xfff9fb, 0xf8e3ea, 0xedc6d3, 0xf9d9e4, 0xfde6ee, 0xe07a9b,
        0xc2557c, 0x4a3440, 0x86677a, 0xbf4f78, 0x3c8c66, 0xa8732a, 0xb8434f]) },
    Theme { id:"summer", name:"夏日", dark:false, art:wallpaper!("summer"), colors: Fixed([
        0xf1f9fd, 0xfafdff, 0xdcf0f9, 0xb6dbee, 0xcfe9f7, 0xe1f3fc, 0x2a9ed8,
        0x1a76b3, 0x163345, 0x52718a, 0x1872ad, 0x23866a, 0xae7710, 0xc2473f]) },
    Theme { id:"autumn", name:"金秋", dark:false, art:wallpaper!("autumn"), colors: Fixed([
        0xfbf1e4, 0xfff8ee, 0xf3dfc4, 0xe1c29b, 0xf3d9ba, 0xf8e4cb, 0xd06c28,
        0xa64e1b, 0x442e1d, 0x7c5f46, 0xa64e1b, 0x4d7d3a, 0xa8651a, 0xb33b2e]) },
    Theme { id:"winter", name:"冬夜", dark:true, art:wallpaper!("winter-poster-full"), colors: Fixed([
        0x5a608c, 0x5a5888, 0x3f4373, 0x8a84b6, 0x6c74ac, 0x726ca6, 0xb9d2ff,
        0x7d8ed6, 0xf6f4ff, 0xc4bedd, 0xcbdcff, 0x9be3c4, 0xf0cf8e, 0xffb3bd]) },
    Theme { id:"frost", name:"晴雪", dark:true, art:wallpaper!("winter-wink"), colors: Fixed([
        0x4a5f8f, 0x4b5c8c, 0x34466f, 0x7d92c2, 0x5c74ac, 0x627aae, 0xb9dcff,
        0x6f93d8, 0xf4f8ff, 0xbfcce6, 0xc6e0ff, 0x9be3c4, 0xf0cf8e, 0xffb3bd]) },
    Theme { id:"kawaii", name:"甜梦", dark:false, art:wallpaper!("kawaii"), colors: Fixed([
        0xfaf3ff, 0xfff9ff, 0xf0e2fb, 0xe0c6f2, 0xf6d7ef, 0xfde4f3, 0xee6aae,
        0xad58d4, 0x4a3358, 0x876c99, 0xa94fcf, 0x3c9a7c, 0xb47a1f, 0xd0486b]) },
    Theme { id:"xiaoke", name:"小克", dark:true, art:wallpaper!("xiaoke"), colors: Fixed([
        0x221f2e, 0x2b2739, 0x1c1a27, 0x4d4659, 0x3f3752, 0x383149, 0xe8a36b,
        0xc27449, 0xf4ede4, 0xbdb1bf, 0xf2bd8c, 0x9fd8b5, 0xf0cf8e, 0xff9e95]) },
    Theme { id:"abyss", name:"深海", dark:true, art:wallpaper!("abyss"), colors: Fixed([
        0x0d2a3b, 0x12344a, 0x0a2232, 0x2c5a70, 0x1d4a62, 0x174159, 0x5fe3d6,
        0x2a9db0, 0xe8fbff, 0xa3c7d3, 0x8beee6, 0x8ee6b8, 0xf2d38c, 0xff9fa6]) },
    Theme { id:"cloud-post", name:"云端邮局", dark:false, art:wallpaper!("cloud-post-dusk"), colors: Fixed([
        0xfff9f6, 0xfffcf9, 0xfff3f4, 0xd8c6db, 0xf3deef, 0xffefd8, 0xa04779,
        0x965381, 0x3f315a, 0x705c7c, 0x7750aa, 0x27766e, 0x905417, 0xbc394d]) },
    Theme { id:"sea-train", name:"海上电车", dark:false,
        art:Rail(include_bytes!("../assets/scenes/thumbs/card-day.jpg")), colors:SeaDay },
    Theme { id:"sea-train-night", name:"海上电车·夜航", dark:true,
        art:Rail(include_bytes!("../assets/scenes/thumbs/sea-night.jpg")), colors:SeaNight },
    Theme { id:"star-train", name:"星夜电车", dark:true,
        art:Rail(include_bytes!("../assets/scenes/thumbs/card-night.jpg")), colors:Fixed([
            0x0d1038, 0x1c1f58, 0x0a0c2e, 0x4d52a2, 0x36388e, 0x292d78, 0xffd584,
            0x6a5cdc, 0xf5f1ff, 0xc0c2ec, 0xa6d8ff, 0x8fe6c4, 0xffcf87, 0xffa0a8]) },
];

fn mix(a: u32, b: u32, t: u32) -> u32 {
    [16u32, 8, 0].into_iter().fold(0, |color, shift| {
        let channel = |c: u32| (c >> shift) & 255;
        color | ((channel(a) * (100 - t) + channel(b) * t + 50) / 100) << shift
    })
}

// Keep the two sea views in sync with the scenery's four outfits. Each
// uses its fixed place in the day, with the seasonal accents of Lite.
fn sea_palette(dark: bool, day: u32) -> Colors {
    let index = match day {
        62..=151 => 0,
        152..=257 => 1,
        258..=337 => 2,
        _ => 3,
    };
    let season = |four: [u32; 4]| four[index];
    if dark {
        return [
            0x101a3c,
            0x1a2552,
            0x0c1432,
            0x42508a,
            0x2c3b78,
            0x25326a,
            season([0xffb0c8, 0xffbe84, 0xffa768, 0xffc890]),
            season([0xb5587f, 0xb8607e, 0xb25f3a, 0x4a72c4]),
            0xf2eefc,
            0xbcc0e2,
            season([0xffc4dc, 0x9fd0ff, 0xffc894, 0xaad0ff]),
            0x8fd9b6,
            0xf1c47f,
            0xff9f95,
        ];
    }
    let hue = season([0xfbe3ec, 0xd9eff8, 0xf8e6cf, 0xe6eff9]);
    [
        mix(0xf6fafd, hue, 35),
        0xffffff,
        mix(0xe9f3fa, hue, 55),
        season([0xeecbd9, 0xbfdcea, 0xe6d3b8, 0xc9d9ea]),
        season([0xf8dce7, 0xd3ebf6, 0xf5e0c4, 0xdbe8f6]),
        season([0xfdf0f5, 0xeaf6fb, 0xfcf3e4, 0xeff5fb]),
        season([0xcf6590, 0x2a8fb8, 0xc56f2c, 0x3f7fc2]),
        season([0xb34c78, 0x1f7fa8, 0xa8581f, 0x2f69ab]),
        0x1f3247,
        0x4c6278,
        season([0xa83d6c, 0x1d6fae, 0x974a10, 0x2a62a6]),
        0x2c8463,
        0x99651c,
        0xc2463c,
    ]
}

impl Theme {
    fn info(&self) -> Value {
        let colors = match self.colors {
            Fixed(fixed) => fixed,
            SeaDay | SeaNight => sea_palette(self.dark, Local::now().ordinal()),
        };
        let mut palette = json!({});
        for (name, color) in KEYS.into_iter().zip(colors) {
            palette[name] = Value::String(format!("#{color:06x}"));
        }
        if self.id == "cloud-post" {
            palette["sidebar"] = json!("#fff7fb");
            palette["composer"] = json!("#fffbf7");
            palette["code"] = json!("#f3edf9");
        } else {
            palette["sidebar"] = palette["chrome"].clone();
            palette["composer"] = palette["surface"].clone();
            palette["code"] = palette["chrome"].clone();
        }
        json!({"id":self.id,"name":self.name,"dark":self.dark,
            "scene":!matches!(self.art,Plain),"palette":palette})
    }
}

fn jpeg(bytes: &[u8]) -> Value {
    Value::String(format!("data:image/jpeg;base64,{}", STANDARD.encode(bytes)))
}

pub fn is_dark(theme: &str) -> bool {
    THEMES.iter().any(|t| t.id == theme && t.dark)
}

pub fn valid(theme: &str) -> bool {
    THEMES.iter().any(|t| t.id == theme)
}

pub fn palette(theme: &str) -> Value {
    THEMES.iter().find(|t| t.id == theme).unwrap_or(&THEMES[1]).info()
}

pub fn assets(theme: &str) -> Value {
    for_season(theme, "auto")
}

pub fn for_season(theme: &str, season: &str) -> Value {
    let card = THEMES.iter().find(|t| t.id == theme).unwrap_or(&THEMES[1]);
    let mut payload = card.info();
    match card.art {
        Plain => {}
        Art::Picture(photo, _) => payload["image"] = jpeg(photo),
        Rail(_) => payload["train"] = crate::train::seasonal_assets(theme, season),
    }
    payload
}

pub fn desktop_previews() -> Value {
    let mut previews = previews();
    for card in previews.as_array_mut().unwrap() {
        let thumb: &[u8] = match card["id"].as_str() {
            Some("default") => include_bytes!("../assets/scenes/thumbs/desktop-default.jpg"),
            Some("pink") => include_bytes!("../assets/scenes/thumbs/desktop-pink.jpg"),
            Some("paper") => include_bytes!("../assets/scenes/thumbs/desktop-paper.jpg"),
            _ => continue,
        };
        card["thumb"] = jpeg(thumb);
    }
    previews
}
pub fn previews() -> Value {
    Value::Array(
        THEMES
            .iter()
            .map(|t| {
                let mut row = t.info();
                match t.art {
                    Plain => {}
                    Art::Picture(_, thumb) | Rail(thumb) => row["thumb"] = jpeg(thumb),
                }
                row
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    #[test]
    fn every_desktop_theme_has_a_small_preview_without_full_assets() {
        let cards = desktop_previews();
        let cards = cards.as_array().unwrap();
        assert_eq!(cards.len(), THEMES.len());
        for row in cards {
            assert!(row["image"].is_null() && row["train"].is_null());
            let encoded = row["thumb"]
                .as_str()
                .unwrap()
                .strip_prefix("data:image/jpeg;base64,")
                .unwrap();
            let image = image::load_from_memory(&STANDARD.decode(encoded).unwrap()).unwrap();
            assert!(image.width() <= 480 && image.height() <= 270, "{}", row["id"]);
        }
    }
    #[test]
    fn self_contained_gallery_only_sends_small_images() {
        let cards = previews();
        let mut ids = HashSet::new();
        for row in cards.as_array().unwrap() {
            let id = row["id"].as_str().unwrap();
            assert!(ids.insert(id) && valid(id));
            assert!(row["train"].is_null() && row["image"].is_null());
            assert!(
                KEYS.into_iter()
                    .all(|k| row["palette"][k].as_str().is_some_and(|c| c.len() == 7))
            );
            if let Some(url) = row["thumb"].as_str() {
                let bytes = STANDARD.decode(url.split_once(',').unwrap().1).unwrap();
                let image = image::load_from_memory(&bytes).unwrap();
                assert!(image.width() <= 480 && image.height() <= 270);
            }
        }
        assert!(!valid("../../private"));
        assert_eq!(assets("missing")["id"], "pink");
        assert_eq!(assets("pink")["palette"]["primary"], "#9b3864");
        assert_eq!(assets("cloud-post")["palette"]["composer"], "#fffbf7");
        assert_eq!(sea_palette(true, 338)[6], 0xffc890);
        assert_eq!(sea_palette(false, 152)[6], 0x2a8fb8);
    }
}
