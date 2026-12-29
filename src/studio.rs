//! Local creation studio. AI requests only start on a user action with an
//! exact count. Nothing reaches the live pet until the host saves Adoption.
mod jobs;
mod prompts;
mod render;
mod store;

use crate::provider::Service;
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use jobs::{Batch, Event, Running};
use litepet_core::{
    art::{Book, MAX_FILE},
    life::{PERSONALITIES, Persona},
};
pub use prompts::{alpha_prompt, pose};
use render::{PORTRAIT, Slot};
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::mpsc::TryRecvError,
    time::{Duration, Instant},
};
use store::{Draft, Edit, Records, Store};

include!(concat!(env!("OUT_DIR"), "/style-samples.rs"));

/// Only the local style picker requests these. The image provider receives
/// the owner's reference through a draft's source slot, never a sample.
pub fn style_samples() -> Value {
    let mut images = serde_json::Map::new();
    for &(id, bytes) in STYLE_SAMPLES {
        let mut uri = String::with_capacity(23 + bytes.len().div_ceil(3) * 4);
        uri.push_str("data:image/webp;base64,");
        STANDARD.encode_string(bytes, &mut uri);
        images.insert(id.to_owned(), Value::String(uri));
    }
    Value::Object(images)
}

const SAVED: &str = "草稿已保存";
const SAVE_FAILED: &str = "自动保存失败，请手动保存草稿。";
const RECOVER: &str = "当前草稿暂时无法读取，原稿已保留。可从历史中选择其他草稿。";

pub struct Adoption {
    pub book: Book,
    pub reference: Vec<u8>,
    pub persona: Persona,
    pub outfit_for: Option<String>,
}

/// Edits typed between pressing Save and receiving its new editor identity
/// belong to that save only. A switch or another command ends the handoff.
struct SaveOrigin {
    request: u64,
    id: i64,
    revision: u64,
    saved_revision: u64,
}

pub struct Studio {
    path: PathBuf,
    store: Store,
    draft: Draft,
    records: Records,
    history: Value,
    revision: u64,
    focus: Option<Slot>,
    strip: String,
    other_look: String,
    running: Option<Running>,
    notice: String,
    attempts: u32,
    edits: Option<(Instant, Instant)>,
    saved_from: Option<SaveOrigin>,
}

pub fn paid_calls(msg: &Value) -> usize {
    match msg["action"].as_str() {
        Some("studio.generate" | "studio.hatch" | "studio.alpha" | "studio.retry") => msg["calls"]
            .as_u64()
            .filter(|n| (1..=11).contains(n))
            .unwrap_or_default()
            as usize,
        _ => 0,
    }
}

fn field(v: &Value, key: &str, max: usize) -> String {
    v[key]
        .as_str()
        .unwrap_or_default()
        .trim()
        .chars()
        .take(max)
        .collect()
}
fn index(msg: &Value) -> Result<usize> {
    msg["variant"]
        .as_u64()
        .filter(|n| *n < 4)
        .map(|n| n as usize)
        .context("外观编号无效")
}
fn persona(d: &mut Draft, msg: &Value) {
    let p = &msg["persona"];
    if p["name"].is_string() {
        d.persona.name = field(p, "name", 32);
    }
    if p.is_object() && d.outfit_for.is_none() {
        if p["personality"].is_string() {
            let personality = field(p, "personality", 20);
            d.persona.personality = if PERSONALITIES.iter().any(|(id, ..)| *id == personality) {
                personality
            } else {
                "cheerful".into()
            };
        }
        if p["call_user"].is_string() {
            d.persona.call_user = field(p, "call_user", 24);
        }
        if p["catchphrase"].is_string() {
            d.persona.catchphrase = field(p, "catchphrase", 80);
        }
        if p["notes"].is_string() {
            d.persona.notes = field(p, "notes", 400);
        }
    }
}
fn compose(d: &mut Draft, msg: &Value) -> Result<()> {
    if msg["prompt"].is_string() {
        d.prompt = field(msg, "prompt", 1000)
    }
    if let Some(style) = msg["style"].as_str() {
        ensure!(prompts::STYLES.iter().any(|(id, _)| *id == style), "请选择画风");
        d.style = style.into();
    }
    if let Some(count) = msg["count"].as_u64() {
        ensure!((1..=4).contains(&count), "请选择 1 到 4 个外观");
        d.count = count as usize;
        d.selected = 0;
    }
    persona(d, msg);
    Ok(())
}
fn decode_photo(msg: &Value) -> Result<Vec<u8>> {
    let (header, body) = msg["data"]
        .as_str()
        .and_then(|s| s.split_once(','))
        .context("请选择参考图")?;
    ensure!(
        matches!(
            header,
            "data:image/png;base64" | "data:image/jpeg;base64" | "data:image/webp;base64"
        ),
        "请选择 PNG、WebP 或 JPEG 图片"
    );
    ensure!(body.len() <= MAX_FILE.div_ceil(3) * 4, "图片不能超过 20 MB");
    STANDARD.decode(body).context("无法读取参考图")
}

