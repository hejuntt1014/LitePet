//! Theme colors for an opaque shell and independently translucent panels.
use gpui::{Hsla, rgb};
use serde_json::Value;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Palette {
    pub(crate) bg: Hsla,
    pub(crate) surface: Hsla,
    pub(crate) chrome: Hsla,
    pub(crate) sidebar: Hsla,
    pub(crate) line: Hsla,
    pub(crate) selection: Hsla,
    pub(crate) message: Hsla,
    pub(crate) accent: Hsla,
    pub(crate) primary: Hsla,
    pub(crate) ink: Hsla,
    pub(crate) muted: Hsla,
    pub(crate) link: Hsla,
    pub(crate) positive: Hsla,
    pub(crate) warning: Hsla,
    pub(crate) red: Hsla,
    pub(crate) paper: Hsla,
    pub(crate) field: Hsla,
    pub(crate) on_primary: Hsla,
    pub(crate) dark: bool,
    pub(crate) scene: bool,
}

impl Default for Palette {
    fn default() -> Self {
        // Pink is a plain theme, so this never decodes scene artwork.
        Self::parse(&crate::themes::assets("pink"), 34).expect("built-in LitePet palette")
    }
}

impl Palette {
    pub(crate) fn from_assets(assets: &Value, transparency: u32) -> Self {
        Self::parse(assets, transparency).unwrap_or_default()
    }

    fn parse(assets: &Value, transparency: u32) -> Option<Self> {
        let colors = &assets["palette"];
        let color = |key: &str| -> Option<Hsla> {
            let hex = colors[key].as_str()?.strip_prefix('#')?;
            if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            Some(rgb(u32::from_str_radix(hex, 16).ok()?).into())
        };
        let scene = assets["scene"].as_bool().unwrap_or(false);
        let surface = color("surface")?;
        let primary = color("primary")?;
        let ink = color("ink")?;
        let muted = color("muted")?;
        let opacity = 1.0 - transparency.min(55) as f32 / 100.0;
        Some(Self {
            bg: color("bg")?,
            surface,
            chrome: color("chrome")?,
            sidebar: color("sidebar").or_else(|| color("chrome"))?,
            line: color("line")?,
            selection: color("selection")?,
            message: color("message")?,
            accent: color("accent")?,
            primary,
            ink,
            muted: if scene {
                muted.blend(ink.opacity(0.48))
            } else {
                muted
            },
            link: color("link")?,
            positive: color("positive")?,
            warning: color("warning")?,
            red: color("red")?,
            paper: if scene { surface.opacity(opacity) } else { surface },
            field: if scene { surface.opacity(0.79) } else { surface },
            on_primary: foreground(primary),
            dark: assets["dark"].as_bool().unwrap_or(false),
            scene,
        })
    }

    pub(crate) fn on_link(self) -> Hsla {
        foreground(self.link)
    }

    pub(crate) fn soft_line(self) -> Hsla {
        self.surface.blend(self.line.opacity(0.52))
    }

    pub(crate) fn button_pair(self) -> (Hsla, Hsla) {
        if self.dark {
            let fill = self.link.blend(self.accent.opacity(0.16));
            (fill, foreground(fill))
        } else {
            (self.primary, self.on_primary)
        }
    }
}

fn luminance(color: Hsla) -> f32 {
    let linear = |c: f32| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let c = color.to_rgb();
    0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
}

// Keep a 4.5:1 text contrast even on mid-tone fills where navy is too light.
pub(super) fn foreground(color: Hsla) -> Hsla {
    let y = luminance(color);
    if y <= 0.183 {
        Hsla::white()
    } else if y >= 0.225 {
        rgb(0x101522).into()
    } else {
        Hsla::black()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_and_panels_follow_the_active_theme() {
        let themes = crate::themes::previews();
        for theme in themes.as_array().unwrap() {
            let p = Palette::from_assets(theme, u32::MAX);
            assert_eq!(Some(p.dark), theme["dark"].as_bool());
            assert_eq!(Some(p.scene), theme["scene"].as_bool());
            assert_eq!(p.paper.a, if p.scene { 0.45 } else { 1.0 });
            assert_eq!(p.field.a, if p.scene { 0.79 } else { 1.0 });
            assert_eq!(Palette::from_assets(theme, 0).paper, p.surface);
            for (bg, fg) in [(p.primary, p.on_primary), p.button_pair(), (p.surface, p.ink)] {
                let (a, b) = (luminance(bg), luminance(fg));
                assert!((a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.5, "{}", theme["id"]);
            }
        }
    }

    #[test]
    fn damaged_palette_uses_plain_pink() {
        let mut theme = crate::themes::assets("default");
        theme["palette"]["accent"] = Value::from("#nothex");
        let p = Palette::from_assets(&theme, 55);
        assert_eq!(p.accent, Palette::default().accent);
        assert_eq!(p.paper, p.surface);
    }
}
