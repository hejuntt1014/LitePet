use super::{Effect, Prefs};
use anyhow::{Result, ensure};
use litepet_core::rules::On;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Wall-clock deadlines survive a restart or waking up from sleep.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub prefs: Prefs,
    pub timer: Option<Timer>,
    pub reminders: Vec<Reminder>,
    pub(super) night: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Focus,
    Break,
    Timer,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Timer {
    pub kind: Kind,
    pub until: i64,
    pub minutes: u32,
    // A settings change is for the next session, not a running one.
    #[serde(default)]
    rest: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Reminder {
    pub id: String,
    pub text: String,
    pub at: i64,
}

impl Timer {
    fn start(kind: Kind, minutes: u32, now: i64, rest: u32) -> Self {
        Self {
            kind,
            minutes,
            until: now.saturating_add(i64::from(minutes) * 60),
            rest,
        }
    }
}

impl State {
    pub fn toggle(&mut self, now: i64) -> Effect {
        if let Some(old) = self.timer.take() {
            return Effect::bubble(
                if old.kind == Kind::Timer {
                    "倒计时已停止"
                } else {
                    "番茄钟已停止"
                },
                "wave",
            );
        }
        let focus = self.prefs.focus_minutes.clamp(1, 240);
        let rest = self.prefs.break_minutes.clamp(1, 120);
        self.timer = Some(Timer::start(Kind::Focus, focus, now, rest));
        Effect::bubble(format!("专注 {focus} 分钟，我陪着你！"), "think")
    }

    pub fn countdown(&mut self, minutes: u32, now: i64) -> Effect {
        let minutes = minutes.clamp(1, 1440);
        self.timer = Some(Timer::start(Kind::Timer, minutes, now, 0));
        Effect::bubble(format!("{minutes} 分钟后叫你！"), "wave")
    }

    pub fn label(&self, now: i64) -> Option<String> {
        let t = self.timer.as_ref()?;
        let left = t.until.saturating_sub(now).max(0);
        let label = match t.kind {
            Kind::Focus => "专注",
            Kind::Break => "休息",
            Kind::Timer => "倒计时",
        };
        Some(format!("{label} {:02}:{:02}", left / 60, left % 60))
    }

    pub fn add(&mut self, text: &str, at: i64, now: i64) -> Result<()> {
        let text = text.trim();
        ensure!(
            (1..=160).contains(&text.chars().count()),
            "提醒内容需要 1 到 160 个字"
        );
        ensure!(
            at > now && chrono::DateTime::from_timestamp(at, 0).is_some(),
            "请选择未来的提醒时间"
        );
        if self.reminders.iter().any(|r| r.at == at && r.text == text) {
            return Ok(());
        }
        ensure!(
            self.reminders.len() < 64,
            "已设置 64 条提醒，请先移除不需要的提醒"
        );
        self.reminders.push(Reminder {
            id: Uuid::new_v4().to_string(),
            text: text.to_owned(),
            at,
        });
        self.reminders.sort_by_key(|r| r.at);
        Ok(())
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.reminders.len();
        self.reminders.retain(|r| r.id != id);
        self.reminders.len() != before
    }

    pub(super) fn due(&mut self, now: i64, out: &mut Vec<Effect>) {
        if self.timer.as_ref().is_some_and(|t| t.until <= now)
            && let Some(timer) = self.timer.take()
        {
            let mut effect = match timer.kind {
                Kind::Focus => {
                    let minutes = timer.minutes;
                    let rest = timer.rest.clamp(1, 120);
                    let next = Timer::start(Kind::Break, rest, timer.until, 0);
                    let say = if next.until > now {
                        let left = (next.until - now + 59) / 60;
                        self.timer = Some(next);
                        format!("专注 {minutes} 分钟完成啦！休息 {left} 分钟吧～")
                    } else {
                        format!("专注 {minutes} 分钟完成啦，休息时间也到了。")
                    };
                    Effect {
                        on: Some(On::Pomodoro),
                        love: 1.,
                        ..Effect::bubble(say, "stretch")
                    }
                }
                Kind::Break => Effect::bubble("休息结束，继续加油！", "wave"),
                Kind::Timer => Effect::bubble(format!("{} 分钟到啦！", timer.minutes), "jump"),
            };
            effect.urgent = true;
            out.push(effect);
            return;
        }
        // The desktop shows one balloon at a time. Leave later alarms in
        // the save until each has its own turn, including after a restart.
        if let Some(index) = self.reminders.iter().position(|r| r.at <= now) {
            let r = self.reminders.remove(index);
            out.push(Effect {
                urgent: true,
                ..Effect::bubble(format!("⏰ {}", r.text), "jump")
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_survives_relaunch_and_follows_original_deadlines_exactly_once() {
        let mut s = State::default();
        s.toggle(100);
        s.prefs.break_minutes = 15;
        let mut s: State = serde_json::from_value(serde_json::to_value(s).unwrap()).unwrap();
        assert_eq!(s.label(101).as_deref(), Some("专注 24:59"));
        let mut out = Vec::new();
        s.due(1601, &mut out);
        assert_eq!(s.label(1601).as_deref(), Some("休息 04:59"));
        s.due(1610, &mut out);
        s.due(1900, &mut out);
        assert!(s.timer.is_none());
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].on, Some(On::Pomodoro));
        assert_eq!(out[0].love, 1.);
        assert!(out[1].urgent);
    }

    #[test]
    fn sleep_does_not_restart_break_and_cancellation_does_not_ring() {
        let mut s = State::default();
        let mut out = Vec::new();
        s.toggle(5);
        s.due(8000, &mut out);
        assert!(s.timer.is_none());
        s.countdown(1, 8000);
        s.toggle(8010);
        s.due(8060, &mut out);
        assert_eq!(out.len(), 1);
        s.countdown(1, 8060);
        s.due(8120, &mut out);
        assert_eq!(out.len(), 2);
        assert!(out[1].say.contains("1 分钟"));
    }

    #[test]
    fn reminders_are_local_deduplicated_sorted_and_removable() {
        let mut s = State::default();
        assert!(s.add(" ", 2, 1).is_err());
        assert!(s.add("past", 1, 2).is_err());
        s.add("开会", 30, 1).unwrap();
        s.add("水", 10, 1).unwrap();
        s.add(" 水 ", 10, 1).unwrap();
        s.add("多余", 20, 1).unwrap();
        assert_eq!(s.reminders.len(), 3);
        let id = s.reminders[1].id.clone();
        assert!(s.remove(&id));
        let mut out = Vec::new();
        s.due(20, &mut out);
        s.due(30, &mut out);
        s.due(30, &mut out);
        assert_eq!(out.len(), 2);
        assert!(out[0].say.contains("水"));
        assert!(out[1].say.contains("开会"));
        assert!(s.reminders.is_empty());
    }
}
