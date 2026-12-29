//! A companion owns only completed pictures and a possible pending alpha
//! preview. Never copy billing tokens, executable work or transient caches.
use super::{
    assets::{Inventory, token},
    profile::identifier,
};
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
struct Member {
    id: String,
    stage: String,
    wish: Option<Wish>,
    chosen: usize,
    drawings: Vec<String>,
    candidate: Option<String>,
    lessons: BTreeMap<String, Lesson>,
    lesson: Option<Lesson>,
    lesson_queue: Vec<Lesson>,
}
#[derive(Deserialize)]
struct Wish {
    name: String,
    species: String,
    reason: String,
    looks: [String; 2],
    preferred: usize,
}
#[derive(Deserialize)]
struct Lesson {
    trick: String,
    drawing: String,
    frames: u32,
}

fn valid(text: &str, max: usize) -> bool {
    !text.trim().is_empty() && text.chars().count() <= max && !text.contains('\0')
}

impl Lesson {
    fn validate(&self) -> Result<()> {
        ensure!(
            identifier(&self.trick)
                && !matches!(self.trick.as_str(), "idle" | "move" | "eat" | "rest")
                && (2..=8).contains(&self.frames)
                && valid(&self.drawing, 500),
            "小伙伴本领无效"
        );
        Ok(())
    }
}

impl Member {
    fn frames(&self, key: &str) -> Result<u32> {
        if matches!(key, "look-0" | "look-1" | "adult-portrait") {
            return Ok(1);
        }
        let pose = key
            .strip_prefix("young-")
            .or_else(|| key.strip_prefix("adult-"))
            .context("小伙伴造型无效")?;
        match pose {
            "idle" | "eat" | "rest" => Ok(4),
            "move" => Ok(6),
            _ => {
                let name = pose.strip_prefix("trick-").context("小伙伴动作无效")?;
                let lesson = self
                    .lessons
                    .get(name)
                    .or_else(|| self.lesson.as_ref().filter(|l| l.trick == name))
                    .context("小伙伴缺少本领资料")?;
                Ok(lesson.frames)
            }
        }
    }

    fn register(&self, assets: &mut Inventory) -> Result<()> {
        ensure!(
            token(&self.id, 32) && self.chosen < 2 && self.lessons.len() <= 120,
            "小伙伴资料无效"
        );
        if let Some(w) = &self.wish {
            ensure!(
                w.preferred < 2
                    && valid(&w.name, 32)
                    && valid(&w.species, 48)
                    && valid(&w.reason, 280)
                    && w.looks[0] != w.looks[1]
                    && w.looks.iter().all(|s| valid(s, 360)),
                "小伙伴心愿无效"
            );
        } else if !matches!(self.stage.as_str(), "waiting" | "wishing" | "deferred") {
            bail!("缺少小伙伴心愿")
        }
        for (key, lesson) in &self.lessons {
            ensure!(key == &lesson.trick, "小伙伴本领编号不匹配");
            lesson.validate()?;
        }
        for lesson in self.lesson.iter().chain(&self.lesson_queue) {
            lesson.validate()?;
        }
        for key in &self.drawings {
            assets.companion(&self.id, key, self.frames(key)?, false)?;
        }
        if let Some(key) = &self.candidate {
            ensure!(!self.drawings.contains(key), "重复的小伙伴候选图");
            assets.companion(&self.id, key, self.frames(key)?, true)?;
        }
        Ok(())
    }
}

pub(super) fn collect(raw: &mut Value, assets: &mut Inventory) -> Result<()> {
    raw["pause_drawings"] = true.into();
    raw["pause_adoptions"] = true.into();
    raw["considering"] = false.into();
    raw["adoption_ticket"] = Value::Null;
    let mut ids = BTreeSet::new();
    for value in raw["members"].as_array_mut().context("小伙伴列表无效")? {
        let member: Member = serde_json::from_value(value.clone()).context("小伙伴资料不完整")?;
        member.register(assets)?;
        ensure!(ids.insert(member.id), "重复的小伙伴编号");
        value["reserved"] = Value::Null;
        value["paid"] = false.into();
        if !value["error"].is_null() || member.candidate.is_some() {
            value["paused"] = true.into();
        }
        // Provider errors can contain identifying machine or service data.
        value["error"] = if member.candidate.is_some() {
            "请检查小伙伴的透明预览。".into()
        } else {
            Value::Null
        };
    }
    let selected = raw["selected"].as_str().context("小伙伴编号无效")?;
    ensure!(
        selected.is_empty() || ids.contains(selected),
        "找不到选中的小伙伴"
    );
    Ok(())
}
