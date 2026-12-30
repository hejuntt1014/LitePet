//! A pet's local clock and transient desktop observations.
//! Only State belongs in the save file. Drop Runtime when switching pets.
mod activity;
mod files;
mod platform;
pub(crate) use platform::{desktop_song, desktop_system};
mod reports;
mod timers;

pub use files::{DropOffer, clipboard_message};
pub use timers::State;

use activity::{Music, Presence, System, Tapping};
use base64::{Engine, engine::general_purpose::STANDARD};
use litepet_core::rules::On;
use reports::{Priority, Reports};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Instant;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pace {
    Rare,
    #[default]
    Normal,
    Often,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub typing: bool,
    pub music: bool,
    pub quiet: bool,
    pub system: bool,
    pub notices: bool,
    pub window: bool,
    pub screenshot: bool,
    pub reflection: bool,
    pub report_secs: u32,
    pub glance_pace: Pace,
    pub focus_minutes: u32,
    pub break_minutes: u32,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            typing: false,
            music: false,
            quiet: true,
            system: true,
            notices: false,
            window: false,
            screenshot: false,
            reflection: false,
            report_secs: 0,
            glance_pace: Pace::Normal,
            focus_minutes: 25,
            break_minutes: 5,
        }
    }
}

#[derive(Default, Debug)]
pub struct Effect {
    pub on: Option<On>,
    pub say: String,
    pub pose: &'static str,
    pub love: f32,
    pub urgent: bool,
}

impl Effect {
    fn bubble(say: impl Into<String>, pose: &'static str) -> Self {
        Self {
            say: say.into(),
            pose,
            ..Self::default()
        }
    }

