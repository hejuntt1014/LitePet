//! One choreography queue owns the main pet's attention. A repeated command
//! cannot farm trust while a meal or game is on cooldown.
use super::{Household, Member};
use anyhow::{Context, Result, bail, ensure};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Contact {
    Waiting,
    Active { progress: f32, pass: Option<f32> },
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Feed,
    Share,
    Play,
    Rest,
    Nuzzle,
    Hug,
    Welcome,
    Call,
    Trick(String, u32),
}

impl Kind {
    fn parse(name: &str) -> Result<Self> {
        Ok(match name {
            "feed" => Self::Feed,
            "share" => Self::Share,
            "play" => Self::Play,
            "rest" => Self::Rest,
            "nuzzle" => Self::Nuzzle,
            "hug" => Self::Hug,
            "welcome" => Self::Welcome,
            "call" => Self::Call,
            _ => bail!("未知的互动"),
        })
    }
    fn pose(&self) -> Option<&'static str> {
        match self {
            Self::Feed | Self::Share | Self::Play => Some("offer_paw"),
            Self::Nuzzle => Some("crawl"),
            Self::Hug => Some("hold_companion"),
            Self::Rest => Some("yawn"),
            Self::Welcome | Self::Call => Some("wave"),
            Self::Trick(..) => None,
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Activity {
    pub ids: Vec<String>,
    pub kind: Kind,
    pub started: u64,
    pub bat: u64,
    share_collected: bool,
    pub(super) counted: bool,
}

impl Activity {
    pub fn duration(&self) -> u64 {
        match &self.kind {
            Kind::Play => 5200u64.max(1800 * self.ids.len() as u64),
            Kind::Hug => 3400,
            Kind::Rest => 4000,
            Kind::Nuzzle => 1900,
            Kind::Feed | Kind::Share => 3300,
            Kind::Welcome => 3800,
            Kind::Call => 1500,
            Kind::Trick(_, frames) => u64::from(*frames) * 420,
        }
    }

    pub fn elapsed(&self, now: u64) -> u64 {
        now.saturating_sub(self.started)
    }

    pub fn progress(&self, now: u64) -> f32 {
        (self.elapsed(now) as f32 / self.duration() as f32).min(1.)
    }

    pub fn pass(&self, id: &str, now: u64) -> Option<f32> {
        if self.kind != Kind::Play {
            return None;
        }
        let player = self.ids.iter().position(|x| x == id)?;
        let turns = (self.duration() / 1650).max(self.ids.len() as u64);
        let phase = self.progress(now) * turns as f32;
        if phase.floor() as usize % self.ids.len() != player {
            return None;
        }
        let t = phase.fract();
        let p = (t * std::f32::consts::PI).sin();
        if self.bat > 0 && now.saturating_sub(self.bat) < 350 {
            return Some((p - (now - self.bat) as f32 / 350.).max(0.));
        }
        Some(p)
    }
}

impl Member {
    fn care_due(&self) -> Option<Kind> {
        if !self.outside() || self.stage_secs <= 45 {
            return None;
        }
        if self.active_secs >= self.next_meal {
            Some(Kind::Feed)
        } else if self.active_secs >= self.next_play {
            Some(Kind::Play)
        } else if self.active_secs >= self.next_rest {
            Some(Kind::Rest)
        } else {
            None
        }
    }

    fn count(&mut self, kind: &Kind) -> bool {
        let (count, next, interval) = match kind {
            Kind::Feed | Kind::Share => (&mut self.meals, &mut self.next_meal, 600),
            Kind::Play => (&mut self.games, &mut self.next_play, 300),
            Kind::Rest => (&mut self.rests, &mut self.next_rest, 900),
            _ => return false,
        };
        if self.active_secs < *next {
            return false;
        }
        *count = count.saturating_add(1);
        *next = self.active_secs.saturating_add(interval);
        self.trust_owner = self.trust_owner.saturating_add(1);
        *count == 1
    }
}

impl Household {
    pub fn contact(&self, id: &str, which: &str) -> Contact {
        let which = which.strip_prefix("family.").unwrap_or(which);
        let all = which == "play_all";
        let Ok(kind) = Kind::parse(if all { "play" } else { which }) else {
            return Contact::Done;
        };
        let matches = |a: &Activity| {
            a.kind == kind
                && if all {
                    a.ids.len() > 1
                } else {
                    a.ids.len() == 1 && a.ids[0] == id
                }
        };
        if let Some(a) = self.live.playing.as_ref().filter(|a| matches(a)) {
            if !a.counted {
                return Contact::Waiting;
            }
            let now = self.live.now;
            return Contact::Active {
                progress: a.progress(now),
                pass: a.ids.iter().find_map(|i| a.pass(i, now)),
            };
        }
        if self.live.care.iter().any(matches) {
            Contact::Waiting
        } else {
            Contact::Done
        }
    }

    fn enqueue(&mut self, mut ids: Vec<String>, kind: Kind) -> Result<()> {
        ensure!(
            !ids.is_empty() && ids.iter().all(|id| self.member(id).is_ok_and(Member::outside)),
            "需要小伙伴在场"
        );
        let mut seen = std::collections::BTreeSet::new();
        ids.retain(|id| seen.insert(id.clone()));
        if self
            .live
            .playing
            .iter()
            .chain(self.live.care.iter())
            .any(|c| c.kind == kind && c.ids == ids)
        {
            return Ok(());
        }
        ensure!(self.live.care.len() < 16, "互动安排满了，稍后再来吧");
        self.live.care.push_back(Activity {
            ids,
            kind,
            started: 0,
            bat: 0,
            share_collected: false,
            counted: false,
        });
        self.dispatch();
        Ok(())
    }

    pub(super) fn group(&mut self, ids: Vec<String>) -> Result<()> {
        self.enqueue(ids, Kind::Play)
    }

    pub fn care(&mut self, id: &str, which: &str) -> Result<()> {
        let which = which.strip_prefix("family.").unwrap_or(which);
        if which == "play_all" {
            let all = self.visible();
            ensure!(all.len() >= 2, "需要至少两只小伙伴在场");
            return self.group(all);
        }
        let which = Kind::parse(which)?;
        self.enqueue(vec![id.into()], which)
    }

    pub fn play_trick(&mut self, id: &str, trick: &str) -> Result<()> {
        let f = self.member(id)?;
        let lesson = f.lessons.get(trick).context("还没学会这个本领")?;
        ensure!(
            f.has(&format!("{}-trick-{}", f.prefix(), trick)),
            "本领还没准备好"
        );
        self.enqueue(vec![id.into()], Kind::Trick(trick.into(), lesson.frames))
    }

    pub(super) fn clear_absent(&mut self) {
        let ids = self.visible();
        let present = |a: &Activity| a.ids.iter().all(|i| ids.contains(i));
        self.live.care.retain(present);
        if self.live.playing.as_ref().is_some_and(|a| !present(a)) {
            self.live.playing = None;
            self.live.pose = None;
        }
    }

    pub fn take_share(&mut self) -> bool {
        if let Some(activity) = &mut self.live.playing
            && activity.kind == Kind::Share
            && !activity.share_collected
        {
            activity.share_collected = true;
            return true;
        }
        false
    }

    pub fn cancel_share(&mut self) {
        if self
            .live
            .playing
            .as_ref()
            .is_some_and(|c| c.kind == Kind::Share && !c.counted)
        {
            self.live.playing = None;
            self.live.line = Some("零食袋空啦～".into());
            self.live.pose = None;
        }
    }

    pub fn pat(&mut self, id: &str) {
        if let Some(id) = id.strip_prefix("ball-") {
            if let Some(active) = &mut self.live.playing
                && active.pass(id, self.live.now).is_some()
            {
                active.bat = self.live.now;
            }
            return;
        }
        let Ok(f) = self.member_mut(id) else { return };
        if !f.outside() {
            return;
        }
        if f.active_secs >= f.next_pat {
            f.trust_person = f.trust_person.saturating_add(1);
            f.next_pat = f.active_secs.saturating_add(60);
        }
        let friendly = f
            .wish
            .as_ref()
            .is_some_and(|w| f.trust_person >= w.temperament.warm_after());
        self.live.actors.pat(id, self.live.now, friendly);
    }

    pub(super) fn dispatch(&mut self) {
        let now = self.live.now;
        if self
            .live
            .playing
            .as_ref()
            .is_some_and(|c| c.elapsed(now) >= c.duration())
        {
            self.live.playing = None;
        }
        if self.live.playing.is_none()
            && let Some(mut next) = self.live.care.pop_front()
        {
            next.started = now;
            if next.ids.len() == 1 {
                self.bind(&next.ids[0]);
            }
            self.live.playing = Some(next);
        }
        let Some(activity) = &mut self.live.playing else {
            return;
        };
        if activity.counted || (activity.kind == Kind::Share && !activity.share_collected) {
            return;
        }
        activity.counted = true;
        activity.started = now;
        if let Some(pose) = activity.kind.pose() {
            self.live.pose = Some(pose.into())
        }
        for f in self.members.iter_mut().filter(|f| activity.ids.contains(&f.id)) {
            let first = f.count(&activity.kind);
            let name = f.wish.as_ref().map_or("小伙伴", |w| w.name.as_str());
            match activity.kind {
                Kind::Welcome => {
                    f.first_meeting_pending = false;
                    self.live.line = Some(format!("来认识一下{name}吧～"));
                }
                Kind::Call => {
                    self.live.actors.remove(&f.id);
                    self.live.line = Some(format!("{name}，来我身边～"));
                }
                Kind::Play if activity.ids.len() > 1 => self.live.line = Some("接住啦！一起玩球吧～".into()),
                Kind::Feed | Kind::Share if first => self.live.line = Some(format!("{name}，来尝一口～")),
                Kind::Play if first => self.live.line = Some(format!("{name}，接球！")),
                Kind::Rest if first => self.live.line = Some(format!("嘘，{name}睡着了。")),
                _ => {}
            }
        }
    }

    pub(super) fn care_tick(&mut self, awake: bool, busy: bool) {
        if self.live.last_clock.is_none() {
            self.live.now = self.elapsed().saturating_mul(1000);
        }
        self.dispatch();
        if !awake || busy || self.live.playing.is_some() {
            return;
        }
        let n = self.members.len();
        if let Some(f) = self
            .members
            .iter()
            .find(|m| m.outside() && m.first_meeting_pending)
        {
            let _ = self.enqueue(vec![f.id.clone()], Kind::Welcome);
            return;
        }
        for offset in 0..n {
            let i = (self.live.last_care + offset) % n;
            let f = &self.members[i];
            if let Some(kind) = f.care_due() {
                self.live.last_care = (i + 1) % n;
                let _ = self.enqueue(vec![f.id.clone()], kind);
                return;
            }
        }
    }
}
