//! Local private copies. Only typed application data crosses the boundary.
//! SQLite files, SQL, filesystem paths, caches and service credentials do not.
mod assets;
mod catalog;
mod family;
mod profile;
mod stream;
#[cfg(test)]
mod tests;

use crate::store::{Pet, Soul};
use anyhow::{Context, Result, ensure};
use litepet_core::art::{self, Book};
use rusqlite::{Connection, OpenFlags, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{fs, path::Path};
use stream::{LOG_LIMIT, META_LIMIT, Reader, Writer};
use uuid::Uuid;

pub const MAX_BACKUP: usize = 256 * 1024 * 1024;
const DB: &str = "life.sqlite3";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    base: Vec<Motion>,
    profile: Value,
    records: usize,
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
struct Record {
    id: i64,
    kind: String,
    body: String,
    at: i64,
}

#[derive(Default)]
struct History {
    last: i64,
    counts: [usize; 4],
}
impl History {
    fn check(&mut self, row: &Record) -> Result<()> {
        let (idx, max, count) = match row.kind.as_str() {
            "user" => (0, 4000, 1500),
            "pet" => (1, 6400, 1500),
            "memory" => (2, 180, 200),
            "diary" => (3, 1000, 1500),
            _ => anyhow::bail!("备份中的记录类型无效"),
        };
        self.counts[idx] += 1;
        ensure!(
            row.id > self.last
                && row.id < i64::MAX / 2
                && self.counts[idx] <= count
                && !row.body.trim().is_empty()
                && row.body.chars().count() <= max
                && profile::timestamp(row.at),
            "聊天或记忆记录无效"
        );
        self.last = row.id;
        Ok(())
    }
}

fn linked(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    meta.is_symlink()
}

fn local(path: &Path, dir: bool) -> Result<fs::Metadata> {
    let meta = fs::symlink_metadata(path).context("找不到宠物资料或资源文件")?;
    ensure!(
        !linked(&meta) && if dir { meta.is_dir() } else { meta.is_file() },
        "宠物资料目录或文件无效"
    );
    Ok(meta)
}

fn copy_history(db: &Connection, out: &mut Writer) -> Result<()> {
    let mut stmt = db.prepare("SELECT id,kind,body,at FROM entries ORDER BY id")?;
    let rows = stmt.query_map([], |r| {
        Ok(Record {
            id: r.get(0)?,
            kind: r.get(1)?,
            body: r.get(2)?,
            at: r.get(3)?,
        })
    })?;
    let mut history = History::default();
    for row in rows {
        let row = row?;
        history.check(&row)?;
        out.json(&row, LOG_LIMIT)?;
    }
    Ok(())
}

/// Read the trusted local pet after the host has flushed its latest state.
/// Opening the local identity resolves the bundled base clips for 小可酱.
pub fn backup(dir: &Path) -> Result<Vec<u8>> {
    let id = dir.file_name().and_then(|v| v.to_str()).context("宠物编号无效")?;
    let pets = dir
        .parent()
        .filter(|p| p.ends_with("pets"))
        .context("宠物目录无效")?;
    let home = pets.parent().context("宠物目录无效")?;
    local(pets, true)?;
    local(dir, true)?;
    let path = dir.join(DB);
    local(&path, false)?;
    let base = Pet::open(home, id)?.base;
    let mut db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.execute_batch("PRAGMA trusted_schema=OFF;")?;
    let tx = db.transaction()?;
    let raw: String = tx.query_row("SELECT value FROM config WHERE key='soul'", [], |r| r.get(0))?;
    ensure!(raw.len() <= META_LIMIT, "宠物资料超过备份容量");
    let mut header = Header {
        base: base
            .0
            .iter()
            .map(|(id, c)| Motion {
                id: id.clone(),
                label: c.label.clone(),
                frames: c.len(),
            })
            .collect(),
        profile: serde_json::from_str(&raw).context("宠物记录不完整")?,
        records: tx.query_row("SELECT COUNT(*) FROM entries", [], |r| r.get(0))?,
    };
    let assets = profile::prepare(&mut header)?;
    let mut out = Writer::new();
    out.json(&header, META_LIMIT)?;
    copy_history(&tx, &mut out)?;
    tx.commit()?;
    for c in base.0.values() {
        out.bytes(&art::webp(&c.strip)?, art::MAX_FILE)?;
    }
    assets.save(dir, &mut out)?;
    Ok(out.finish())
}

fn restore_records(db: &Connection, reader: &mut Reader<'_>, count: usize) -> Result<()> {
    let mut history = History::default();
    let mut insert = db.prepare("INSERT INTO entries(id,kind,body,at) VALUES (?1,?2,?3,?4)")?;
    for _ in 0..count {
        let row: Record = reader.json(LOG_LIMIT)?;
        history.check(&row)?;
        insert.execute(params![row.id, row.kind, row.body, row.at])?;
    }
    Ok(())
}

fn restore_base(db: &Connection, reader: &mut Reader<'_>, base: &[Motion]) -> Result<Book> {
    let mut book = Book::default();
    let mut insert = db.prepare("INSERT INTO clips (id,label,image) VALUES (?1,?2,?3)")?;
    for c in base {
        let row = assets::strip(reader.bytes(art::MAX_FILE)?, c.frames, image::ImageFormat::WebP)?;
        book.insert(&c.id, &c.label, row)?;
        insert.execute(params![&c.id, &c.label, art::webp(&book.0[&c.id].strip)?])?;
    }
    Ok(book)
}

fn populate(
    dir: &Path,
    reader: &mut Reader<'_>,
    mut header: Header,
    assets: assets::Inventory,
) -> Result<()> {
    let staging = dir.join("creating.sqlite3");
    fs::File::create_new(&staging)?;
    let mut db = Connection::open_with_flags(&staging, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA secure_delete=ON;")?;
    let tx = db.transaction()?;
    tx.execute_batch(
        "CREATE TABLE config (key TEXT PRIMARY KEY,value TEXT NOT NULL);
        CREATE TABLE clips (id TEXT PRIMARY KEY,label TEXT,image BLOB);
        CREATE TABLE entries (id INTEGER PRIMARY KEY AUTOINCREMENT,kind TEXT,body TEXT,at INTEGER);",
    )?;
    restore_records(&tx, reader, header.records)?;
    let base = restore_base(&tx, reader, &header.base)?;
    assets.install(dir, reader, &mut header.profile)?;
    reader.finish()?;
    let mut soul: Soul = serde_json::from_value(header.profile).context("宠物资料不完整")?;
    let encoded = serde_json::to_string(&soul)?;
    ensure!(encoded.len() <= META_LIMIT, "宠物资料超过备份容量");
    // A damaged active look would otherwise silently fall back to the base.
    let former = serde_json::to_value(&soul.evolution)?;
    soul.evolution.materialize(dir, &base)?;
    ensure!(
        former == serde_json::to_value(&soul.evolution)?,
        "造型或已学动作不完整"
    );
    tx.execute("INSERT INTO config (key,value) VALUES ('soul',?1)", [encoded])?;
    tx.commit()?;
    drop(db);
    fs::rename(staging, dir.join(DB))?;
    Ok(())
}

/// The UUID is generated by the host, never read from the archive. Claim a
/// fresh directory exclusively and publish the database only on success.
pub fn restore(home: &Path, id: &str, bytes: &[u8]) -> Result<()> {
    ensure!(
        Uuid::parse_str(id).is_ok_and(|u| u.to_string() == id && !u.is_nil()),
        "需要新的宠物编号"
    );
    let mut reader = Reader::new(bytes)?;
    let mut header: Header = reader.json(META_LIMIT)?;
    let assets = profile::prepare(&mut header)?;
    local(home, true)?;
    let pets = home.join("pets");
    if !pets.try_exists()? {
        fs::create_dir(&pets)?;
    }
    local(&pets, true)?;
    let dir = pets.join(id);
    fs::create_dir(&dir).context("无法新建宠物目录，已有宠物不会被覆盖")?;
    if let Err(e) = populate(&dir, &mut reader, header, assets) {
        fs::remove_dir_all(&dir).context("恢复失败，无法移除未完成的新宠物目录")?;
        return Err(e).context("无法恢复这份备份，请检查文件完整性");
    }
    Ok(())
}