impl Studio {
    pub fn open(dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("studio.sqlite");
        let store = Store::open(&path)?;
        let (draft, records, notice) = match store.current()? {
            Some((d, r)) => (d, r, String::new()),
            None => (Draft::blank(), Records::default(), RECOVER.into()),
        };
        let history = store.history()?;
        let mut studio = Self {
            path,
            store,
            draft,
            records,
            history,
            revision: 0,
            focus: None,
            strip: String::new(),
            other_look: String::new(),
            running: None,
            notice,
            attempts: 0,
            edits: None,
            saved_from: None,
        };
        studio.review(None)?;
        Ok(studio)
    }

    pub fn snapshot(&self) -> Value {
        let d = &self.draft;
        let candidates = (0..d.count)
            .map(|i| self.records.get(Slot::portrait(i)))
            .collect::<Vec<_>>();
        let rows = Slot::rows(d.selected, d.look)
            .map(|s| {
                json!({
                    "key":s.key,"label":s.label,"frames":s.frames,"result":self.records.get(s)
                })
            })
            .collect::<Vec<_>>();
        let job = self.running.as_ref().map(|r| {
            json!({
                "key":r.current.key, "variant":r.current.variant,"label":r.current.label(),
                "index":r.sent.max(1),"total":r.total,"stopping":r.stopping()
            })
        });
        let saved_request = self
            .saved_from
            .as_ref()
            .filter(|save| save.saved_revision == self.revision)
            .map(|save| save.request);
        json!({
            "revision":self.revision,"id":d.id,"drafts":self.history,"owner":d.owner,
            "outfit":d.outfit_for.is_some(),"outfitFor":d.outfit_for,"prompt":d.prompt,"style":d.style,"persona":d.persona,
            "source":self.records.get(Slot::source()).map(|s|&s.image),
            "count":d.count,"selected":d.selected,"candidates":candidates,"look":d.look,
            "rows":rows,"job":job,"notice":self.notice,"saved":self.notice==SAVED,
            "savedRequest":saved_request,"corrections":d.corrections,
            "focus":self.focus.map(|s|s.key),"strip":self.strip,"otherLook":self.other_look
        })
    }
    pub fn busy(&self) -> bool {
        self.running.is_some()
    }
    pub fn editor(&self) -> (i64, u64) {
        (self.draft.id, self.revision)
    }
    pub fn take_attempts(&mut self) -> u32 {
        std::mem::take(&mut self.attempts)
    }

    pub fn outfit(&mut self, pet_id: &str, pet_name: &str, png: &[u8]) -> Result<()> {
        self.outfit_idea(pet_id, pet_name, png, "", "")
    }
    pub fn outfit_idea(
        &mut self,
        pet_id: &str,
        pet_name: &str,
        png: &[u8],
        label: &str,
        prompt: &str,
    ) -> Result<()> {
        self.require_idle()?;
        ensure!(!pet_id.is_empty(), "找不到换装的宠物");
        let mut d = Draft::blank();
        d.outfit_for = Some(pet_id.into());
        d.owner = pet_name.chars().take(32).collect();
        d.persona.name = label.trim().chars().take(32).collect();
        d.prompt = prompt.trim().chars().take(1000).collect();
        self.create(d, Edit::Source(render::source(png)?))
    }

    /// Successful adoption archives the draft. A partial pet can still
    /// return to its paid rows; destructive deletion is always explicit.
    pub fn finish(&mut self) -> Result<()> {
        self.switch(0)
    }

