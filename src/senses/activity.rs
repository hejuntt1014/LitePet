use super::{Effect, Priority, Reports, State, platform};
use chrono::{Local, Timelike};
use litepet_core::{roam::Rng, rules::On};
use std::{
    collections::VecDeque,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};

const BREAK: u64 = 600;
const STRETCH: i64 = 90 * 60;

#[derive(Default)]
pub(super) struct Presence {
    last: Option<i64>,
    away: u64,
    working: Option<i64>,
    reminded: i64,
}

impl Presence {
    pub(super) fn check(
        &mut self,
        state: &mut State,
        idle: u64,
        now: i64,
        reports: &mut Reports,
        out: &mut Vec<Effect>,
    ) {
        let gap = self.last.replace(now).map_or(0, |last| now.saturating_sub(last));
        if gap < 0 || gap >= BREAK as i64 {
            self.working = None;
        }
        if idle >= BREAK {
            self.working = None;
            self.away = idle;
            return;
        }
        if idle < 5 && self.away >= BREAK {
            let minutes = std::mem::take(&mut self.away) / 60;
            reports.push(
                &format!("主人离开了约 {minutes} 分钟，刚回到电脑前"),
                Priority::Urgent,
                now,
            );
            out.push(Effect::bubble("回来啦！我在这里～", "wave"));
        }
        if self.working.is_none() {
            self.working = Some(now);
            self.reminded = now;
        }
        if idle >= 60 {
            return;
        }
        if now.saturating_sub(self.reminded) >= STRETCH {
            self.reminded = now;
            let minutes = now.saturating_sub(self.working.unwrap_or(now)) / 60;
            reports.push(
                &format!("主人已经连续用了约 {minutes} 分钟电脑"),
                Priority::Normal,
                now,
            );
            out.push(Effect::bubble("一起站起来伸个懒腰吧～", "stretch"));
        }
        let Some(local) = chrono::DateTime::from_timestamp(now, 0).map(|t| t.with_timezone(&Local)) else {
            return;
        };
        if local.hour() >= 23 || local.hour() < 5 {
            let night = (local - chrono::Duration::hours(6))
                .format("%Y-%m-%d")
                .to_string();
            if state.night != night {
                state.night = night;
                reports.push(
                    &format!("已经 {} 了，主人还在电脑前", local.format("%H:%M")),
                    Priority::Normal,
                    now,
                );
                out.push(Effect::bubble("夜深了，早点休息呀。", "yawn"));
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Tapping {
    last: Option<Instant>,
    input: Option<(u32, (i32, i32))>,
    taps: VecDeque<Instant>,
}

impl Tapping {
    pub(super) fn active(&self) -> bool {
        self.taps.len() >= 3
    }

    pub(super) fn poll(&mut self, now: Instant) -> bool {
        if self
            .last
            .is_some_and(|t| now.saturating_duration_since(t) < Duration::from_millis(50))
        {
            return false;
        }
        self.last = Some(now);
        self.observe(now, platform::pulse())
    }

    // Infer a rhythm from fresh input timestamps while the pointer is still.
    // No keyboard hook, key state, or typed character ever enters this process.
    fn observe(&mut self, now: Instant, pulse: Option<(u32, (i32, i32))>) -> bool {
        let was_active = self.active();
        while self
            .taps
            .front()
            .is_some_and(|t| now.saturating_duration_since(*t) > Duration::from_millis(2500))
        {
            self.taps.pop_front();
        }
        if let (Some((stamp, pos)), Some((last, old))) = (pulse, self.input)
            && stamp != last
            && pos == old
        {
            self.taps.push_back(now);
        }
        self.input = pulse;
        !was_active && self.active()
    }
}

#[derive(Default)]
pub(super) struct Music {
    next_poll: i64,
    job: Option<Receiver<Option<String>>>,
    song: Option<String>,
    until: i64,
    next: i64,
    rng: Rng,
}

impl Music {
    pub(super) fn dancing(&self, now: i64) -> bool {
        self.song.is_some() && now < self.until
    }

    pub(super) fn poll(&mut self, enabled: bool, now: i64, reports: &mut Reports, out: &mut Vec<Effect>) {
        if !enabled {
            if self.job.is_some() || self.song.is_some() {
                *self = Self::default();
            }
            return;
        }
        if let Some(job) = self.job.as_ref() {
            match job.try_recv() {
                Err(TryRecvError::Empty) => return,
                result => {
                    self.job = None;
                    self.heard(result.ok().flatten(), now, reports, out);
                }
            }
        }
        if now >= self.next_poll {
            self.next_poll = now.saturating_add(4);
            let (tx, rx) = mpsc::channel();
            let worker = thread::Builder::new()
                .name("litepet-music".into())
                .spawn(move || {
                    let _ = tx.send(platform::song());
                });
            if worker.is_ok() {
                self.job = Some(rx);
            }
        }
    }

    fn heard(&mut self, song: Option<String>, now: i64, reports: &mut Reports, out: &mut Vec<Effect>) {
        let changed = self.song != song;
        self.song = song;
        let Some(name) = self.song.as_deref() else {
            return;
        };
        if !changed && now < self.next {
            return;
        }
        self.until = now.saturating_add(if changed { 9 } else { 6 });
        self.next = now.saturating_add(60 + (self.rng.unit() * 120.) as i64);
        if changed {
            out.push(Effect {
                on: Some(On::Music),
                ..Effect::bubble(format!("♪ {name}"), "dance")
            });
            reports.song(name, now);
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Sample {
    pub battery: Option<u8>,
    pub charging: bool,
    pub times: Option<(u64, u64, u64)>,
}

#[derive(Default)]
pub(super) struct System {
    sampled: Option<i64>,
    last: Sample,
    hot: u8,
    cpu_after: i64,
    battery_after: i64,
}

impl System {
    pub(super) fn due(&self, now: i64) -> bool {
        self.sampled.is_none_or(|t| now < t || now.saturating_sub(t) >= 5)
    }

    pub(super) fn observe(
        &mut self,
        new: Sample,
        now: i64,
        reports: &mut Reports,
        out: &mut Vec<Effect>,
    ) -> Option<u8> {
        if self.sampled.is_some() && !self.last.charging && new.charging {
            out.push(Effect::trigger(On::Charging));
        }
        if let Some(percent) = new.battery.filter(|_| !new.charging) {
            let mut effect = Effect::trigger(On::Battery);
            if percent <= 20 && now >= self.battery_after {
                self.battery_after = now.saturating_add(3600);
                effect.pose = "yawn";
                effect.say = format!("只剩 {percent}% 的电啦，记得插上电源。");
                reports.push(
                    &format!("电脑电量只剩 {percent}%，没有接电源"),
                    Priority::Normal,
                    now,
                );
            }
            out.push(effect);
        }
        let continuous = self
            .sampled
            .replace(now)
            .is_some_and(|at| (1..=15).contains(&now.saturating_sub(at)));
        let load = self
            .last
            .times
            .zip(new.times)
            .filter(|_| continuous)
            .and_then(|(before, after)| {
                let total = after
                    .1
                    .checked_sub(before.1)?
                    .checked_add(after.2.checked_sub(before.2)?)?;
                let idle = after.0.checked_sub(before.0)?;
                (total != 0).then(|| 1.0 - (idle.min(total) as f64 / total as f64))
            });
        self.last = new;
        self.hot = if load.is_some_and(|frac| frac > 0.85) {
            self.hot.saturating_add(1)
        } else {
            0
        };
        if self.hot >= 4 {
            let mut effect = Effect::default();
            if self.hot == 4 {
                effect.on = Some(On::Cpu);
            }
            if now >= self.cpu_after {
                self.cpu_after = now.saturating_add(1800);
                effect.say = "电脑正忙着呢，我安静陪你。".into();
                effect.pose = "waiting";
                reports.push("电脑 CPU 持续高负载", Priority::Normal, now);
            }
            if effect.on.is_some() || !effect.say.is_empty() {
                out.push(effect);
            }
        }
        load.map(|frac| (frac * 100.).round() as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn once_per_night_across_midnight_reset_after_a_real_break() {
        let mut p = Presence::default();
        let mut state = State::default();
        let mut reports = Reports::default();
        let mut out = Vec::new();
        let first = Local
            .with_ymd_and_hms(2026, 12, 28, 23, 50, 0)
            .single()
            .unwrap()
            .timestamp();
        for i in 0..=90 {
            p.check(&mut state, 0, first + 60 * i, &mut reports, &mut out);
        }
        assert_eq!(out.iter().filter(|e| e.pose == "yawn").count(), 1);
        assert_eq!(out.iter().filter(|e| e.pose == "stretch").count(), 1);
        p.check(&mut state, 720, first + 6300, &mut reports, &mut out);
        p.check(&mut state, 0, first + 6301, &mut reports, &mut out);
        p.check(&mut state, 0, first + 6302, &mut reports, &mut out);
        assert_eq!(out.iter().filter(|e| e.pose == "wave").count(), 1);
    }

    #[test]
    fn motion_is_not_typing_and_the_burst_fades() {
        let mut tap = Tapping::default();
        let base = Instant::now();
        for t in 0..6 {
            assert!(!tap.observe(
                base + Duration::from_millis(100 * t),
                Some((t as u32, (t as i32, 0)))
            ));
        }
        let mut began = 0;
        for t in 6..12 {
            if tap.observe(base + Duration::from_millis(100 * t), Some((t as u32, (5, 0)))) {
                began += 1;
            }
        }
        assert_eq!(began, 1);
        tap.observe(base + Duration::from_secs(4), None);
        assert!(!tap.active());
    }

    #[test]
    fn plugged_in_transition_and_sustained_load_only_warn_once() {
        let mut sys = System::default();
        let mut reports = Reports::default();
        let mut out = Vec::new();
        for i in 0..8 {
            let sample = Sample {
                battery: Some(15),
                charging: i >= 3,
                times: Some((10 * i, 60 * i, 40 * i)),
            };
            let cpu = sys.observe(sample, 5 * i as i64, &mut reports, &mut out);
            if i != 0 {
                assert_eq!(cpu, Some(90));
            }
        }
        assert_eq!(out.iter().filter(|e| e.on == Some(On::Charging)).count(), 1);
        assert_eq!(out.iter().filter(|e| e.on == Some(On::Cpu)).count(), 1);
        assert_eq!(out.iter().filter(|e| !e.say.is_empty()).count(), 2);
    }

    #[test]
    fn song_changes_trigger_habits_once_and_pausing_stops_dancing() {
        let mut music = Music::default();
        let mut reports = Reports::default();
        let mut out = Vec::new();
        music.heard(Some("title".into()), 100, &mut reports, &mut out);
        music.heard(Some("title".into()), 101, &mut reports, &mut out);
        assert!(music.dancing(102));
        assert_eq!(out.len(), 1);
        music.heard(None, 103, &mut reports, &mut out);
        assert!(!music.dancing(103));
    }
}
