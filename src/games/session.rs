use std::{
    path::Path,
    time::{Duration, Instant},
};

use anyhow::Result;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::provider::Service;

use super::{
    Effects, Games, Pet, Runtime, Stats, clip, line, now,
    package::Manifest,
    worker::{Reply, Task},
};

const SAVE_MAX: usize = 256 * 1024;
const QUESTION_TTL: Duration = Duration::from_secs(120);
const ROUND_ALLOWANCE: u8 = 12;

struct Question {
    id: u64,
    text: String,
    context: String,
    created: Instant,
    task: Option<Task>,
}

pub(super) struct Session {
    pub key: String,
    pub game: Manifest,
    pub(super) table: Option<super::inference::Table>,
    html: String,
    opened: Instant,
    speech: String,
    answer_speech: Option<String>,
    notes: Vec<String>,
    errors: Vec<String>,
    question: Option<Question>,
    reply: Option<Value>,
    allowance: u8,
    last_say: Option<Instant>,
    last_move: Option<Instant>,
    last_end: Option<Instant>,
}

impl Session {
    pub fn new(game: &Manifest, dir: &Path, pet: Pet, saved: &Value) -> Result<Self> {
        let html = game.document(&game.read(dir)?, pet, saved);
        Ok(Self {
            key: Uuid::new_v4().simple().to_string(),
            game: game.clone(),
            table: None,
            html,
            opened: Instant::now(),
            speech: format!("来玩{}吧！", game.name),
            answer_speech: None,
            notes: Vec::new(),
            errors: Vec::new(),
            question: None,
            reply: None,
            allowance: 0,
            last_say: None,
            last_move: None,
            last_end: None,
        })
    }

    pub fn snapshot(&self) -> Value {
        let question = self.question.as_ref().map(|q| {
            json!({
                "id":q.id,"text":q.text,"context":q.context,"waiting":q.task.is_some()
            })
        });
        json!({
            "key":self.key, "game":self.game, "speech":self.answer_speech.as_ref().unwrap_or(&self.speech),
            "pageBytes":self.html.len(),
            "question":question, "reply":self.reply, "allowance":self.allowance,
            "error":self.errors.first()
        })
    }

    /// The player fetches the document once, independently of UI updates. Offsets
    /// are UTF-8 byte positions, so a chunk can end inside a long base64 asset.
    pub fn part(&self, offset: usize) -> Option<Value> {
        const CHUNK: usize = 192 * 1024;
        if offset >= self.html.len() || !self.html.is_char_boundary(offset) {
            return None;
        }
        let next = self
            .html
            .floor_char_boundary((offset + CHUNK).min(self.html.len()));
        Some(json!({"session":self.key,"offset":offset,"next":next,"data":&self.html[offset..next]}))
    }

    pub fn mounted(&mut self) {
        self.html = String::new();
    }

    pub fn answering(&self) -> bool {
        self.question.as_ref().is_some_and(|q| q.task.is_some())
    }

    fn respond(&mut self, id: u64, ok: bool, value: Value) {
        self.reply = Some(json!({"kind":"reply","id":id,"ok":ok,"value":value}));
        self.question = None;
    }

    fn cancel_question(&mut self, discarded: &mut Vec<Task>, reason: &str) {
        self.allowance = 0;
        if let Some(question) = self.question.take() {
            // A request may already have reached the service. Keep its usage
            // meter, but detach its reply and any associated speech or pose.
            if let Some(task) = question.task {
                discarded.push(task);
            }
            self.respond(question.id, false, json!(reason));
        }
    }

    pub(super) fn revoke_questions(&mut self, discarded: &mut Vec<Task>) -> Effects {
        let mut changed = self.question.is_some() || self.allowance > 0;
        self.cancel_question(discarded, "denied");
        changed |= self.answer_speech.take().is_some();
        // Polling and pushing the snapshot are separate. Don't expose an
        // already computed answer in a snapshot taken after revocation.
        if let Some(reply) = self.reply.as_mut().filter(|r| r["ok"] == true) {
            reply["ok"] = false.into();
            reply["value"] = "denied".into();
            changed = true;
        }
        Effects {
            changed,
            ..Default::default()
        }
    }