    fn require_idle(&self) -> Result<()> {
        ensure!(!self.busy(), "请先暂停当前生图任务，等本次请求结束。");
        Ok(())
    }
    fn refresh(&mut self) -> Result<()> {
        self.records = self.store.records(self.draft.id)?;
        self.review(self.focus)
    }
    fn review(&mut self, preferred: Option<Slot>) -> Result<()> {
        let d = &self.draft;
        let visible = |s: &Slot| {
            s.variant == d.selected
                && Slot::row(d.selected, s.key, d.look).is_ok()
                && self.records.get(*s).is_some()
        };
        self.focus = preferred
            .filter(visible)
            .or_else(|| Slot::rows(d.selected, d.look).find(visible));
        self.strip = match self.focus {
            Some(s) if self.records.ready(s) => render::uri(&self.store.png(d.id, s)?),
            _ => String::new(),
        };
        self.other_look.clear();
        if let Some(s) = self.focus
            && matches!(s.key, "look_a" | "look_b")
            && self.records.ready(s)
        {
            let key = if s.key == "look_a" { "look_b" } else { "look_a" };
            let other = Slot::row(d.selected, key, true)?;
            if self.records.ready(other) {
                self.other_look = render::uri(&self.store.png(d.id, other)?);
            }
        }
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }
    fn form(&self, msg: &Value) -> Result<Draft> {
        let mut d = self.draft.clone();
        if self.records.has_candidates() {
            persona(&mut d, msg);
            if let Some(changes) = msg["corrections"].as_object() {
                for slot in Slot::rows(d.selected, d.look) {
                    if self.records.get(slot).is_none() {
                        continue;
                    }
                    let Some(text) = changes.get(slot.key).and_then(Value::as_str) else {
                        continue;
                    };
                    let key = format!("{}/{}", d.selected, slot.key);
                    if text.trim().is_empty() {
                        d.corrections.remove(&key);
                    } else {
                        d.corrections.insert(key, text.chars().take(320).collect());
                    }
                }
            }
        } else {
            compose(&mut d, msg)?;
        }
        Ok(d)
    }
    fn autosave(&mut self, msg: &Value) -> Result<()> {
        if self.busy() {
            return Ok(());
        }
        let (Some(id), Some(revision)) = (msg["id"].as_i64(), msg["revision"].as_u64()) else {
            return Ok(());
        };
        if (id, revision) == self.editor() {
            self.saved_from = None;
        } else if !self.saved_from.as_ref().is_some_and(|save| {
            save.id == id
                && save.revision == revision
                && save.saved_revision == self.revision
                && msg["afterSave"].as_u64() == Some(save.request)
        }) {
            return Ok(());
        }
        self.remember(self.form(msg)?);
        if msg["flush"] == true {
            self.flush_edits()?;
        }
        Ok(())
    }
    fn remember(&mut self, draft: Draft) {
        if self.draft == draft {
            return;
        }
        self.draft = draft;
        let now = Instant::now();
        let first = self.edits.map_or(now, |e| e.0);
        self.edits = Some((first, now));
        if self.notice == SAVED {
            self.notice.clear()
        }
    }
    /// A form edit has no effect on the selected art or the cost of a job.
    /// Keep the editor identity and revision stable so typing never causes a
    /// focus reset or invalidates the immediately following explicit action.
    pub fn flush_edits(&mut self) -> Result<()> {
        if self.edits.is_some() {
            self.store.autosave(&self.draft)?;
            self.edits = None;
            if self.draft.id != 0 {
                self.history = self.store.history()?;
            }
        }
        Ok(())
    }
    fn should_archive(&self) -> bool {
        self.edits.is_some() || (self.draft.id == 0 && self.draft != Draft::blank())
    }
    fn loaded(&mut self, (d, records): (Draft, Records)) -> Result<()> {
        if d.id != self.draft.id || d.selected != self.draft.selected {
            self.focus = None
        }
        self.draft = d;
        self.records = records;
        self.edits = None;
        self.notice.clear();
        self.history = self.store.history()?;
        self.review(self.focus)
    }
    fn save(&mut self, d: Draft, edit: Edit) -> Result<()> {
        let saved = self.store.save(d, edit, None)?;
        self.loaded(saved)
    }
    fn create(&mut self, d: Draft, edit: Edit) -> Result<()> {
        let previous = self.should_archive().then_some(&self.draft);
        let saved = self.store.save(d, edit, previous)?;
        self.loaded(saved)
    }
    fn switch(&mut self, id: i64) -> Result<()> {
        self.require_idle()?;
        let previous = self.should_archive().then_some(&self.draft);
        let next = self.store.switch(id, previous)?;
        self.loaded(next)
    }
    fn local(&mut self, msg: &Value, action: &str) -> Result<()> {
        let mut d = self.draft.clone();
        match action {
            "studio.open" => {
                let target = msg["target"].as_i64().context("请选择草稿")?;
                self.remember(self.form(msg)?);
                return self.switch(target);
            }
            "studio.delete" => {
                ensure!(d.id != 0 && msg["confirm"] == true, "请确认删除草稿");
                self.store.delete(d.id)?;
                return self.loaded((Draft::blank(), Records::default()));
            }
            "studio.fork" => {
                let edit = if self.records.ready(Slot::source()) {
                    Edit::CopySource(d.id)
                } else {
                    Edit::Keep
                };
                compose(&mut d, msg)?;
                d.look = msg["look"].as_bool().unwrap_or(d.look);
                d.id = 0;
                d.selected = 0;
                d.corrections.clear();
                return self.create(d, edit);
            }
            "studio.select" => {
                d.selected = index(msg)?;
                ensure!(
                    d.selected < d.count && self.records.ready(Slot::portrait(d.selected)),
                    "请选择一张透明立绘"
                );
                persona(&mut d, msg);
            }
            "studio.save" => {
                let (id, revision) = self.editor();
                d = self.form(msg)?;
                d.look = msg["look"].as_bool().unwrap_or(d.look);
                self.save(d, Edit::Keep)?;
                if msg["manual"] == true {
                    self.notice = SAVED.into();
                    self.saved_from = msg["request"].as_u64().map(|request| SaveOrigin {
                        request,
                        id,
                        revision,
                        saved_revision: self.revision,
                    });
                }
                return Ok(());
            }
            "studio.source" | "studio.clear" | "studio.direct" => {
                ensure!(
                    d.outfit_for.is_none() && !self.records.has_candidates(),
                    "请另起草稿更换参考图"
                );
                compose(&mut d, msg)?;
                if action == "studio.clear" {
                    return self.save(d, Edit::ClearSource);
                }
                if action == "studio.source" {
                    self.remember(d.clone());
                    self.flush_edits()?;
                    self.running = Some(Running::photo(d, decode_photo(msg)?)?);
                    self.notice.clear();
                    self.revision += 1;
                    return Ok(());
                }
                let bytes = self.store.png(d.id, Slot::source())?;
                let asset =
                    render::prepare(Slot::portrait(0), bytes).map_err(|f| anyhow::anyhow!(f.error))?;
                d.count = 1;
                d.selected = 0;
                return self.save(d, Edit::Portrait(asset));
            }
            _ => bail!("没有这个创作操作"),
        }
        self.save(d, Edit::Keep)
    }

