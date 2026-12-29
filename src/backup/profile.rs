//! Deserialize through the actual application models and rebuild selected
//! settings. Only non-authorizing properties of a pet belong in a copy.
use super::{Header, Motion, Soul, assets::Inventory, catalog, family};
use anyhow::{Context, Result, ensure};
use litepet_core::{
    art,
    life::{SNACK_CAP, TREATS},
    rules::On,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

pub(super) fn timestamp(t: i64) -> bool {
    (0..=253_402_300_799).contains(&t)
}

pub(super) fn identifier(id: &str) -> bool {
    (1..=36).contains(&id.len())
        && id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
}

pub(super) fn title(s: &str) -> bool {
    !s.trim().is_empty() && s.chars().count() <= 32 && !s.chars().any(char::is_control)
}

pub(super) fn motion(row: &Motion) -> Result<()> {
    ensure!(
        identifier(&row.id)
            && title(&row.label)
            && ((1..=8).contains(&row.frames) || (row.id == art::LOOK && row.frames == 16)),
        "备份中存在无效动作"
    );
    Ok(())
}

fn validate_life(s: &Soul) -> Result<()> {
    let p = &s.persona;
    ensure!(
        !p.name.trim().is_empty()
            && p.name.chars().count() <= 48
            && p.personality.chars().count() <= 160
            && p.call_user.chars().count() <= 32
            && p.notes.chars().count() <= 1000
            && p.catchphrase.chars().count() <= 120
            && s.mood_tag.chars().count() <= 64
            && timestamp(s.created),
        "宠物资料无效"
    );
    let v = &s.vitals;
    ensure!(
        [v.mood, v.fullness, v.energy]
            .iter()
            .all(|n| (0.0..=100.0).contains(n))
            && (0.0..=1.0e9).contains(&v.affection)
            && timestamp(v.pats_since)
            && timestamp(v.pokes_since)
            && timestamp(v.updated_at)
            && v.pats <= 1_000_000
            && v.pokes <= 1_000_000
            && v.snacks <= SNACK_CAP
            && v.found.1 <= 6
            && v.treats
                .iter()
                .all(|(k, n)| *n <= SNACK_CAP && TREATS.iter().any(|t| t.key() == k)),
        "宠物状态或食物数量无效"
    );
    let mut ids = BTreeSet::new();
    for rule in &s.rules {
        ensure!(
            !rule.id.is_empty()
                && ids.insert(&rule.id)
                && rule.id.len() <= 96
                && rule.play.len() <= 96
                && rule.on.len() <= 32
                && rule.app.chars().count() <= 48
                && rule.say.chars().count() <= 120
                && rule.feel.chars().count() <= 32
                && rule.at.len() <= 16
                && rule.hours.len() <= 32
                && rule.days.len() <= 32
                && (0.0..=1.0).contains(&rule.chance)
                && timestamp(rule.set_at)
                && rule.pct <= 100
                && rule.cooldown <= 1440
                && (rule.gone
                    || rule.off
                    || (rule.kind().is_some()
                        && !rule.play.is_empty()
                        && (rule.kind() != Some(On::Time) || rule.at_minute().is_some()))),
            "宠物习惯无效"
        );
    }
    ensure!(
        s.history.recent.len() <= 4096
            && s.history
                .recent
                .iter()
                .all(|(key, t)| key.len() <= 96 && timestamp(*t)),
        "习惯时间记录无效"
    );
    Ok(())
}

fn validate_clock(s: &mut Soul) -> Result<()> {
    let state = &mut s.senses;
    let prefs = &mut state.prefs;
    *prefs = crate::senses::Prefs {
        system: false,
        focus_minutes: prefs.focus_minutes,
        break_minutes: prefs.break_minutes,
        glance_pace: prefs.glance_pace,
        ..Default::default()
    };
    ensure!(
        (1..=240).contains(&prefs.focus_minutes) && (1..=120).contains(&prefs.break_minutes),
        "番茄钟时长无效"
    );
    if let Some(t) = &state.timer {
        ensure!(
            (1..=1440).contains(&t.minutes) && timestamp(t.until),
            "倒计时无效"
        );
    }
    let mut seen = BTreeSet::new();
    for r in &state.reminders {
        ensure!(
            Uuid::parse_str(&r.id).is_ok_and(|id| id.to_string() == r.id)
                && seen.insert(&r.id)
                && !r.text.trim().is_empty()
                && r.text.chars().count() <= 160
                && timestamp(r.at),
            "提醒内容或时间无效"
        );
    }
    state.reminders.sort_by_key(|r| r.at);
    Ok(())
}

// Bound high-fanout collections before constructing application records.
// In particular an empty object deserializes into a full default Member.
fn preflight(raw: &mut Value) -> Result<()> {
    let obj = raw.as_object_mut().context("备份缺少宠物资料")?;
    obj.remove("screenshot_base");
    for key in [
        "persona",
        "vitals",
        "senses",
        "evolution",
        "household",
        "games",
        "routines",
    ] {
        ensure!(obj.get(key).is_some_and(Value::is_object), "备份缺少必要资料");
    }
    for (key, max) in [
        ("/rules", 256),
        ("/senses/reminders", 64),
        ("/household/members", 64),
        ("/games/custom", 96),
        ("/evolution/looks", 48),
        ("/evolution/learned", 256),
        ("/evolution/preferences", 512),
    ] {
        ensure!(
            raw.pointer(key)
                .and_then(Value::as_array)
                .is_none_or(|arr| arr.len() <= max),
            "备份中的资料数量超过限制"
        );
    }
    for member in raw["household"]["members"].as_array().into_iter().flatten() {
        ensure!(
            member["drawings"].as_array().is_none_or(|a| a.len() <= 256)
                && member["lesson_queue"].as_array().is_none_or(|a| a.len() <= 16),
            "小伙伴记录过多"
        );
    }
    // Never restore proposal queues, pending provider work or retries.
    raw["evolution"]["attempts"] = serde_json::json!({});
    raw["evolution"]["suggestions"] = serde_json::json!([]);
    raw["evolution"]["idea"] = Value::Null;
    Ok(())
}

pub(super) fn prepare(header: &mut Header) -> Result<Inventory> {
    ensure!(
        header.records <= 4700 && (1..=128).contains(&header.base.len()),
        "备份记录数量无效"
    );
    let mut base = BTreeMap::new();
    let mut frames = 0;
    for row in &header.base {
        motion(row)?;
        ensure!(
            base.insert(row.id.clone(), row.frames).is_none(),
            "重复的基础动作"
        );
        frames += row.frames;
    }
    ensure!(
        base.contains_key("idle") && frames <= 512,
        "基础动作不完整或帧数过多"
    );
    let mut raw = header.profile.take();
    preflight(&mut raw)?;
    let routines = raw["routines"]["custom"].as_object().map_or(0, |a| a.len());
    let mut soul: Soul = serde_json::from_value(raw).context("宠物资料格式无效")?;
    validate_life(&soul)?;
    validate_clock(&mut soul)?;
    let mut raw = serde_json::to_value(&soul)?;
    let fields = raw.as_object_mut().context("宠物资料无效")?;
    fields.retain(|k, _| {
        matches!(
            k.as_str(),
            "persona"
                | "vitals"
                | "rules"
                | "history"
                | "created"
                | "asleep"
                | "manual_sleep"
                | "planning"
                | "mood_tag"
                | "senses"
                | "household"
                | "routines"
                | "evolution"
                | "games"
        )
    });
    ensure!(
        raw["routines"]["custom"]
            .as_object()
            .is_some_and(|v| v.len() == routines)
            && raw["routines"]["disabled"]
                .as_array()
                .is_some_and(|a| a.len() <= 256),
        "宠物玩法无效"
    );
    let plan = &soul.planning;
    ensure!(
        plan.reviewed.len() <= 1024
            && plan.reviewed.iter().all(|id| id.len() <= 128)
            && timestamp(plan.last_game_check)
            && [&plan.diary_day, &plan.habits_day, &plan.invited_day]
                .iter()
                .all(|day| day.len() <= 16),
        "宠物日程无效"
    );
    let mut assets = Inventory::default();
    let routine_drawings = soul
        .rules
        .iter()
        .filter_map(|r| soul.routines.get(&r.play))
        .flat_map(|r| r.owner_drawings())
        .filter(|id| soul.evolution.known(id))
        .map(str::to_owned)
        .collect();
    catalog::clothes(&mut raw["evolution"], base, routine_drawings, &mut assets)?;
    catalog::games(&mut raw["games"], &mut assets)?;
    family::collect(&mut raw["household"], &mut assets)?;
    header.profile = raw;
    Ok(assets)
}