    fn request(&mut self, msg: &Value, pet: Pet, service: impl FnOnce() -> Result<Service>) -> Effects {
        let Some(id) = msg["id"]
            .as_u64()
            .filter(|id| *id > 0 && *id <= 9_007_199_254_740_991)
        else {
            return Effects::default();
        };
        // The bridge increments IDs in a single frame. A replay must not
        // make a previously queued consent click valid again.
        if self.question.is_some()
            || self
                .reply
                .as_ref()
                .and_then(|r| r["id"].as_u64())
                .is_some_and(|last| id <= last)
        {
            return Effects::default();
        }
        if self.game.id == "a3" {
            self.respond(id, false, json!("offline game"));
            return Effects::refresh();
        }
        let text = line(msg, "text", 1000);
        if text.is_empty() {
            self.respond(id, false, json!("empty question"));
            return Effects::refresh();
        }
        let context = if msg["context"].is_null() {
            String::new()
        } else {
            clip(&msg["context"].to_string(), 4000)
        };
        self.reply = None;
        self.question = Some(Question {
            id,
            text,
            context,
            created: Instant::now(),
            task: None,
        });
        if self.allowance > 0 {
            self.allowance -= 1;
            self.send_question(pet, service)
        } else {
            Effects::refresh()
        }
    }

    fn send_question(&mut self, pet: Pet, service: impl FnOnce() -> Result<Service>) -> Effects {
        let Some(q) = self.question.as_mut() else {
            return Effects::default();
        };
        let id = q.id;
        match service().and_then(|svc| Task::ask(svc, pet, &self.game.name, &q.text, &q.context)) {
            Ok(task) => {
                q.task = Some(task);
                Effects::refresh()
            }
            Err(error) => {
                self.allowance = 0;
                self.respond(id, false, json!("no answer"));
                Effects::toast(error.to_string())
            }
        }
    }

    pub fn authorize(
        &mut self,
        msg: &Value,
        pet: Pet,
        service: impl FnOnce() -> Result<Service>,
    ) -> Result<Effects> {
        let Some(q) = self
            .question
            .as_ref()
            .filter(|q| msg["question"] == q.id && q.task.is_none())
        else {
            return Ok(Effects::default());
        };
        let id = q.id;
        if q.created.elapsed() >= QUESTION_TTL || !(msg["allow"] == "once" || msg["allow"] == "round") {
            self.respond(id, false, json!("denied"));
            return Ok(Effects::refresh());
        }
        if msg["allow"] == "round" {
            self.allowance = ROUND_ALLOWANCE - 1
        }
        Ok(self.send_question(pet, service))
    }

    pub fn poll(&mut self, discarded: &mut Vec<Task>) -> Option<Effects> {
        let q = self.question.as_ref()?;
        let id = q.id;
        if q.created.elapsed() >= QUESTION_TTL {
            self.cancel_question(discarded, "no answer");
            return Some(Effects::refresh());
        }
        if let Some(result) = q.task.as_ref().and_then(Task::poll) {
            let tokens = result.as_ref().map_or(0, |answer| answer.tokens);
            let mut effect = match result.and_then(|answer| Reply::parse(&answer.text)) {
                Ok(reply) => {
                    self.respond(id, true, reply.value);
                    let mut update = Effects::refresh();
                    if !reply.say.is_empty() {
                        self.answer_speech = Some(reply.say.clone());
                        update.say = Some(reply.say);
                    }
                    update.movement = movement(&reply.movement);
                    update
                }
                Err(error) => {
                    self.allowance = 0;
                    self.respond(id, false, json!("no answer"));
                    Effects::toast(error.to_string())
                }
            };
            effect.tokens = tokens;
            return Some(effect);
        }
        None
    }

    fn last_words(&self) -> Option<String> {
        if !self.errors.is_empty() && !self.game.builtin() {
            return Some(format!(
                "游戏「{}」运行时出错，可以根据游玩记录修复它。",
                self.game.name
            ));
        }
        let elapsed = self.opened.elapsed().as_secs();
        if self.last_end.is_none() && elapsed >= 40 {
            return Some(format!(
                "主人和你玩了约 {} 分钟「{}」，还没玩完就收起来了。",
                (elapsed / 60).max(1),
                self.game.name
            ));
        }
        None
    }
}

impl Runtime {
    pub fn close(&mut self) -> Effects {
        let Some(mut session) = self.session.take() else {
            return Effects::default();
        };
        if let Some(task) = session.question.take().and_then(|q| q.task) {
            self.discarded.push(task)
        }
        if !session.errors.is_empty() {
            self.errors
                .insert(session.game.id.clone(), session.errors.join("\n"));
        }
        Effects {
            note: session.last_words(),
            ..Effects::refresh()
        }
    }