    fn plan(&self, msg: &Value, action: &str) -> Result<Batch> {
        let mut d = self.draft.clone();
        persona(&mut d, msg);
        let mut alpha = false;
        let slots: Vec<Slot> = match action {
            "studio.generate" => {
                if !self.records.has_candidates() {
                    compose(&mut d, msg)?
                }
                ensure!(
                    !d.prompt.is_empty() || (d.outfit_for.is_none() && self.records.ready(Slot::source())),
                    "请描述想要的外观，或选择参考图"
                );
                (0..d.count)
                    .map(Slot::portrait)
                    .filter(|s| !self.records.ready(*s))
                    .collect()
            }
            "studio.hatch" => {
                d.look = msg["look"].as_bool().unwrap_or(d.look);
                Slot::rows(d.selected, d.look)
                    .filter(|s| !self.records.ready(*s))
                    .collect()
            }
            "studio.retry" | "studio.alpha" => {
                alpha = action == "studio.alpha";
                let key = msg["key"].as_str().context("请选择要修复的图片")?;
                let slot = if key == PORTRAIT {
                    let variant = index(msg)?;
                    ensure!(
                        variant < d.count && !self.records.ready(Slot::portrait(variant)),
                        "不能覆盖已选的外观，请另起草稿"
                    );
                    Slot::portrait(variant)
                } else {
                    Slot::row(d.selected, key, d.look)?
                };
                ensure!(self.records.get(slot).is_some(), "请先生成该图片");
                vec![slot]
            }
            _ => bail!("没有这个生图任务"),
        };
        let first = *slots.first().context("已全部完成")?;
        ensure!(
            slots.len() == paid_calls(msg),
            "待生成数量已变化，请重新确认调用次数。"
        );
        let reference = if alpha {
            Some(self.store.rejected(d.id, first)?)
        } else if first.key != PORTRAIT {
            Some(self.store.png(d.id, Slot::portrait(d.selected))?)
        } else if self.records.ready(Slot::source()) {
            Some(self.store.png(d.id, Slot::source())?)
        } else {
            None
        };
        let mut correction = field(msg, "correction", 320);
        if slots.len() == 1
            && !alpha
            && correction.is_empty()
            && let Some(last) = self.records.get(first).filter(|s| !s.rejected.is_empty())
        {
            correction = format!("上一次的问题是「{}」。请重点检查并改正。", last.error);
        }
        Ok(Batch {
            draft: d,
            slots,
            reference,
            alpha,
            correction,
        })
    }

