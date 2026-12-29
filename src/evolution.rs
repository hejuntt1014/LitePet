//! The identity owns one vocabulary of moves. Artwork is indexed by the
//! look it depicts, including the original (the empty look key).
mod control;
mod learning;
mod poses;
mod storage;
#[cfg(test)]
mod tests;

use image::RgbaImage;
pub use learning::Task;
use litepet_core::art::{self, Book};
use poses::{LESSONS, Pose, preset};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::Arc,
};

const ORIGINAL: &str = "";
const ORIGINAL_LABEL: &str = "默认造型";

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Strip {
    blob: String,
    label: String,
    frames: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Look {
    id: String,
    label: String,
    clips: BTreeMap<String, Strip>,
    thumb: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Learned {
    pose: Pose,
    variants: BTreeMap<String, Strip>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Origin {
    Level,
    Brain,
    Routine,
    Manual,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Suggestion {
    pose: Pose,
    origin: Origin,
    look: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct OutfitIdea {
    label: String,
    prompt: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Attempts {
    count: u8,
    at: i64,
    stopped: bool,
}
#[derive(Clone, Debug)]
struct Running {
    token: String,
    job: Suggestion,
}
#[derive(Clone, Debug)]
struct Opaque {
    job: Suggestion,
    source: Arc<Vec<u8>>,
    thumb: String,
}
#[derive(Clone, Debug, Default)]
struct Runtime {
    dir: PathBuf,
    base_idle: Option<Arc<RgbaImage>>,
    base_thumb: String,
    native: BTreeMap<String, Pose>,
    running: Option<Running>,
    opaque: Option<Opaque>,
    garbage: Vec<String>,
    notice: String,
    error: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Evolution {
    active: String,
    looks: Vec<Look>,
    learned: Vec<Learned>,
    preferences: Vec<String>,
    suggestions: Vec<Suggestion>,
    idea: Option<OutfitIdea>,
    level: usize,
    attempts: BTreeMap<String, Attempts>,
    #[serde(skip)]
    runtime: Runtime,
}

pub enum Effect {
    None,
    Refresh,
    Play(String),
    Outfit { label: String, prompt: String },
    Draw(Task),
}

fn fresh() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}
fn slot(look: &str, id: &str) -> String {
    format!("{look}/{id}")
}

impl Evolution {
    fn look(&self, key: &str) -> Option<&Look> {
        self.looks.iter().find(|l| l.id == key)
    }
    fn label(&self, key: &str) -> &str {
        self.look(key).map_or(ORIGINAL_LABEL, |l| l.label.as_str())
    }
    pub fn look_name(&self) -> &str {
        self.label(&self.active)
    }
    pub fn has_idea(&self) -> bool {
        self.idea.is_some()
    }
    pub fn outfit_labels(&self) -> Vec<&str> {
        self.looks.iter().map(|l| l.label.as_str()).collect()
    }
    fn learned(&self, id: &str) -> Option<&Learned> {
        self.learned.iter().find(|l| l.pose.id == id)
    }
    fn native(&self, look: &str, id: &str) -> Option<Pose> {
        if look == ORIGINAL {
            return self.runtime.native.get(id).cloned();
        }
        let clip = self.look(look)?.clips.get(id)?;
        Some(Pose::named(id, &clip.label, clip.frames))
    }
    fn drawn(&self, look: &str, id: &str) -> bool {
        self.learned(id).is_some_and(|l| l.variants.contains_key(look))
            || if look == ORIGINAL {
                self.runtime.native.contains_key(id)
            } else {
                self.look(look).is_some_and(|l| l.clips.contains_key(id))
            }
    }
    fn pose(&self, id: &str) -> Option<Pose> {
        self.learned(id)
            .map(|l| l.pose.clone())
            .or_else(|| self.native(&self.active, id))
            .or_else(|| self.native(ORIGINAL, id))
            .or_else(|| {
                self.suggestions
                    .iter()
                    .find(|s| s.pose.id == id)
                    .map(|s| s.pose.clone())
            })
            .or_else(|| preset(id))
    }
    pub fn known(&self, id: &str) -> bool {
        id != art::LOOK && self.pose(id).is_some()
    }
    pub fn needs_companion(&self, id: &str) -> bool {
        poses::paired(id) || self.pose(id).is_some_and(|p| p.needs_companion)
    }
    pub fn has_motion(&self, id: &str) -> bool {
        self.pose(id).is_some_and(|p| p.motion.is_some())
    }
    pub fn stride(&self, id: &str, on_window: bool) -> Option<f32> {
        self.pose(id)?.motion?.stride(on_window)
    }

    /// A stable display order also works for newly imported, nonstandard poses.
    pub fn order(&self, book: &Book) -> Vec<String> {
        let mut seen = BTreeSet::new();
        self.preferences
            .iter()
            .map(String::as_str)
            .chain(art::ATLAS.iter().map(|p| p.0))
            .chain([art::LOOK])
            .chain(LESSONS.iter().map(|p| p.0))
            .chain(self.learned.iter().map(|l| l.pose.id.as_str()))
            .chain(book.0.keys().map(String::as_str))
            .filter(|id| book.0.contains_key(*id) && seen.insert(*id))
            .map(str::to_owned)
            .collect()
    }

    // A custom redraw of a standard pose is a local override. Its underlying
    // row stays available on all other looks, including the original.
    fn transferable(&self) -> Vec<&str> {
        let mut seen = BTreeSet::new();
        self.learned
            .iter()
            .map(|l| l.pose.id.as_str())
            .chain(self.runtime.native.keys().map(String::as_str))
            .filter(|&id| id != art::LOOK && !art::ATLAS.iter().any(|p| p.0 == id) && seen.insert(id))
            .collect()
    }
}
