//! Local cooldowns survive a restart. Work streaks deliberately don't.
use crate::{
    life::Feeling,
    rules::{MoveRule, On},
};
use chrono::{DateTime, Datelike, Local, Timelike};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    pub recent: BTreeMap<String, i64>,
    #[serde(skip)]
    pub active_since: i64,
    #[serde(skip)]
    last_idle: u64,
    #[serde(skip)]
    done: BTreeSet<String>,
    #[serde(skip)]
    minute: i64,
}
pub struct Moment {
    pub now: DateTime<Local>,
    pub idle: u64,
    pub feeling: Feeling,
    pub event: Option<On>,
}
pub fn supported(kind: On) -> bool {
    matches!(
        kind,
        On::Start
            | On::Back
            | On::Idle
            | On::Busy
            | On::Random
            | On::Time
            | On::Pat
            | On::Fed
            | On::Poke
            | On::Thrown
            | On::Hungry
            | On::Sleepy
            | On::Grumpy
            | On::Happy
            | On::Pomodoro
            | On::Music
            | On::Typing
            | On::App
            | On::Cpu
            | On::Battery
            | On::Charging
            | On::CursorRest
            | On::Feel
            | On::TaskDone
            | On::TaskFailed
            | On::Question
    )
}
impl History {
    pub fn next(&mut self, rules: &[MoveRule], m: Moment, roll: impl FnMut() -> f32) -> Option<MoveRule> {
        self.next_available(rules, m, |_| true, roll)
    }

    /// Evaluate transient action eligibility before rolling or recording a match.
    /// An unavailable rule stays configured and can participate again later.
    pub fn next_available(
        &mut self,
        rules: &[MoveRule],
        m: Moment,
        available: impl Fn(&MoveRule) -> bool,
        mut roll: impl FnMut() -> f32,
    ) -> Option<MoveRule> {
        let now = m.now.timestamp();
        let returned = m.event.is_none() && m.idle < 10 && self.last_idle >= 60;
        let away = self.last_idle;
        let minute = now.div_euclid(60);
        let fresh_minute = minute != self.minute;
        if m.event.is_none() {
            if self.active_since == 0 || m.idle >= 300 || (returned && away >= 300) {
                self.active_since = now;
                self.done.clear();
            }
            self.last_idle = m.idle;
            self.minute = minute;
        }
        let check = |rule: &MoveRule| {
            let Some(kind) = rule.kind() else { return false };
            if let Some(event) = m.event {
                return event == kind;
            }
            let minutes = |default| u64::from(rule.minutes(default)) * 60;
            match kind {
                On::Back => returned && away >= minutes(5),
                On::Idle => m.idle >= minutes(10),
                On::Busy => m.idle < 60 && (now - self.active_since).max(0) as u64 >= minutes(60),
                On::Time => rule.at_minute() == Some(m.now.hour() * 60 + m.now.minute()),
                On::Random => fresh_minute && m.idle < 300,
                On::Hungry => m.feeling == Feeling::Hungry,
                On::Sleepy => m.feeling == Feeling::Sleepy,
                On::Grumpy => m.feeling == Feeling::Grumpy,
                On::Happy => m.feeling == Feeling::Happy,
                _ => false,
            }
        };
        for rule in rules.iter().filter(|r| r.live() && check(r)) {
            if !rule.in_window(m.now.hour(), m.now.weekday().num_days_from_monday()) {
                continue;
            }
            if rule.kind() == Some(On::Busy) && self.done.contains(&rule.id) {
                continue;
            }
            if self
                .recent
                .get(&rule.id)
                .is_some_and(|t| now.saturating_sub(*t) < rule.cooldown_secs() as i64)
            {
                continue;
            }
            if !available(rule) {
                continue;
            }
            if rule.kind() == Some(On::Random)
                && roll() > 1. / (if rule.every == 0 { 30 } else { rule.every }) as f32
            {
                continue;
            }
            self.recent.insert(rule.id.clone(), now);
            if roll() >= rule.chance() {
                continue;
            }
            if rule.kind() == Some(On::Busy) {
                self.done.insert(rule.id.clone());
            }
            return Some(rule.clone());
        }
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;
    #[test]
    fn long_work_fires_once_then_resets_after_a_break() {
        let base = Local::now();
        let mut h = History::default();
        let rule = MoveRule {
            on: "busy".into(),
            id: "water".into(),
            play: "stretch".into(),
            min: 50,
            ..Default::default()
        };
        let mut tick = |minutes, idle| {
            h.next(
                std::slice::from_ref(&rule),
                Moment {
                    now: base + Duration::minutes(minutes),
                    idle,
                    feeling: Feeling::Content,
                    event: None,
                },
                || 0.,
            )
            .is_some()
        };
        assert!(!tick(0, 0));
        assert!(tick(50, 0));
        assert!(!tick(100, 0));
        assert!(!tick(105, 300));
        assert!(!tick(106, 0));
        assert!(tick(156, 0));
    }
    #[test]
    fn an_unavailable_action_cannot_consume_a_pat_or_its_own_cooldown() {
        let now = Local::now();
        let rules = ["disabled_combo", "wave"].map(|play| MoveRule {
            id: play.into(),
            play: play.into(),
            on: "pat".into(),
            ..Default::default()
        });
        let mut h = History::default();
        let moment = || Moment {
            now,
            idle: 0,
            feeling: Feeling::Content,
            event: Some(On::Pat),
        };
        let mut rolls = 0;
        let selected = h.next_available(
            &rules,
            moment(),
            |r| r.play == "wave",
            || {
                rolls += 1;
                0.
            },
        );
        assert_eq!(selected.unwrap().play, "wave");
        assert_eq!(rolls, 1);
        assert!(!h.recent.contains_key("disabled_combo"));
        assert_eq!(h.next(&rules, moment(), || 0.).unwrap().play, "disabled_combo");
    }

    #[test]
    fn missing_work_gesture_does_not_finish_the_current_streak() {
        let base = Local::now();
        let mut h = History::default();
        let rule = MoveRule {
            id: "rest".into(),
            play: "stretch".into(),
            on: "busy".into(),
            min: 1,
            ..Default::default()
        };
        let mut tick = |minutes, can_play| {
            h.next_available(
                std::slice::from_ref(&rule),
                Moment {
                    now: base + Duration::minutes(minutes),
                    idle: 0,
                    feeling: Feeling::Content,
                    event: None,
                },
                |_| can_play,
                || 0.,
            )
        };
        assert!(tick(0, true).is_none());
        assert!(tick(2, false).is_none());
        assert_eq!(tick(3, true).unwrap().id, "rest");
        assert!(tick(35, true).is_none());
    }

    #[test]
    fn respects_quiet_hours_and_weekdays() {
        let r = MoveRule {
            days: "weekday".into(),
            hours: "22-6".into(),
            ..Default::default()
        };
        assert!(r.in_window(23, 4));
        assert!(!r.in_window(23, 5));
        assert!(r.in_window(3, 0));
        assert!(!r.in_window(8, 0));
    }
}
