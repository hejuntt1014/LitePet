//! Inspect the serialized catalogs after their own serde models have parsed
//! them. Asset names are reconstructed from validated identities and versions.
use super::{
    Motion,
    assets::{Inventory, token},
    profile::{identifier, motion, timestamp, title},
};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
struct Wardrobe {
    active: String,
    looks: Vec<Look>,
    learned: Vec<Learned>,
    preferences: Vec<String>,
    level: usize,
}
#[derive(Deserialize)]
struct Look {
    id: String,
    label: String,
    clips: BTreeMap<String, Strip>,
}
#[derive(Deserialize)]
struct Strip {
    blob: String,
    label: String,
    frames: u32,
}
#[derive(Deserialize)]
struct Learned {
    pose: Pose,
    variants: BTreeMap<String, Strip>,
}
#[derive(Deserialize)]
struct Pose {
    id: String,
    label: String,
    frames: u32,
    prompt: String,
    motion: Option<Stride>,
}
#[derive(Deserialize)]
struct Stride {
    stride_per_cycle: f32,
    surfaces: Vec<String>,
}

impl Strip {
    fn register(self, id: &str, thumb: Option<usize>, inventory: &mut Inventory) -> Result<()> {
        let row = Motion {
            id: id.to_owned(),
            label: self.label,
            frames: self.frames,
        };
        motion(&row)?;
        inventory.motion(&self.blob, row, thumb)
    }
}

pub(super) fn clothes(
    raw: &mut Value,
    base: BTreeMap<String, u32>,
    mut transferable: BTreeSet<String>,
    assets: &mut Inventory,
) -> Result<()> {
    let wardrobe: Wardrobe = serde_json::from_value(raw.clone()).context("造型资料不完整")?;
    ensure!(
        wardrobe.preferences.iter().all(|id| identifier(id)) && wardrobe.level <= 6,
        "动作顺序或成长等级无效"
    );
    transferable.extend(base.keys().cloned());
    let mut drawn = BTreeMap::from([(String::new(), base)]);
    let mut labels = BTreeSet::new();
    for (i, look) in wardrobe.looks.into_iter().enumerate() {
        ensure!(
            token(&look.id, 32)
                && title(&look.label)
                && labels.insert(look.label)
                && look.clips.contains_key("idle")
                && look.clips.len() <= 128,
            "备份中的造型无效"
        );
        // The thumbnail entering the UI is generated from the restored idle row.
        raw["looks"][i]["thumb"] = "".into();
        let mut keys = BTreeMap::new();
        for (id, strip) in look.clips {
            let frames = strip.frames;
            strip.register(&id, (id == "idle").then_some(i), assets)?;
            keys.insert(id, frames);
        }
        ensure!(drawn.insert(look.id, keys).is_none(), "造型编号重复");
    }
    ensure!(drawn.contains_key(&wardrobe.active), "当前造型不存在");
    let mut learned = BTreeSet::new();
    for lesson in wardrobe.learned {
        let pose = lesson.pose;
        ensure!(
            identifier(&pose.id)
                && learned.insert(pose.id.clone())
                && title(&pose.label)
                && (2..=8).contains(&pose.frames)
                && (1..=600).contains(&pose.prompt.chars().count())
                && pose.motion.is_none_or(
                    |m| (0.05..=4.0).contains(&m.stride_per_cycle) && (1..=2).contains(&m.surfaces.len())
                ),
            "已学动作信息无效"
        );
        for (look, strip) in lesson.variants {
            drawn
                .get_mut(&look)
                .context("已学动作缺少对应造型")?
                .insert(pose.id.clone(), strip.frames);
            strip.register(&pose.id, None, assets)?;
        }
        transferable.insert(pose.id);
    }
    // Missing variants would otherwise be queued automatically on the next
    // tick, even though no suggestion or in-flight request was restored.
    let attempts = raw["attempts"].as_object_mut().context("动作记录无效")?;
    ensure!(transferable.len() <= 512, "待补动作过多");
    for (look, known) in drawn {
        ensure!(known.values().sum::<u32>() <= 512, "单套造型超过 512 帧");
        for id in transferable.iter().filter(|id| !known.contains_key(*id)) {
            attempts.insert(format!("{look}/{id}"), json!({"count":0,"at":0,"stopped":true}));
        }
    }
    Ok(())
}

#[derive(Deserialize)]
struct Game {
    id: String,
    version: u32,
    name: String,
    icon: String,
    about: String,
    help: String,
    width: u32,
    height: u32,
}

impl Game {
    fn register(self, assets: &mut Inventory) -> Result<String> {
        ensure!(
            (1..=16).contains(&self.name.chars().count())
                && self.icon.chars().count() <= 8
                && self.about.chars().count() <= 80
                && self.help.chars().count() <= 400
                && (320..=960).contains(&self.width)
                && (220..=680).contains(&self.height),
            "自制游戏资料无效"
        );
        assets.game(&self.id, self.version)?;
        Ok(self.id)
    }
}

fn shallow(value: &Value, n: usize) -> bool {
    n > 0
        && match value {
            Value::Array(a) => a.iter().all(|item| shallow(item, n - 1)),
            Value::Object(obj) => obj.values().all(|item| shallow(item, n - 1)),
            _ => true,
        }
}

pub(super) fn games(raw: &mut Value, assets: &mut Inventory) -> Result<()> {
    raw["auto"] = false.into();
    let custom = raw["custom"].as_array().context("自制游戏资料无效")?;
    let mut ids = BTreeSet::from_iter(crate::games::Games::default().ids());
    for slot in custom {
        let game: Game = serde_json::from_value(slot["game"].clone())?;
        let id = game.register(assets)?;
        if !slot["previous"].is_null() {
            let previous: Game = serde_json::from_value(slot["previous"].clone())?;
            ensure!(previous.register(assets)? == id, "自制游戏的版本不匹配");
        }
        ensure!(ids.insert(id), "自制游戏编号重复");
    }
    let scores = raw["scores"].as_object().context("游戏存档无效")?;
    for (id, stat) in scores {
        let saved = &stat["saved"];
        ensure!(
            ids.contains(id)
                && stat["last_at"].as_i64().is_some_and(timestamp)
                && shallow(saved, 40)
                && serde_json::to_vec(saved)?.len() <= 256 * 1024,
            "游戏进度无效或超出限制"
        );
    }
    Ok(())
}
