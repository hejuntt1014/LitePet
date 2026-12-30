//! Only fixed materials, numeric ranges and literal RGB colors enter the view.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Material {
    #[default]
    Liquid,
    Frost,
    Solid,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Style {
    pub(crate) material: Material,
    pub(crate) tint: String,
    pub(crate) transparency: u8,
    pub(crate) blur: f64,
    pub(crate) bend: u8,
    pub(crate) radius: u8,
    pub(crate) icon: u8,
    pub(crate) text: u8,
    pub(crate) playful: bool,
    pub(crate) count: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            material: Material::Liquid,
            tint: "auto".into(),
            transparency: 100,
            blur: 0.0,
            bend: 100,
            radius: 10,
            icon: 46,
            text: 12,
            playful: true,
            count: true,
        }
    }
}

impl Style {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.tint == "auto"
                || self
                    .tint
                    .strip_prefix('#')
                    .is_some_and(|s| s.len() == 6 && s.bytes().all(|c| c.is_ascii_hexdigit())),
            "格子颜色无效"
        );
        ensure!(
            self.transparency <= 100
                && self.bend <= 100
                && self.radius <= 40
                && (0.0..=24.0).contains(&self.blur)
                && (28..=72).contains(&self.icon)
                && (10..=18).contains(&self.text),
            "格子外观超出范围"
        );
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub(crate) style: Style,
    pub(crate) width: u16,
    pub(crate) height: u16,
    pub(crate) snap: bool,
    pub(crate) align_icons: bool,
    pub(crate) fill: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            style: Style::default(),
            width: 286,
            height: 236,
            snap: false,
            align_icons: false,
            fill: false,
        }
    }
}

impl Settings {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (170..=8192).contains(&self.width) && (90..=8192).contains(&self.height),
            "格子尺寸超出范围"
        );
        self.style.validate()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn new_groups_default_to_unsnapped_liquid_glass() -> Result<()> {
        let settings: Settings = serde_json::from_value(json!({}))?;
        assert!(!settings.snap);
        assert!(!settings.align_icons);
        assert!(!settings.fill);
        assert_eq!(settings.style.material, Material::Liquid);
        assert_eq!(settings.style.bend, 100);
        settings.validate()?;
        for data in [
            json!({"style":{"tint":"url(https://example.invalid)"}}),
            json!({"style":{"tint":"#1234567"}}),
            json!({"style":{"bend":101}}),
            json!({"style":{"blur":25}}),
            json!({"height":42}),
        ] {
            assert!(serde_json::from_value::<Settings>(data)?.validate().is_err());
        }
        Ok(())
    }
}
