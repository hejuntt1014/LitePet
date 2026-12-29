//! Local drafts, independent of the installed pet library. A good row and
//! its last failed repair can coexist until the user accepts a new version.
use super::{
    prompts::STYLES,
    render::{self, Asset, Fault, PORTRAIT, SOURCE, Slot},
};
use anyhow::{Context, Result, ensure};
use litepet_core::life::Persona;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

#[derive(Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Draft {
    #[serde(skip)]
    pub id: i64,
    pub prompt: String,
    pub style: String,
    pub persona: Persona,
    pub outfit_for: Option<String>,
    pub owner: String,
    pub count: usize,
    pub selected: usize,
    pub look: bool,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub corrections: BTreeMap<String, String>,
}

impl Draft {
    pub fn blank() -> Self {
        Self {
            count: 1,
            style: "auto".into(),
            persona: Persona {
                personality: "cheerful".into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
    /// Row-local decoding. A draft from an unsupported version must never
    /// be reserialized by the editor or block access to the other drafts.
    fn decode(id: i64, payload: rusqlite::types::ValueRef<'_>) -> Option<Self> {
        let mut draft: Self = serde_json::from_str(payload.as_str().ok()?).ok()?;
        draft.id = id;
        if !(1..=4).contains(&draft.count)
            || draft.selected >= draft.count
            || !STYLES.iter().any(|(id, _)| *id == draft.style)
        {
            return None;
        }
        Some(draft)
    }
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Status {
    pub ready: bool,
    pub image: String,
    pub error: String,
    pub rejected: String,
    pub opaque: bool,
}

#[derive(Default)]
pub(super) struct Records(BTreeMap<(usize, String), Status>);
impl Records {
    fn decode(row: &rusqlite::Row<'_>) -> rusqlite::Result<(usize, String, Status)> {
        Ok((
            row.get(0)?,
            row.get(1)?,
            Status {
                ready: row.get(2)?,
                image: row.get(3)?,
                error: row.get(4)?,
                rejected: row.get(5)?,
                opaque: row.get(6)?,
            },
        ))
    }
    /// A type mismatch belongs to this draft only. Query and database errors
    /// still propagate so a failed read cannot be mistaken for an empty slot.
    fn read(db: &Connection, id: i64) -> Result<Option<Self>> {
        let mut stmt = db.prepare(
            "SELECT variant,slot,png IS NOT NULL,COALESCE(preview,''),COALESCE(problem,''),
             COALESCE(rejected_preview,''),COALESCE(opaque,0),
             png IS NULL OR (typeof(png)='blob' AND length(png)>0)
             FROM asset WHERE draft=?",
        )?;
        let mut rows = stmt.query([id])?;
        let mut records = Self::default();
        while let Some(r) = rows.next()? {
            let Ok((variant, key, status)) = Self::decode(r) else {
                return Ok(None);
            };
            if variant >= 4 || !r.get::<_, bool>(7)? {
                return Ok(None);
            }
            records.0.insert((variant, key), status);
        }
        Ok(Some(records))
    }
    pub fn get(&self, slot: Slot) -> Option<&Status> {
        self.0.get(&(slot.variant, slot.key.into()))
    }
    pub fn ready(&self, slot: Slot) -> bool {
        self.get(slot).is_some_and(|s| s.ready)
    }
    pub fn has_candidates(&self) -> bool {
        self.0.keys().any(|(_, k)| k == PORTRAIT)
    }
}

pub(super) enum Edit {
    Keep,
    ClearSource,
    Source(Asset),
    Portrait(Asset),
    CopySource(i64),
}

pub(super) struct Store(Connection);
impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let db = Connection::open(path)?;
        db.execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA trusted_schema=OFF; PRAGMA secure_delete=ON;
            CREATE TABLE IF NOT EXISTS draft(id INTEGER PRIMARY KEY AUTOINCREMENT, payload TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS active(singleton INTEGER PRIMARY KEY, id INTEGER NOT NULL);
            CREATE TABLE IF NOT EXISTS draft_form(singleton INTEGER PRIMARY KEY, payload TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS asset(
                draft INTEGER NOT NULL REFERENCES draft(id) ON DELETE CASCADE,
                variant INTEGER NOT NULL, slot TEXT NOT NULL, original BLOB, png BLOB, preview TEXT,
                problem TEXT, rejected BLOB, rejected_preview TEXT, opaque INTEGER,
                PRIMARY KEY(draft,variant,slot)
            );",
        )?;
        Ok(Self(db))
    }
    fn load(db: &Connection, id: i64) -> Result<Option<(Draft, Records)>> {
        let draft = db
            .query_row("SELECT payload FROM draft WHERE id=? AND id>0", [id], |r| {
                Ok(Draft::decode(id, r.get_ref(0)?))
            })
            .optional()?
            .flatten();
        let Some(draft) = draft else { return Ok(None) };
        Ok(Records::read(db, id)?.map(|r| (draft, r)))
    }
    pub fn current(&self) -> Result<Option<(Draft, Records)>> {
        let active = self
            .0
            .query_row("SELECT id FROM active WHERE singleton=1", [], |r| {
                Ok(r.get_ref(0)?.as_i64().ok())
            })
            .optional()?
            .unwrap_or(Some(0));
        match active {
            None => Ok(None),
            Some(0) => Ok(self
                .0
                .query_row("SELECT payload FROM draft_form WHERE singleton=1", [], |r| {
                    Ok(Draft::decode(0, r.get_ref(0)?))
                })
                .optional()?
                .unwrap_or_else(|| Some(Draft::blank()))
                .map(|d| (d, Records::default()))),
            Some(id) => Self::load(&self.0, id),
        }
    }
    pub fn history(&self) -> Result<Value> {
        let mut stmt = self
            .0
            .prepare("SELECT id, payload FROM draft WHERE id>0 ORDER BY id DESC")?;
        let mut rows = stmt.query([])?;
        let mut list = Vec::new();
        while let Some(row) = rows.next()? {
            let Some(d) = Draft::decode(row.get(0)?, row.get_ref(1)?) else {
                continue;
            };
            let title = if !d.persona.name.is_empty() {
                d.persona.name
            } else if !d.prompt.is_empty() {
                d.prompt.chars().take(22).collect()
            } else {
                format!("草稿 {}", d.id)
            };
            list.push(json!({"id":d.id,"name":title,"owner":d.owner}));
        }
        Ok(Value::Array(list))
    }
    fn mark(db: &Connection, id: i64) -> Result<()> {
        db.execute("INSERT OR REPLACE INTO active(singleton,id) VALUES(1,?)", [id])?;
        Ok(())
    }
    pub fn switch(&mut self, id: i64, previous: Option<&Draft>) -> Result<(Draft, Records)> {
        let tx = self.0.transaction()?;
        let (mut draft, records) = if id == 0 {
            (Draft::blank(), Records::default())
        } else {
            Self::load(&tx, id)?.context("草稿暂时无法读取，请选择其他草稿。")?
        };
        if let Some(d) = previous {
            Self::archive(&tx, d)?;
            if id != 0 && id == d.id {
                draft = d.clone()
            }
        }
        Self::mark(&tx, id)?;
        tx.commit()?;
        Ok((draft, records))
    }
    pub fn delete(&mut self, id: i64) -> Result<()> {
        let tx = self.0.transaction()?;
        Self::mark(&tx, 0)?;
        tx.execute("DELETE FROM draft WHERE id=?", [id])?;
        tx.commit()?;
        Ok(())
    }
    fn write(db: &Connection, draft: &Draft) -> Result<i64> {
        let payload = serde_json::to_string(draft)?;
        if draft.id == 0 {
            db.execute("INSERT INTO draft(payload) VALUES(?)", [payload])?;
            let id = db.last_insert_rowid();
            db.execute("DELETE FROM draft_form WHERE singleton=1", [])?;
            Ok(id)
        } else {
            ensure!(
                db.execute(
                    "UPDATE draft SET payload=? WHERE id=?",
                    params![payload, draft.id]
                )? == 1,
                "草稿不存在"
            );
            Ok(draft.id)
        }
    }
    /// Keep an unfinished new form separate from the history until a
    /// deliberate save or a switch. Its editor id remains zero while typing.
    pub fn autosave(&mut self, draft: &Draft) -> Result<()> {
        let tx = self.0.transaction()?;
        if draft.id == 0 {
            if *draft == Draft::blank() {
                tx.execute("DELETE FROM draft_form WHERE singleton=1", [])?;
            } else {
                tx.execute(
                    "INSERT OR REPLACE INTO draft_form(singleton,payload) VALUES(1,?)",
                    [serde_json::to_string(draft)?],
                )?;
            }
            Self::mark(&tx, 0)?;
        } else {
            Self::write(&tx, draft)?;
        }
        tx.commit()?;
        Ok(())
    }
    fn archive(db: &Connection, draft: &Draft) -> Result<()> {
        if *draft == Draft::blank() {
            db.execute("DELETE FROM draft_form WHERE singleton=1", [])?;
        } else {
            Self::write(db, draft)?;
        }
        Ok(())
    }
    pub fn save(
        &mut self,
        mut draft: Draft,
        edit: Edit,
        previous: Option<&Draft>,
    ) -> Result<(Draft, Records)> {
        let tx = self.0.transaction()?;
        if let Some(d) = previous {
            Self::archive(&tx, d)?;
        }
        draft.id = Self::write(&tx, &draft)?;
        match edit {
            Edit::Keep => {}
            Edit::ClearSource => {
                tx.execute(
                    "DELETE FROM asset WHERE draft=? AND slot=?",
                    params![draft.id, SOURCE],
                )?;
            }
            Edit::Source(asset) => Self::put(&tx, draft.id, Slot::source(), asset)?,
            Edit::Portrait(asset) => Self::put(&tx, draft.id, Slot::portrait(0), asset)?,
            Edit::CopySource(from) => {
                let copied = tx.execute(
                    "INSERT INTO asset(draft,variant,slot,original,png,preview)
                     SELECT ?,variant,slot,original,png,preview FROM asset
                     WHERE draft=? AND variant=0 AND slot=? AND png IS NOT NULL",
                    params![draft.id, from, SOURCE],
                )?;
                ensure!(copied == 1, "找不到原稿的参考图");
            }
        }
        let records = Records::read(&tx, draft.id)?.context("无法读取草稿中的图片记录")?;
        Self::mark(&tx, draft.id)?;
        tx.commit()?;
        Ok((draft, records))
    }
    pub fn records(&self, id: i64) -> Result<Records> {
        Records::read(&self.0, id)?.context("无法读取草稿中的图片记录")
    }
    pub fn png(&self, id: i64, slot: Slot) -> Result<Vec<u8>> {
        self.0
            .query_row(
                "SELECT png FROM asset WHERE draft=? AND variant=? AND slot=?",
                params![id, slot.variant, slot.key],
                |r| r.get(0),
            )
            .with_context(|| format!("缺少「{}」图片", slot.label()))
    }
    pub fn rejected(&self, id: i64, slot: Slot) -> Result<Vec<u8>> {
        let original: Vec<u8> = self
            .0
            .query_row(
                "SELECT rejected FROM asset WHERE draft=? AND variant=? AND slot=? AND opaque=1",
                params![id, slot.variant, slot.key],
                |r| r.get(0),
            )
            .context("没有可去除背景的原图")?;
        render::reference_png(&litepet_core::art::decode(&original)?)
    }
    fn put(db: &Connection, id: i64, slot: Slot, asset: Asset) -> Result<()> {
        db.execute(
            "INSERT OR REPLACE INTO asset(draft,variant,slot,original,png,preview) VALUES(?,?,?,?,?,?)",
            params![
                id,
                slot.variant,
                slot.key,
                asset.original,
                asset.png,
                asset.preview
            ],
        )?;
        Ok(())
    }
    pub fn accept(&self, id: i64, slot: Slot, asset: Asset) -> Result<()> {
        Self::put(&self.0, id, slot, asset)
    }
    pub fn reject(&self, id: i64, slot: Slot, fault: Fault) -> Result<()> {
        // Never destroy a valid animation on a rejected paid retry. A
        // transport error also keeps the last source suitable for an edit.
        self.0.execute("INSERT INTO asset(draft,variant,slot,problem,rejected,rejected_preview,opaque) VALUES(?,?,?,?,?,?,?)
            ON CONFLICT(draft,variant,slot) DO UPDATE SET problem=excluded.problem,
                rejected=COALESCE(excluded.rejected,asset.rejected),
                rejected_preview=COALESCE(excluded.rejected_preview,asset.rejected_preview),
                opaque=COALESCE(excluded.opaque,asset.opaque)",
            params![id,slot.variant,slot.key,fault.error,fault.original,fault.preview,fault.opaque])?;
        Ok(())
    }
}