    fn trigger(on: On) -> Self {
        Self {
            on: Some(on),
            ..Self::default()
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
struct Focus {
    hwnd: isize,
    pid: u32,
    app: String,
    title: String,
}

impl Focus {
    fn describe(&self) -> String {
        format!("{} · {}", self.app, self.title)
            .chars()
            .take(100)
            .collect()
    }
}

#[derive(Default)]
pub struct Runtime {
    pub idle: u64,
    pub quiet: bool,
    pub app: String,
    pub battery: Option<u8>,
    pub charging: bool,
    pub cpu: Option<u8>,
    prefs: Option<Prefs>,
    last_tick: Option<i64>,
    last_alarm: Option<i64>,
    focus: Option<Focus>,
    focus_since: i64,
    music: Music,
    tapping: Tapping,
    presence: Presence,
    system: System,
    reports: Reports,
}

impl Runtime {
    /// May be called each frame. Input rhythm is the only sub-second probe.
    pub fn tick(&mut self, state: &mut State, now: i64, ai_enabled: bool) -> Vec<Effect> {
        let mut out = Vec::new();
        let prefs = state.prefs;
        self.reports.configure(&prefs, ai_enabled, now);
        if self.last_tick != Some(now) || self.prefs != Some(prefs) {
            self.last_tick = Some(now);
            self.prefs = Some(prefs);
            self.idle = platform::idle();
            self.observe_window(prefs, now, &mut out);
            if !self.quiet {
                self.presence
                    .check(state, self.idle, now, &mut self.reports, &mut out);
                self.observe_system(prefs.system, now, &mut out);
                self.music.poll(prefs.music, now, &mut self.reports, &mut out);
            } else {
                self.music = Music::default();
            }
            self.alarms(state, now, &mut out);
        }
        if prefs.typing && !self.quiet {
            if self.tapping.poll(Instant::now()) {
                out.push(Effect::trigger(On::Typing));
            }
        } else {
            self.tapping = Tapping::default();
        }
        out
    }

    fn observe_window(&mut self, prefs: Prefs, now: i64, out: &mut Vec<Effect>) {
        let (fullscreen, focus) = if prefs.quiet || prefs.window {
            platform::foreground(prefs.window)
        } else {
            (false, None)
        };
        self.quiet = prefs.quiet && fullscreen;
        if self.focus != focus {
            self.focus = focus;
            self.focus_since = now;
            self.app.clear();
        }
        if self.app.is_empty()
            && now.saturating_sub(self.focus_since) >= 2
            && let Some(focus) = &self.focus
        {
            self.app = focus.describe();
            out.push(Effect::trigger(On::App));
        }
        self.reports.window(
            self.focus.as_ref(),
            self.focus_since,
            prefs.glance_pace,
            self.idle,
            now,
        );
    }

    /// The alarm clock must still run when desktop observation is suspended.
    pub fn alarms(&mut self, state: &mut State, now: i64, out: &mut Vec<Effect>) {
        if self
            .last_alarm
            .is_some_and(|at| (0..7).contains(&now.saturating_sub(at)))
        {
            for effect in out {
                effect.say.clear();
            }
            return;
        }
        let index = out.len();
        state.due(now, out);
        if let Some(effect) = out.get(index) {
            self.last_alarm = Some(now);
            if effect.on == Some(On::Pomodoro) {
                self.reports.note("主人完成了一个番茄钟", false, now);
            }
        }
    }

    fn observe_system(&mut self, enabled: bool, now: i64, out: &mut Vec<Effect>) {
        if !enabled {
            self.system = System::default();
            self.battery = None;
            self.cpu = None;
            self.charging = false;
        } else if self.system.due(now) {
            let sample = platform::system();
            self.battery = sample.battery;
            self.charging = sample.charging;
            self.cpu = self.system.observe(sample, now, &mut self.reports, out);
        }
    }

    pub fn pose(&self) -> Option<&'static str> {
        if self.quiet {
            None
        } else if self.tapping.active() {
            Some("typing")
        } else if self.music.dancing(self.last_tick.unwrap_or_default()) {
            Some("dance")
        } else {
            None
        }
    }

    pub fn note(&mut self, text: &str, urgent: bool, now: i64) {
        self.reports.note(text, urgent, now);
    }

    pub fn turn_finished(&mut self, started: i64, now: i64) {
        self.reports.turn_finished(started, now);
    }

    /// Consume only when the authorized chat worker is ready to send.
    pub fn take_report(&mut self, state: &State, now: i64) -> Option<Value> {
        if self.quiet || self.idle >= 600 {
            return None;
        }
        self.reports.take(&state.prefs, now)
    }
}

fn image_part(jpeg: &[u8]) -> Value {
    json!({"type":"image_url","image_url":{"url":format!("data:image/jpeg;base64,{}",STANDARD.encode(jpeg))}})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_completion_respects_the_interactions_switch() {
        for notices in [false, true] {
            let mut state = State::default();
            state.prefs.report_secs = 60;
            state.prefs.notices = notices;
            state.toggle(0);
            let mut rt = Runtime::default();
            rt.reports.configure(&state.prefs, true, 0);
            let mut effects = Vec::new();
            rt.alarms(&mut state, 1500, &mut effects);
            assert!(effects[0].urgent);
            assert_eq!(rt.take_report(&state, 1501).is_some(), notices);
        }
    }

    #[test]
    fn concurrent_alarms_are_visible_individually_and_unsent_ones_survive_relaunch() {
        let mut state = State::default();
        state.countdown(1, 100);
        state.add("喝水", 160, 100).unwrap();
        state.add("看向远处", 160, 100).unwrap();
        let mut rt = Runtime::default();
        let mut out = Vec::new();
        rt.alarms(&mut state, 160, &mut out);
        assert_eq!(out.len(), 1);
        assert!(out[0].say.contains("分钟到啦"));
        assert_eq!(state.reminders.len(), 2);
        let mut next = Vec::new();
        rt.alarms(&mut state, 161, &mut next);
        assert!(next.is_empty());
        rt.alarms(&mut state, 167, &mut next);
        assert_eq!(next.len(), 1);
        assert!(next[0].say.contains("喝水"));
        let mut state: State = serde_json::from_value(serde_json::to_value(&state).unwrap()).unwrap();
        let mut fresh = Runtime::default();
        let mut after = Vec::new();
        fresh.alarms(&mut state, 170, &mut after);
        assert_eq!(after.len(), 1);
        assert!(after[0].say.contains("看向远处"));
        assert!(state.reminders.is_empty());
    }
}
