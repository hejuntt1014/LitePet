//! Portable habits contain only a trigger, schedule and an existing move.
//! Rebuild them on both endpoints so unrelated fields never hitch a ride.
use litepet_core::{
    art::Book,
    habits::supported,
    rules::{MoveRule, On},
};
use serde::{Deserialize, Serialize};

pub(super) const MAX_HABITS: usize = 128;

#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Habit {
    play: String,
    on: String,
    min: u32,
    every: u32,
    pct: u32,
    at: String,
    hours: String,
    days: String,
    chance: f32,
    cooldown: u32,
    off: bool,
}

fn hours(text: &str) -> Option<String> {
    if text.trim().is_empty() {
        return Some(String::new());
    }
    let (a, b) = text.split_once(['-', '–', '~'])?;
    let start = a.trim().parse::<u8>().ok()?;
    let end = b.trim().parse::<u8>().ok()?;
    (start <= 24 && end <= 24).then(|| format!("{start}-{end}"))
}

impl Habit {
    fn from_rule(rule: &MoveRule, book: &Book) -> Option<Self> {
        let trigger = rule.kind()?;
        if rule.gone
            || !supported(trigger)
            || !book.0.contains_key(&rule.play)
            || matches!(trigger, On::App | On::Feel)
        {
            return None;
        }
        let days = match rule.days.as_str() {
            "weekday" | "weekdays" | "工作日" => "weekday",
            "weekend" | "weekends" | "周末" => "weekend",
            "" => "",
            _ => return None,
        };
        let mut result = Self {
            play: rule.play.clone(),
            on: trigger.wire().to_owned(),
            hours: hours(&rule.hours)?,
            days: days.to_owned(),
            cooldown: rule.cooldown.min(1440),
            chance: rule.chance.clamp(0., 1.),
            off: rule.off,
            ..Default::default()
        };
        match trigger {
            On::Back | On::Idle | On::Busy => result.min = rule.min.min(1440),
            On::Random => result.every = rule.every.min(1440),
            On::Battery => result.pct = rule.pct.min(100),
            On::Time => {
                let m = rule.at_minute()?;
                result.at = format!("{:02}:{:02}", m / 60, m % 60);
            }
            _ => {}
        }
        Some(result)
    }

    fn into_rule(self, index: usize) -> MoveRule {
        MoveRule {
            id: format!("shared-{}", index + 1),
            play: self.play,
            on: self.on,
            min: self.min,
            every: self.every,
            at: self.at,
            hours: self.hours,
            days: self.days,
            chance: self.chance,
            cooldown: self.cooldown,
            off: self.off,
            pct: self.pct,
            ..Default::default()
        }
    }
}

pub(super) fn portable(rules: &[MoveRule], book: &Book) -> Vec<Habit> {
    rules.iter().filter_map(|r| Habit::from_rule(r, book)).collect()
}

pub(super) fn local(habits: Vec<Habit>, book: &Book) -> Vec<MoveRule> {
    habits
        .into_iter()
        .take(MAX_HABITS)
        .enumerate()
        .filter_map(|(i, h)| {
            let rule = h.into_rule(i);
            Habit::from_rule(&rule, book).map(|h| h.into_rule(i))
        })
        .collect()
}