    pub fn action(&mut self, msg: &Value, service: Option<Service>) -> Result<Option<Adoption>> {
        let action = msg["action"].as_str().context("请选择创作操作")?;
        if action == "studio.autosave" {
            self.autosave(msg)?;
            return Ok(None);
        }
        ensure!(msg["id"].as_i64() == Some(self.draft.id), "草稿已切换，请重试");
        match action {
            "studio.stop" => {
                if let Some(run) = &self.running {
                    run.stop();
                    self.revision += 1;
                }
                return Ok(None);
            }
            "studio.view" => {
                let slot = Slot::row(self.draft.selected, &field(msg, "key", 20), self.draft.look)?;
                self.review(Some(slot))?;
                return Ok(None);
            }
            _ => self.require_idle()?,
        }
        // A fast double-click or a late modal confirmation must not submit
        // a request for a different candidate in the same draft.
        if msg["request"].is_u64()
            || paid_calls(msg) > 0
            || matches!(action, "studio.adopt" | "studio.delete")
        {
            ensure!(
                msg["revision"].as_u64() == Some(self.revision),
                "请查看当前草稿后重新确认"
            );
        }
        match action {
            "studio.generate" | "studio.hatch" | "studio.retry" | "studio.alpha" => {
                let batch = self.plan(msg, action)?;
                let service = service.context("请在模型设置里配置生图服务")?;
                self.start(batch, move |prompt, reference, wide| {
                    service.draw(prompt, reference, wide)
                })?;
            }
            "studio.adopt" => {
                let mut draft = self.draft.clone();
                persona(&mut draft, msg);
                draft.look = msg["look"].as_bool().unwrap_or(draft.look);
                let partial = msg["partial"] == true;
                ensure!(
                    msg["confirm"] == true && (!partial || msg["acceptMissing"] == true),
                    "请确认使用这些动作"
                );
                let adoption = render::adopt(&self.store, &draft, &self.records, partial)?;
                self.save(draft, Edit::Keep)?;
                return Ok(Some(adoption));
            }
            _ => self.local(msg, action)?,
        }
        Ok(None)
    }

    fn start<F>(&mut self, mut batch: Batch, draw: F) -> Result<()>
    where
        F: FnMut(&str, Option<&[u8]>, bool) -> Result<Vec<u8>> + Send + 'static,
    {
        self.require_idle()?;
        self.save(batch.draft.clone(), Edit::Keep)?;
        batch.draft = self.draft.clone();
        self.running = Some(Running::begin(self.path.clone(), batch, draw)?);
        Ok(())
    }

    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        if let Some((first, last)) = self.edits
            && (last.elapsed() >= Duration::from_millis(500) || first.elapsed() >= Duration::from_secs(3))
        {
            if self.flush_edits().is_err() {
                let next = Instant::now() + Duration::from_secs(4);
                self.edits = Some((next, next));
                changed = self.notice != SAVE_FAILED;
                self.notice = SAVE_FAILED.into();
            } else if self.notice == SAVE_FAILED {
                self.notice.clear();
                changed = true;
            }
        }
        while let Some(run) = self.running.as_mut() {
            match run.events.try_recv() {
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.notice = "生图任务已中断，可继续未完成的部分。".into();
                    self.running = None;
                }
                Ok(Event::Calling(slot)) => {
                    self.attempts += 1;
                    run.sent += 1;
                    run.current = slot;
                }
                Ok(Event::Photo(result)) => {
                    if !run.stopping() {
                        let (draft, photo) = *result;
                        if let Err(e) = self.save(draft, Edit::Source(photo)) {
                            self.notice = e.to_string();
                        }
                    }
                }
                Ok(Event::Saved(slot)) => {
                    if slot.frames > 1 {
                        self.focus = Some(slot)
                    }
                    if let Err(e) = self.refresh() {
                        if let Some(run) = &self.running {
                            run.stop()
                        }
                        self.notice = e.to_string();
                    }
                }
                Ok(Event::Done(result)) => {
                    if let Err(error) = result {
                        self.notice = error.to_string()
                    } else if run.stopping() && run.sent < run.total {
                        self.notice = "已暂停，完成的图片都在这份草稿里。".into()
                    }
                    self.running = None;
                }
            }
            changed = true;
        }
        if changed {
            self.revision = self.revision.wrapping_add(1)
        }
        changed
    }
}
impl Drop for Studio {
    fn drop(&mut self) {
        let _ = self.flush_edits();
    }
}
#[cfg(test)]
mod tests;

#[cfg(test)]
mod live;