    pub(super) fn event(
        &mut self,
        games: &mut Games,
        msg: &Value,
        pet: Pet,
        service: impl FnOnce() -> Result<Service>,
    ) -> Result<Effects> {
        let Some(s) = self.session.as_mut() else {
            return Ok(Effects::default());
        };
        let mut update = Effects::default();
        match msg["type"].as_str().unwrap_or_default() {
            "close" => return Ok(self.close()),
            "say" => {
                let text = line(msg, "text", 120);
                if !text.is_empty() && allowed(&mut s.last_say, 1200) {
                    s.answer_speech = None;
                    s.speech = text.clone();
                    update.say = Some(text);
                    update.changed = true;
                }
            }
            "move" => {
                if let Some(clip) = movement(&line(msg, "name", 36))
                    && allowed(&mut s.last_move, 800)
                {
                    update.movement = Some(clip);
                    update.changed = true;
                }
            }
            "note" => {
                remember(&mut s.notes, line(msg, "text", 200), 12);
            }
            "error" => {
                update.changed = remember(&mut s.errors, line(msg, "text", 300), 5);
            }
            "ask" => return Ok(s.request(msg, pet, service)),
            "save" => {
                let saved = &msg["data"];
                if shallow(saved, 40) && saved.to_string().len() <= SAVE_MAX {
                    let stats = games.scores.entry(s.game.id.clone()).or_default();
                    if stats.saved != *saved {
                        stats.saved = saved.clone();
                        update.changed = true;
                    }
                }
            }
            "end" => {
                let result = &msg["result"];
                if let Some(outcome) = Outcome::parse(result)
                    && allowed(&mut s.last_end, 300)
                {
                    let name = &s.game.name;
                    games.scores.entry(s.game.id.clone()).or_default().record(outcome);
                    update.note =
                        Some(outcome.note(name, line(result, "summary", 200), std::mem::take(&mut s.notes)));
                    if !matches!(outcome, Outcome::Quit) && allowed(&mut self.last_reward, 5000) {
                        update.mood = if matches!(outcome, Outcome::Pet) { 3.0 } else { 2.0 };
                    }
                    s.cancel_question(&mut self.discarded, "ended");
                    update.changed = true;
                }
            }
            _ => {}
        }
        Ok(update)
    }
}

fn allowed(last: &mut Option<Instant>, milliseconds: u64) -> bool {
    if last.is_some_and(|at| at.elapsed() < Duration::from_millis(milliseconds)) {
        return false;
    }
    *last = Some(Instant::now());
    true
}

// A save is embedded several levels deeper in the pet record than in the
// transport envelope. Leave headroom for the JSON decoder on the next boot.
fn shallow(value: &Value, depth: usize) -> bool {
    if depth == 0 {
        return false;
    }
    match value {
        Value::Array(list) => list.iter().all(|v| shallow(v, depth - 1)),
        Value::Object(fields) => fields.values().all(|v| shallow(v, depth - 1)),
        _ => true,
    }
}

fn remember(list: &mut Vec<String>, text: String, cap: usize) -> bool {
    if text.is_empty() || list.len() >= cap || list.contains(&text) {
        return false;
    }
    list.push(text);
    true
}

fn movement(name: &str) -> Option<String> {
    let clip = match name {
        "happy" => "jump",
        "sad" => "failed",
        "wait" => "waiting",
        "run" => "right",
        other
            if !other.is_empty()
                && other
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') =>
        {
            other
        }
        _ => return None,
    };
    Some(clip.into())
}

#[derive(Clone, Copy)]
enum Outcome {
    Owner,
    Pet,
    Draw,
    Quit,
}

impl Outcome {
    fn parse(value: &Value) -> Option<Self> {
        Some(
            match value["result"].as_str()?.trim().to_ascii_lowercase().as_str() {
                "win" | "won" | "owner" => Self::Owner,
                "lose" | "lost" | "loss" | "pet" => Self::Pet,
                "draw" | "tie" => Self::Draw,
                "quit" | "abort" | "aborted" | "cancel" => Self::Quit,
                _ => return None,
            },
        )
    }

    fn note(self, name: &str, summary: String, notes: Vec<String>) -> String {
        let result = match self {
            Self::Owner => "主人赢了",
            Self::Pet => "你赢了",
            Self::Draw => "平局",
            Self::Quit => "主人中途退出",
        };
        let mut text = format!("和主人玩了「{name}」，{result}。");
        if !summary.is_empty() || !notes.is_empty() {
            text.push_str(&format!("游戏记录 {}", json!({"摘要":summary,"花絮":notes})));
        }
        text
    }
}

impl Stats {
    fn record(&mut self, outcome: Outcome) {
        self.played = self.played.saturating_add(1);
        self.last_at = now();
        let counter = match outcome {
            Outcome::Owner => &mut self.owner_won,
            Outcome::Pet | Outcome::Quit => &mut self.pet_won,
            Outcome::Draw => &mut self.draws,
        };
        *counter = counter.saturating_add(1)
    }
}
