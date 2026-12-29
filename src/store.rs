//! One directory and database per identity. An outfit never changes this key.
use crate::{
    behavior, evolution, games, household,
    playground::PlayPrefs,
    provider::{Auth, Endpoint, Purpose, Service},
    senses,
};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::Local;
use litepet_core::{
    art::{self, Book},
    brain::clip,
    habits::History,
    life::{Persona, Vitals},
    rules::MoveRule,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};
use uuid::Uuid;

include!(concat!(env!("OUT_DIR"), "/extras.rs"));

pub fn uri(data: &[u8]) -> String {
    format!("data:image/png;base64,{}", STANDARD.encode(data))
}
pub fn now() -> i64 {
    Local::now().timestamp()
}

fn database(path: &Path) -> Result<Connection> {
    let db = Connection::open(path)?;
    db.busy_timeout(std::time::Duration::from_secs(4))?;
    db.execute_batch(
        "PRAGMA trusted_schema=OFF; PRAGMA secure_delete=ON;
        CREATE TABLE IF NOT EXISTS config (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
    )?;
    Ok(db)
}
fn value(db: &Connection, key: &str) -> Result<Option<String>> {
    Ok(db
        .query_row("SELECT value FROM config WHERE key=?1", [key], |r| r.get(0))
        .optional()?)
}
fn put(db: &Connection, key: &str, state: &impl Serialize) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO config VALUES(?1,?2)",
        params![key, serde_json::to_string(state)?],
    )?;
    Ok(())
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub current: String,
    pub chat: Endpoint,
    pub image: Endpoint,
    pub size: u32,
    pub spot: Option<[i32; 2]>,
    pub play: PlayPrefs,
    pub theme: String,
    pub wallpaper: crate::wallpaper::Options,
    pub window: crate::native::frame::Layout,
    pub effects: bool,
    pub bubble: bool,
    pub transparency: u8,
    pub hd: bool,
    pub show: bool,
    pub habits: bool,
    pub ai: bool,
    pub auto_draw: bool,
    pub auto_limit: u32,
    pub art_limit: u32,
    pub memories: bool,
    pub quiet_start: u32,
    pub quiet_end: u32,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            current: "xiaoke".into(),
            chat: Endpoint::default(),
            image: Endpoint::default_image(),
            theme: "pink".into(),
            wallpaper: Default::default(),
            window: Default::default(),
            effects: true,
            bubble: true,
            transparency: 34,
            size: 178,
            spot: None,
            play: PlayPrefs::default(),
            hd: false,
            show: false,
            habits: true,
            ai: true,
            auto_draw: false,
            auto_limit: 12,
            art_limit: 6,
            memories: true,
            quiet_start: 23,
            quiet_end: 8,
        }
    }
}
impl Settings {
    pub fn service(&self, which: Purpose) -> Result<Service> {
        match which {
            Purpose::Chat => {
                ensure!(self.ai, "请先在「设置」打开 AI 大脑");
                self.chat.connect(which, &self.chat, "")
            }
            Purpose::Image => self.image.connect(which, &self.chat, ""),
        }
    }
    pub fn sleeping_hours(&self, h: u32) -> bool {
        if self.quiet_start <= self.quiet_end {
            (self.quiet_start..self.quiet_end).contains(&h)
        } else {
            h >= self.quiet_start || h < self.quiet_end
        }
    }
    pub fn configure(&mut self, msg: &mut Value, save: bool) -> Result<()> {
        let mut chat = serde_json::from_value::<Endpoint>(msg["chat"].clone())?.normalized(Purpose::Chat)?;
        let mut image =
            serde_json::from_value::<Endpoint>(msg["image"].clone())?.normalized(Purpose::Image)?;
        ensure!(
            image.auth != Auth::Chat || image.shares_origin(&chat),
            "仅同一服务商和域名可以复用对话密钥"
        );
        let mut credentials = Vec::new();
        for (ep, target, key) in [
            (&mut chat, Purpose::Chat, "chatKey"),
            (&mut image, Purpose::Image, "imageKey"),
        ] {
            let current = if target == Purpose::Chat {
                &self.chat
            } else {
                &self.image
            };
            if let Value::String(s) = msg[key].take() {
                let s = zeroize::Zeroizing::new(s);
                if !s.trim().is_empty() {
                    ensure!(
                        matches!(ep.auth, Auth::Auto | Auth::Saved),
                        "当前凭据来源不接受手动密钥，请重新选择"
                    );
                    ensure!(
                        s.trim().len() <= 1200 && s.trim().bytes().all(|b| b.is_ascii_graphic()),
                        "密钥格式有误"
                    );
                    ep.auth = Auth::Saved;
                    credentials.push((ep.clone(), target, s));
                    continue;
                }
            }
            ep.check_saved(current, target)?;
        }
        if save {
            for (ep, t, s) in credentials {
                ep.store_key(t, s.trim())?;
            }
        }
        self.chat = chat;
        self.image = image;
        self.ai = msg["ai"].as_bool().unwrap_or(self.ai);
        Ok(())
    }
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Planning {
    pub diary_day: String,
    pub habits_day: String,
    pub invited_day: String,
    pub reviewed: std::collections::BTreeSet<String>,
    pub last_game_check: i64,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Soul {
    pub classic_art: bool,
    pub persona: Persona,
    pub vitals: Vitals,
    pub rules: Vec<MoveRule>,
    pub history: History,
    pub created: i64,
    pub asleep: bool,
    pub manual_sleep: bool,
    pub screenshot_base: String,
    pub planning: Planning,
    pub mood_tag: String,
    pub senses: senses::State,
    pub household: household::Household,
    pub routines: behavior::Catalog,
    pub evolution: evolution::Evolution,
    pub games: games::Games,
}
impl Soul {
    pub fn check_screenshot_destination(&mut self, base: &str) -> bool {
        let prefs = &mut self.senses.prefs;
        if prefs.screenshot && self.screenshot_base == base && !base.is_empty() {
            return false;
        }
        let revoked = prefs.screenshot || !self.screenshot_base.is_empty();
        prefs.screenshot = false;
        self.screenshot_base.clear();
        revoked
    }
    pub fn wake(&mut self) {
        self.asleep = false;
        self.manual_sleep = false;
    }
    pub fn update_sleep(&mut self, idle: u64, night: bool, busy: bool) -> bool {
        let was_asleep = self.asleep;
        if was_asleep {
            if !self.manual_sleep && (idle < 3 || busy) {
                self.wake();
            }
        } else if !busy
            && idle >= 3
            && (self.vitals.energy < 6. || (idle >= 240 && (night || self.vitals.energy < 30.)))
        {
            self.asleep = true;
            self.manual_sleep = false;
        }
        was_asleep != self.asleep
    }
    pub fn new(mut persona: Persona, book: &Book, rules: Vec<MoveRule>) -> Result<Self> {
        persona.name = clip(&persona.name, 48);
        ensure!(!persona.name.is_empty(), "请给宠物起个名字");
        if persona.call_user.is_empty() {
            persona.call_user = "主人".into();
        }
        if persona.personality.is_empty() {
            persona.personality = "cheerful".into();
        }
        let mut defaults = Vec::new();
        let now = now();
        for (id, play, on, min, every, say) in [
            ("stretch-work", "stretch", "busy", 60, 0, "起来伸个懒腰吧～"),
            ("spin-focus", "spin", "pomodoro", 0, 0, ""),
            ("wave-welcome", "wave", "back", 10, 0, "欢迎回来～"),
            ("spin-random", "spin", "random", 0, 45, ""),
            ("stretch-morning", "stretch", "start", 0, 0, ""),
        ] {
            let play = book.actual(play);
            if play == "idle" {
                continue;
            }
            defaults.push(MoveRule {
                id: id.into(),
                play: play.into(),
                on: on.into(),
                min,
                every,
                say: say.into(),
                set_at: now,
                hours: if on == "start" {
                    "6-11".into()
                } else {
                    String::new()
                },
                ..Default::default()
            });
        }
        Ok(Self {
            persona,
            created: now,
            rules: if rules.is_empty() { defaults } else { rules },
            ..Default::default()
        })
    }
}

pub struct Pet {
    pub id: String,
    pub dir: PathBuf,
    db: Connection,
    pub soul: Soul,
    pub base: Book,
    pub book: Book,
    pub portrait: String,
}
fn xiaoke(classic: bool) -> Result<Book> {
    if !classic && let Some(book) = crate::hd::factory_book(EXTRAS) {
        return Ok(book);
    }
    let mut book = Book::load(include_bytes!("../assets/xiaoke/spritesheet.webp"))?;
    for (name, label, data) in EXTRAS {
        book.insert(name, label, art::decode(data)?)?;
    }
    if !classic {
        crate::hd::use_redrawn(&mut book)?;
    }
    Ok(book)
}

impl Pet {
    pub fn switch_art(&mut self, classic: bool) -> Result<()> {
        ensure!(self.id == "xiaoke", "仅内置宠物可以选择这套立绘");
        if classic != self.soul.classic_art {
            self.base = xiaoke(classic)?;
            self.soul.classic_art = classic;
            self.soul.evolution.base_changed();
        }
        Ok(())
    }
    pub(crate) fn open(home: &Path, id: &str) -> Result<Self> {
        let dir = pet_dir(home, id)?;
        let file = dir.join("life.sqlite3");
        ensure!(file.is_file(), "找不到这只宠物");
        let db = database(&file)?;
        let mut soul: Soul = serde_json::from_str(&value(&db, "soul")?.context("宠物记录不完整")?)?;
        soul.vitals.updated_at = now();
        let mut base = Book::default();
        if id == "xiaoke" {
            base = xiaoke(soul.classic_art)?;
        } else {
            let mut stmt = db.prepare("SELECT id,label,image FROM clips")?;
            let mut rows = stmt.query([])?;
            while let Some(row) = rows.next()? {
                base.insert(
                    row.get_ref(0)?.as_str()?,
                    row.get_ref(1)?.as_str()?,
                    art::decode(row.get_ref(2)?.as_blob()?)?,
                )?;
            }
        }
        ensure!(base.0.contains_key("idle"), "缺少基础造型");
        let book = soul.evolution.materialize(&dir, &base)?;
        let portrait = uri(&art::png(&book.first())?);
        Ok(Self {
            id: id.into(),
            dir,
            db,
            soul,
            base,
            book,
            portrait,
        })
    }
    pub fn refresh(&mut self) -> Result<()> {
        let book = self.soul.evolution.materialize(&self.dir, &self.base)?;
        self.portrait = uri(&art::png(&book.first())?);
        self.book = book;
        Ok(())
    }
    pub fn save(&self) -> Result<()> {
        put(&self.db, "soul", &self.soul)
    }
    pub fn log(&self, kind: &str, text: &str) -> Result<()> {
        if text.trim().is_empty() {
            return Ok(());
        }
        let tx = self.db.unchecked_transaction()?;
        if kind == "memory" || kind == "diary" {
            tx.execute("DELETE FROM entries WHERE kind=?1 AND body=?2", [kind, text])?;
        }
        tx.execute(
            "INSERT INTO entries(kind,body,at) VALUES (?1,?2,?3)",
            params![kind, text, now()],
        )?;
        tx.execute("DELETE FROM entries WHERE kind=?1 AND id NOT IN (SELECT id FROM entries WHERE kind=?1 ORDER BY id DESC LIMIT ?2)",params![kind,if kind=="memory"{200}else{1500}])?;
        tx.commit()?;
        Ok(())
    }
    pub fn records(&self, kind: &str, limit: i64) -> Result<Vec<Value>> {
        let mut stmt=self.db.prepare("SELECT id,kind,body,at FROM entries WHERE kind=?1 OR (?1='chat' AND kind IN ('user','pet')) ORDER BY id DESC LIMIT ?2")?;
        let rows=stmt.query_map(params![kind,limit],|r| Ok(json!({"id":r.get::<_,i64>(0)?,"kind":r.get::<_,String>(1)?,"text":r.get::<_,String>(2)?,"at":r.get::<_,i64>(3)?})))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }
    pub fn has_diary_since(&self, at: i64) -> Result<bool> {
        Ok(self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM entries WHERE kind='diary' AND at>=?1)",
            [at],
            |r| r.get(0),
        )?)
    }
    pub fn forget(&self, id: i64) -> Result<()> {
        self.db.execute("DELETE FROM entries WHERE id=?1", [id])?;
        Ok(())
    }
    pub fn clear_chat(&self) -> Result<()> {
        self.db
            .execute("DELETE FROM entries WHERE kind IN ('user','pet')", [])?;
        Ok(())
    }
    pub fn reset_memory(&self) -> Result<()> {
        self.db.execute("DELETE FROM entries", [])?;
        Ok(())
    }
}

