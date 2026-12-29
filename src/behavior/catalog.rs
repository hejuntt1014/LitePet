use super::{Behavior, Runner, Step, Target, pose_id};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

const MAX_CUSTOM: usize = 96;
type Entries = BTreeMap<String, Behavior>;

static BUILTIN: LazyLock<Entries> = LazyLock::new(|| {
    let entries: Entries = serde_json::from_str(include_str!("../../assets/paired-routines.json"))
        .expect("invalid bundled routine JSON");
    entries
        .into_iter()
        .map(|(id, item)| (id, item.normalize().expect("invalid bundled routine")))
        .collect()
});

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Catalog {
    #[serde(deserialize_with = "read_entries")]
    custom: Entries,
    disabled: BTreeSet<String>,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 32
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
}

fn parse(id: &str, value: &Value) -> Option<Behavior> {
    if !valid_id(id) || value.get("steps")?.as_array()?.len() > 16 {
        return None;
    }
    Behavior::deserialize(value).ok()?.normalize()
}

// A bad routine should not make the rest of the profile unreadable.
fn read_entries<'de, D: Deserializer<'de>>(data: D) -> Result<Entries, D::Error> {
    let value = Value::deserialize(data)?;
    Ok(value
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(id, value)| Some((id.clone(), parse(id, value)?)))
        .take(MAX_CUSTOM)
        .collect())
}

impl Behavior {
    pub fn needs_group(&self) -> bool {
        self.steps.iter().any(|step| {
            matches!(
                step,
                Step::Together {
                    together: super::Interaction::PlayAll
                }
            )
        })
    }
}

impl Catalog {
    fn resolve<'a>(&self, id: &'a str) -> &'a str {
        if self.custom.contains_key(id) {
            return id;
        }
        match id {
            "offer_paw" => "companion_greeting",
            "hold_companion" => "family.hug",
            _ => id,
        }
    }

    pub fn get(&self, id: &str) -> Option<&Behavior> {
        let id = self.resolve(id);
        self.custom.get(id).or_else(|| BUILTIN.get(id))
    }

    pub fn is_disabled(&self, id: &str) -> bool {
        self.disabled.contains(self.resolve(id))
    }

    pub fn set_enabled(&mut self, id: &str, enabled: bool) -> bool {
        let id = self.resolve(id);
        if self.get(id).is_none() {
            return false;
        }
        if enabled {
            self.disabled.remove(id)
        } else {
            self.disabled.insert(id.to_owned())
        }
    }

    pub fn forget(&mut self, id: &str) -> bool {
        if self.custom.remove(id).is_none() {
            return false;
        }
        if !BUILTIN.contains_key(id) {
            self.disabled.remove(id);
        }
        true
    }

    /// Apply proposals independently. A malformed entry never removes a valid routine.
    pub fn apply(&mut self, reply: &Value, now: i64) -> bool {
        let mut changed = false;
        for (id, value) in reply
            .get("behaviors")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .take(16)
        {
            if self.custom.get(id).is_some_and(|item| item.updated_at > now) {
                continue;
            }
            if value
                .get("steps")
                .is_some_and(|v| v.as_array().is_some_and(Vec::is_empty))
            {
                changed |= self.forget(id);
                continue;
            }
            if value.get("off") == Some(&Value::Bool(true)) {
                changed |= self.set_enabled(id, false);
                continue;
            }
            if self.custom.len() >= MAX_CUSTOM && !self.custom.contains_key(id) {
                continue;
            }
            let Some(mut item) = parse(id, value) else {
                continue;
            };
            item.updated_at = now;
            if self.custom.get(id) != Some(&item) {
                self.custom.insert(id.clone(), item);
                changed = true;
            }
        }
        changed
    }

    fn entries(&self) -> impl Iterator<Item = (&String, &Behavior)> {
        self.custom
            .iter()
            .chain(BUILTIN.iter().filter(|(id, _)| !self.custom.contains_key(*id)))
    }

    pub fn ids(&self) -> Vec<String> {
        self.entries()
            .filter(|(id, _)| !self.disabled.contains(*id))
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub fn snapshot(&self) -> Value {
        Value::Array(
            self.entries()
                .map(|(id, item)| {
                    json!({
                        "id": id,
                        "label": item.label,
                        "enabled": !self.disabled.contains(id),
                        "needs_companion": item.needs_companion,
                        "bundled": !self.custom.contains_key(id),
                        "steps": item.steps.len(),
                        "sequence": item.steps,
                    })
                })
                .collect(),
        )
    }

    pub fn start(&self, id: &str, member: Option<&str>) -> Result<Runner> {
        let id = self.resolve(id);
        let item = self.get(id).context("没有这个玩法")?;
        ensure!(!self.is_disabled(id), "这个玩法已停用");
        Runner::new(id, item.clone(), member)
    }

    pub fn start_move(&self, id: &str, member: Option<&str>) -> Result<Runner> {
        ensure!(pose_id(id) && self.get(id).is_none(), "请选择可移动的姿势");
        Runner::new(
            id,
            Behavior {
                label: id.to_owned(),
                needs_companion: false,
                steps: vec![Step::Travel {
                    pose: id.to_owned(),
                    to: Target::Ahead,
                    stride: None,
                }],
                updated_at: 0,
            },
            member,
        )
    }
}
