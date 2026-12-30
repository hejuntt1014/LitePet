//! Only visual coordinates and opaque identity hints survive a restart.
//! Neither the save file nor a page message can name a filesystem target.
use super::files::{Entry, Hint, path_token};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{Read, Write},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};
use uuid::Uuid;
use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;

const MAX: usize = 8 * 1024 * 1024;
fn valid(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Group {
    pub id: u64,
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    #[serde(default)]
    pub big: bool,
    #[serde(default)]
    pub fold: bool,
    #[serde(default)]
    pub lock: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<super::style::Style>,
    pub items: Vec<String>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Layout {
    pub boxes: Vec<Group>,
    pub loose: BTreeMap<String, [u32; 2]>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub free: BTreeMap<String, [f64; 2]>,
    pub gone: BTreeMap<String, u32>,
}

impl Layout {
    pub fn check(&self) -> Result<()> {
        ensure!(
            self.boxes.len() <= 256 && self.gone.len() <= 32768,
            "分组或图标过多"
        );
        let mut group_ids = BTreeSet::new();
        let mut occupied = BTreeSet::new();
        for b in &self.boxes {
            ensure!(
                b.id > 0
                    && b.id <= 9_007_199_254_740_991
                    && group_ids.insert(b.id)
                    && b.name.chars().count() <= 128
                    && !b.name.chars().any(char::is_control)
                    && b.x.abs() <= 131072.
                    && b.y.abs() <= 131072.
                    && (1.0..=32768.0).contains(&b.w)
                    && (1.0..=32768.0).contains(&b.h),
                "桌面分组无效"
            );
            if let Some(style) = &b.style {
                style.validate()?;
            }
            for id in &b.items {
                ensure!(valid(id) && occupied.insert(id), "分组图标无效或重复");
            }
        }
        for (id, cell) in &self.loose {
            ensure!(
                valid(id) && occupied.insert(id) && cell.iter().all(|x| *x <= 65535),
                "图标位置无效或重复"
            );
        }
        ensure!(
            self.free.iter().all(
                |(id, at)| self.loose.contains_key(id) && at.iter().all(|v| (0.0..=131072.0).contains(v))
            ),
            "散放图标坐标无效"
        );
        ensure!(
            occupied.len() <= 32768 && self.gone.keys().all(|id| valid(id)),
            "桌面布局无效"
        );
        Ok(())
    }
    fn ids(&self) -> BTreeSet<&String> {
        self.loose
            .keys()
            .chain(self.gone.keys())
            .chain(self.boxes.iter().flat_map(|b| b.items.iter()))
            .collect()
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    layout: Layout,
    hints: BTreeMap<String, Hint>,
}

fn read(path: &Path) -> Option<(Saved, Vec<u8>)> {
    let meta = fs::symlink_metadata(path).ok()?;
    if meta.len() > MAX as u64
        || !meta.is_file()
        || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    {
        return None;
    }
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(MAX as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > MAX {
        return None;
    }
    let saved: Saved = serde_json::from_slice(&bytes).ok()?;
    saved.layout.check().ok()?;
    if saved
        .hints
        .iter()
        .any(|(id, h)| !valid(id) || !valid(&h.slot) || !valid(&h.object))
    {
        return None;
    }
    Some((saved, bytes))
}

pub(super) fn atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let temp = path.with_extension(format!("{}.tmp", Uuid::new_v4().simple()));
    let mut output = File::create_new(&temp)?;
    let result = output.write_all(bytes).and_then(|_| output.sync_all());
    drop(output);
    if let Err(e) = result.and_then(|_| fs::rename(&temp, path)) {
        let _ = fs::remove_file(&temp);
        return Err(e).context("无法保存桌面布局");
    }
    Ok(())
}

pub(super) struct Store {
    file: PathBuf,
    layout: Option<Layout>,
    hints: BTreeMap<String, Hint>,
}
impl Store {
    pub fn open(home: &Path, folder: Option<&Path>) -> Self {
        let file = home.join(folder.map_or_else(
            || "desktop-layout.json".to_owned(),
            |p| format!("desktop-test-{}.json", path_token(p.as_os_str())),
        ));
        let saved = read(&file).or_else(|| read(&file.with_extension("bak")));
        let (layout, hints) = saved.map(|(s, _)| (Some(s.layout), s.hints)).unwrap_or_default();
        Self { file, layout, hints }
    }
    pub(super) fn independent_styles(&self) -> Vec<(u64, &str)> {
        self.layout
            .iter()
            .flat_map(|layout| &layout.boxes)
            .filter(|b| b.style.is_some())
            .map(|b| (b.id, b.name.as_str()))
            .collect()
    }

    pub fn current(&self) -> Option<&Layout> {
        self.layout.as_ref()
    }
    pub fn message(&self) -> Value {
        json!({"layout":self.layout})
    }
    pub fn save(&mut self, value: &Value) -> Result<()> {
        let layout: Layout = serde_json::from_value(value.clone()).context("桌面布局格式无效")?;
        layout.check()?;
        let ids = layout.ids();
        let hints = self
            .hints
            .iter()
            .filter(|(id, _)| ids.contains(*id))
            .map(|(id, h)| (id.clone(), h.clone()))
            .collect();
        let data = serde_json::to_vec(&Saved {
            layout: layout.clone(),
            hints,
        })?;
        ensure!(data.len() <= MAX, "桌面布局过大");
        fs::create_dir_all(self.file.parent().context("找不到布局目录")?)?;
        if let Some((_, old)) = read(&self.file) {
            atomic(&self.file.with_extension("bak"), &old)?;
        }
        atomic(&self.file, &data)?;
        self.layout = Some(layout);
        Ok(())
    }

    // Prefer file identity for a rename, then the same slot for applications
    // which save a document by atomically replacing the original file.
    pub fn observe(&mut self, entries: &[Entry]) -> Vec<Value> {
        let next: BTreeMap<_, _> = entries.iter().map(|e| (e.id.clone(), e.stamp.clone())).collect();
        let mut by_object: BTreeMap<&str, Option<&String>> = BTreeMap::new();
        let mut by_slot = BTreeMap::new();
        for (id, h) in &next {
            if self.hints.contains_key(id) {
                continue;
            }
            by_object
                .entry(&h.object)
                .and_modify(|old| *old = None)
                .or_insert(Some(id));
            by_slot.insert(&h.slot, id);
        }
        let mut notices = Vec::new();
        let mut used = BTreeSet::new();
        let mut matched = BTreeSet::new();
        let mut removed: BTreeMap<&str, usize> = BTreeMap::new();
        for (id, h) in &self.hints {
            if !next.contains_key(id) {
                *removed.entry(&h.object).or_default() += 1;
            }
        }
        // A name match can inherit coordinates but never selection, cut,
        // rename or drag state. Resolve unique file identities first so a
        // former occupant cannot claim the spot ahead of a real rename.
        for (old, h) in &self.hints {
            if !next.contains_key(old)
                && removed.get(h.object.as_str()) == Some(&1)
                && let Some(Some(id)) = by_object.get(h.object.as_str())
                && used.insert(*id)
            {
                notices.push(json!({"renamed":[old,id]}));
                matched.insert(old.clone());
            }
        }
        for (old, h) in &self.hints {
            if !next.contains_key(old)
                && !matched.contains(old)
                && let Some(id) = by_slot.get(&h.slot)
                && used.insert(*id)
            {
                notices.push(json!({"replaced":[old,id]}));
                matched.insert(old.clone());
            }
        }
        let keep = self.layout.as_ref().map(Layout::ids).unwrap_or_default();
        self.hints
            .retain(|id, _| !matched.contains(id) && keep.contains(id));
        self.hints.extend(next);
        notices
    }
}
