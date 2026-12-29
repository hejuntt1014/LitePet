//! Data-only public pet files. Callers supply an explicit snapshot and two
//! independent decisions about sharing and accepting habit schedules.
mod archive;
mod habits;
mod petdex;
mod sheets;
#[cfg(test)]
mod tests;

use anyhow::{Context, Result, ensure};
use archive::{Archive, Writer};
use litepet_core::{
    art::{self, Book, H, W},
    life::Persona,
    rules::MoveRule,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub use petdex::{Entry, catalog};
pub use sheets::{hermes, sheet};

pub const MAX_PACKAGE: usize = 64 * 1024 * 1024;
const MAX_CLIPS: usize = 96;
const MAX_FRAMES: u32 = 512;
const MANIFEST: &str = "manifest.json";

pub struct Imported {
    pub persona: Persona,
    pub book: Book,
    pub habits: Vec<MoveRule>,
}

fn clean(text: &str, max: usize) -> String {
    text.trim()
        .chars()
        .filter(|c| !c.is_control() && !matches!(*c, '\u{202A}'..='\u{202E}'|'\u{2066}'..='\u{2069}'))
        .take(max)
        .collect::<String>()
        .trim()
        .to_owned()
}

// Do not serialize Persona or a saved pet directly. A future property is
// private until it is deliberately added to this allowlist.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PublicPersona {
    name: String,
    personality: String,
    catchphrase: String,
}

impl PublicPersona {
    fn new(name: &str, personality: &str, catchphrase: &str) -> Self {
        let name = clean(name, 48);
        let personality = clean(personality, 160);
        Self {
            name: if name.is_empty() { "小伙伴".into() } else { name },
            personality: if personality.is_empty() {
                "cheerful".into()
            } else {
                personality
            },
            catchphrase: clean(catchphrase, 120),
        }
    }

    fn local(self) -> Persona {
        Persona {
            name: self.name,
            personality: self.personality,
            catchphrase: self.catchphrase,
            call_user: "主人".into(),
            notes: String::new(),
        }
    }
}

impl Imported {
    fn from_book(book: Book, name: &str) -> Self {
        Self {
            persona: PublicPersona::new(name, "cheerful", "").local(),
            book,
            habits: Vec::new(),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Motion {
    id: String,
    label: String,
    frames: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: String,
    version: u32,
    persona: PublicPersona,
    clips: Vec<Motion>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    habits: Vec<habits::Habit>,
}

fn clip_name(index: usize) -> String {
    format!("clips/{:03}.png", index + 1)
}

impl Manifest {
    fn validate(&self) -> Result<()> {
        ensure!(
            self.format == "litepet" && self.version == 1,
            "不支持此宠物包版本"
        );
        ensure!(
            (1..=MAX_CLIPS).contains(&self.clips.len()),
            "每个宠物包可含 1 至 {MAX_CLIPS} 个动作"
        );
        ensure!(self.habits.len() <= habits::MAX_HABITS, "宠物习惯过多");
        let mut ids = BTreeSet::new();
        let mut frames = 0;
        for clip in &self.clips {
            let id = clip.id.as_str();
            ensure!(
                !id.is_empty()
                    && id.len() <= 36
                    && id
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
                    && ids.insert(id),
                "动作标识无效或重复"
            );
            ensure!(
                !clip.label.is_empty() && clean(&clip.label, 32) == clip.label,
                "动作名称无效"
            );
            ensure!(
                (1..=8).contains(&clip.frames) || (id == art::LOOK && clip.frames == 16),
                "动作帧数无效"
            );
            frames += clip.frames;
        }
        ensure!(ids.contains("idle"), "宠物包缺少待机动作");
        ensure!(frames <= MAX_FRAMES, "宠物包最多可含 {MAX_FRAMES} 帧");
        Ok(())
    }
}

/// A partial animation book is fine here. Complete standard atlases are
/// required only for sheet and Hermes export.
pub fn export(persona: &Persona, book: &Book, habits: Option<&[MoveRule]>) -> Result<Vec<u8>> {
    let manifest = Manifest {
        format: "litepet".into(),
        version: 1,
        persona: PublicPersona::new(&persona.name, &persona.personality, &persona.catchphrase),
        clips: book
            .0
            .iter()
            .map(|(id, c)| Motion {
                id: id.clone(),
                label: clean(&c.label, 32),
                frames: c.len(),
            })
            .collect(),
        habits: habits::portable(habits.unwrap_or_default(), book),
    };
    manifest.validate()?;
    let mut writer = Writer::new();
    writer.push(MANIFEST, &serde_json::to_vec(&manifest)?)?;
    for (i, clip) in book.0.values().enumerate() {
        ensure!(
            clip.strip.dimensions() == (manifest.clips[i].frames * W, H),
            "动作尺寸不符"
        );
        let strip = sheets::public_pixels(clip.strip.as_ref().clone());
        writer.push(&clip_name(i), &art::png(&strip)?)?;
    }
    writer.finish()
}

/// Format is determined by file contents, never the extension. No I/O or
/// registration happens before the entire input has passed validation.
pub fn import(bytes: &[u8], fallback_name: &str, accept_habits: bool) -> Result<Imported> {
    ensure!(bytes.len() <= MAX_PACKAGE, "宠物包不能超过 64 MB");
    if !bytes.starts_with(b"PK") {
        return Ok(Imported::from_book(sheets::load(bytes, false)?, fallback_name));
    }
    let mut archive = Archive::open(bytes)?;
    if !archive.contains(MANIFEST) {
        return sheets::legacy(archive, fallback_name, accept_habits);
    }
    let manifest: Manifest =
        serde_json::from_slice(&archive.read(MANIFEST)?).context("宠物包清单格式错误")?;
    manifest.validate()?;
    let mut book = Book::default();
    for (i, clip) in manifest.clips.iter().enumerate() {
        let data = archive.read(&clip_name(i))?;
        let strip = sheets::strip(&data, clip.frames)?;
        book.insert(&clip.id, &clip.label, strip)?;
    }
    archive.finish("clips")?;
    let persona = manifest.persona;
    let habits = if accept_habits {
        habits::local(manifest.habits, &book)
    } else {
        Vec::new()
    };
    Ok(Imported {
        persona: PublicPersona::new(&persona.name, &persona.personality, &persona.catchphrase).local(),
        book,
        habits,
    })
}
