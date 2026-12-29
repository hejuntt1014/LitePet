//! A layout file that can follow a desktop to another PC. Icons are listed by
//! file name and only matched against the current enumeration, so a file can
//! arrange icons but never name anything to open.
use super::{
    files::Entry,
    layout::{Group, Layout},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::Read,
    path::Path,
};

const MAX: u64 = 8 * 1024 * 1024;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Shelf {
    name: String,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    big: bool,
    fold: bool,
    lock: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    style: Option<super::style::Style>,
    items: Vec<String>,
}

// Unknown fields are ignored. Other organizers can write the same shape with
// full paths, in which case only the file name counts.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Portable {
    boxes: Vec<Shelf>,
    loose: BTreeMap<String, [u32; 2]>,
    free: BTreeMap<String, [f64; 2]>,
}

fn name(entry: &Entry) -> String {
    if entry.root.is_none() {
        entry.path.to_string_lossy().into_owned()
    } else {
        entry
            .path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
}

fn key(text: &str) -> String {
    text.rsplit(['\\', '/']).next().unwrap_or(text).to_lowercase()
}

impl Portable {
    pub fn read(path: &Path) -> Result<Self> {
        let mut bytes = Vec::new();
        File::open(path)
            .context("无法打开布局文件")?
            .take(MAX + 1)
            .read_to_end(&mut bytes)?;
        ensure!(bytes.len() as u64 <= MAX, "布局文件过大");
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
        let file: Self = serde_json::from_slice(bytes).context("这不是桌面布局文件")?;
        ensure!(
            !file.boxes.is_empty() || !file.loose.is_empty(),
            "这个文件里没有桌面布局"
        );
        Ok(file)
    }

    pub fn capture(layout: &Layout, entries: &[Entry]) -> Self {
        let names: BTreeMap<_, _> = entries.iter().map(|e| (&e.id, name(e))).collect();
        Self {
            boxes: layout
                .boxes
                .iter()
                .map(|b| Shelf {
                    name: b.name.clone(),
                    x: b.x,
                    y: b.y,
                    w: b.w,
                    h: b.h,
                    big: b.big,
                    fold: b.fold,
                    lock: b.lock,
                    style: b.style.clone(),
                    items: b.items.iter().filter_map(|id| names.get(id).cloned()).collect(),
                })
                .collect(),
            loose: layout
                .loose
                .iter()
                .filter_map(|(id, at)| Some((names.get(id)?.clone(), *at)))
                .collect(),
            free: layout
                .free
                .iter()
                .filter_map(|(id, at)| Some((names.get(id)?.clone(), *at)))
                .collect(),
        }
    }

    /// Returns the layout and how many listed icons are not on this desktop.
    pub fn resolve(&self, entries: &[Entry]) -> Result<(Layout, usize)> {
        let mut known: BTreeMap<String, &String> = BTreeMap::new();
        // The personal desktop is enumerated before the public one.
        for e in entries {
            known.entry(key(&name(e))).or_insert(&e.id);
        }
        let mut used = BTreeSet::new();
        let mut missing = 0;
        let mut find = |text: &str| match known.get(&key(text)) {
            Some(id) => used.insert(*id).then(|| (*id).clone()),
            None => {
                missing += 1;
                None
            }
        };
        let boxes = self
            .boxes
            .iter()
            .zip(1..)
            .map(|(b, id)| Group {
                id,
                name: b.name.chars().filter(|c| !c.is_control()).take(80).collect(),
                x: b.x,
                y: b.y,
                w: b.w,
                h: b.h,
                big: b.big,
                fold: b.fold,
                lock: b.lock,
                style: b.style.clone(),
                items: b.items.iter().filter_map(|s| find(s)).collect(),
            })
            .collect();
        let mut layout = Layout {
            boxes,
            ..Default::default()
        };
        for (text, cell) in &self.loose {
            if let Some(id) = find(text) {
                if let Some(at) = self.free.get(text) {
                    layout.free.insert(id.clone(), *at);
                }
                layout.loose.insert(id, *cell);
            }
        }
        layout.check().context("布局文件的内容无效")?;
        Ok((layout, missing))
    }
}