fn pet_dir(home: &Path, id: &str) -> Result<PathBuf> {
    ensure!(
        id == "xiaoke" || Uuid::parse_str(id).is_ok_and(|u| u.to_string() == id),
        "宠物编号无效"
    );
    Ok(home.join("pets").join(id))
}

pub struct Vault {
    pub home: PathBuf,
    db: Connection,
    pub prefs: Settings,
    pub gallery: Vec<Value>,
    pub recovered: bool,
    pub usage: Usage,
}
#[derive(Serialize, Default)]
pub struct Usage {
    pub tokens: i64,
    pub chats: i64,
    pub reports: i64,
    pub draws: i64,
    pub evolutions: i64,
}
impl Vault {
    pub fn open(home: PathBuf) -> Result<(Self, Pet)> {
        fs::create_dir_all(home.join("pets"))?;
        let db = database(&home.join("settings.sqlite3"))?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS gallery (id TEXT PRIMARY KEY,name TEXT NOT NULL,portrait TEXT NOT NULL,hidden INTEGER DEFAULT 0);
            CREATE TABLE IF NOT EXISTS usage (at INTEGER NOT NULL, day TEXT NOT NULL, kind TEXT NOT NULL, amount INTEGER NOT NULL);")?;
        let prefs = value(&db, "settings")?
            .map(|s| serde_json::from_str(&s))
            .transpose()?
            .unwrap_or_default();
        let mut vault = Self {
            home,
            db,
            prefs,
            gallery: Vec::new(),
            recovered: false,
            usage: Usage::default(),
        };
        vault.refresh_usage()?;
        if !vault.home.join("pets/xiaoke/life.sqlite3").is_file() {
            let book = xiaoke(false)?;
            let persona = Persona {
                name: "小可酱".into(),
                personality: "cheerful".into(),
                call_user: "主人".into(),
                catchphrase: "嘿嘿～".into(),
                notes: "最喜欢陪主人一起工作，最爱吃小鱼干。".into(),
            };
            vault.install("xiaoke", persona, &book, Vec::new())?;
        }
        let pet = match Pet::open(&vault.home, &vault.prefs.current) {
            Ok(pet) => pet,
            Err(_) if vault.prefs.current != "xiaoke" => {
                // Keep the missing pet's registry entry for a later recovery.
                // A fallback actor must never inherit a pending paid task.
                vault.prefs.current = "xiaoke".into();
                vault.prefs.auto_draw = false;
                vault.recovered = true;
                let pet = Pet::open(&vault.home, "xiaoke")?;
                vault.save()?;
                pet
            }
            Err(e) => return Err(e),
        };
        vault.card(&pet)?;
        Ok((vault, pet))
    }
    pub fn install(&mut self, id: &str, persona: Persona, book: &Book, habits: Vec<MoveRule>) -> Result<()> {
        let dir = pet_dir(&self.home, id)?;
        ensure!(book.0.contains_key("idle"), "请先准备宠物的基础造型");
        let soul = Soul::new(persona, book, habits)?;
        fs::create_dir_all(&dir)?;
        let file = dir.join("life.sqlite3");
        ensure!(!file.exists(), "宠物已经存在");
        let temp = dir.join("creating.sqlite3");
        {
            let db = database(&temp)?;
            let tx = db.unchecked_transaction()?;
            tx.execute_batch("CREATE TABLE IF NOT EXISTS clips (id TEXT PRIMARY KEY,label TEXT,image BLOB);
                CREATE TABLE IF NOT EXISTS entries (id INTEGER PRIMARY KEY AUTOINCREMENT,kind TEXT,body TEXT,at INTEGER);
                DELETE FROM clips;")?;
            put(&tx, "soul", &soul)?;
            if id != "xiaoke" {
                for (key, entry) in &book.0 {
                    tx.execute(
                        "INSERT INTO clips VALUES(?1,?2,?3)",
                        params![key, entry.label, art::webp(&entry.strip)?],
                    )?;
                }
            }
            tx.commit()?;
        }
        fs::rename(temp, file)?;
        self.db.execute(
            "INSERT OR REPLACE INTO gallery (id,name,portrait) VALUES(?1,?2,?3)",
            params![id, soul.persona.name, uri(&art::png(&book.first())?)],
        )?;
        self.list()
    }
    pub fn card(&mut self, pet: &Pet) -> Result<()> {
        self.db.execute(
            "INSERT OR REPLACE INTO gallery(id,name,portrait) VALUES(?1,?2,?3)",
            params![pet.id, pet.soul.persona.name, pet.portrait],
        )?;
        self.list()
    }
    fn list(&mut self) -> Result<()> {
        let mut stmt = self
            .db
            .prepare("SELECT id,name,portrait,hidden FROM gallery ORDER BY (id='xiaoke') DESC, rowid")?;
        self.gallery=stmt.query_map([],|r|Ok(json!({"id":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?,"src":r.get::<_,String>(2)?,"hidden":r.get::<_,bool>(3)?})))?.collect::<Result<_,_>>()?;
        Ok(())
    }
    pub fn archive(&mut self, id: &str, hidden: bool) -> Result<()> {
        ensure!(
            id != self.prefs.current && id != "xiaoke",
            "当前宠物和小可酱不能收起"
        );
        self.db
            .execute("UPDATE gallery SET hidden=?1 WHERE id=?2", params![hidden, id])?;
        self.list()
    }
    pub fn select(&mut self, id: &str) -> Result<Pet> {
        let pet = Pet::open(&self.home, id)?;
        self.prefs.current = id.into();
        self.prefs.show = true;
        self.save()?;
        self.card(&pet)?;
        Ok(pet)
    }
    pub fn save(&self) -> Result<()> {
        put(&self.db, "settings", &self.prefs)
    }
    pub fn count(&mut self, kind: &str, amount: i64) -> Result<()> {
        self.record(&[(kind, amount)])
    }
    pub fn count_draw(&mut self, slot: bool) -> Result<()> {
        if !slot {
            return self.count("draw", 1);
        }
        ensure!(self.can_draw(), "已达自主进化上限或已暂停自主绘图");
        self.record(&[("evolution", 1), ("draw", 1)])
    }
    fn record(&mut self, items: &[(&str, i64)]) -> Result<()> {
        let tx = self.db.transaction()?;
        let local = Local::now();
        let day = local.format("%F").to_string();
        for (kind, amount) in items {
            tx.execute(
                "INSERT INTO usage VALUES(?1,?2,?3,?4)",
                params![local.timestamp(), day, kind, amount],
            )?;
        }
        let usage = Self::read_usage(&tx, local)?;
        tx.commit()?;
        self.usage = usage;
        Ok(())
    }
    pub fn refresh_usage(&mut self) -> Result<()> {
        self.usage = Self::read_usage(&self.db, Local::now())?;
        Ok(())
    }
    fn read_usage(db: &Connection, local: chrono::DateTime<Local>) -> Result<Usage> {
        let date = local.format("%F").to_string();
        let since = local.timestamp() - 30 * 86400;
        let count = |kind: &str| {
            db.query_row("SELECT COALESCE(sum(amount),0) FROM usage WHERE kind=?1 AND ((?1='evolution' AND at>?2) OR (?1!='evolution' AND day=?3))",params![kind,since,date],|r|r.get::<_,i64>(0))
        };
        Ok(Usage {
            tokens: count("tokens")?,
            draws: count("draw")?,
            chats: count("chat")?,
            reports: count("auto")?,
            evolutions: count("evolution")?,
        })
    }
    pub fn can_report(&self) -> bool {
        self.prefs.ai && self.usage.reports < i64::from(self.prefs.auto_limit)
    }
    pub fn remaining(&self) -> Option<i64> {
        (self.prefs.art_limit > 0).then(|| (i64::from(self.prefs.art_limit) - self.usage.evolutions).max(0))
    }
    pub fn can_draw(&self) -> bool {
        self.prefs.ai && self.prefs.auto_draw && self.remaining() != Some(0)
    }
}
