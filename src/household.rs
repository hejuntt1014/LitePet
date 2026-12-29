//! One household per main pet. Member IDs route drawings, care and desktop
//! actors. Network, global allowances and window creation belong to the host.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, path::Path};

#[path = "household/actions.rs"]
mod actions;
#[path = "household/art.rs"]
mod art;
#[path = "household/care.rs"]
mod care;
#[path = "household/jobs.rs"]
mod jobs;
#[path = "household/member.rs"]
mod member;
#[path = "household/motion.rs"]
mod motion;

pub use care::Contact;
pub use jobs::Job;
use member::{Lesson, Member, NEXT_ADOPTION, Stage, WISH_DUE, Wish, ticket};
pub use motion::Frame;

/// CPU-intensive image processing happens on a worker. The associated
/// claim must still be current before any output can reach this pet's folder.
pub struct Artwork {
    nonce: String,
    picture: art::Prepared,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Household {
    members: Vec<Member>,
    pause_adoptions: bool,
    pause_drawings: bool,
    adoption_ticket: Option<String>,
    considering: bool,
    next_adoption: u64,
    selected: String,
    #[serde(skip)]
    live: Runtime,
}

#[derive(Clone, Debug, Default)]
struct Runtime {
    ready: bool,
    partner: String,
    personality: String,
    last_job: usize,
    issued: Option<jobs::Claim>,
    last_care: usize,
    care: VecDeque<care::Activity>,
    playing: Option<care::Activity>,
    now: u64,
    last_clock: Option<u64>,
    line: Option<String>,
    pose: Option<String>,
    actors: motion::Stage,
    artwork: art::Cache,
}

impl Household {
    fn member(&self, id: &str) -> Result<&Member> {
        self.members
            .iter()
            .find(|f| f.id == id)
            .context("找不到这只小伙伴")
    }

    fn member_mut(&mut self, id: &str) -> Result<&mut Member> {
        self.members
            .iter_mut()
            .find(|f| f.id == id)
            .context("找不到这只小伙伴")
    }

    fn elapsed(&self) -> u64 {
        self.members.first().map_or(0, |f| f.active_secs)
    }

    fn ensure_first(&mut self) {
        if self.members.is_empty() {
            self.members.push(Member::new())
        }
    }

    fn auto(&self) -> bool {
        self.live.ready && !self.pause_drawings
    }

    fn can_adopt(&self) -> bool {
        self.auto()
            && !self.pause_adoptions
            && self.members.iter().all(Member::living)
            && self.members.iter().any(|m| m.stage == Stage::Adult)
            && self.elapsed() >= self.next_adoption
    }

    fn postpone_adoption(&mut self) {
        self.adoption_ticket = None;
        self.considering = false;
        self.next_adoption = self.elapsed().saturating_add(NEXT_ADOPTION);
    }

    fn adopt(&mut self, token: &str, wish: Wish) -> Result<()> {
        ensure!(
            self.can_adopt() && self.adoption_ticket.as_deref() == Some(token),
            "这张领养票已失效"
        );
        self.postpone_adoption();
        let mut f = Member::new();
        self.selected = f.id.clone();
        self.live.line = Some(wish.reason.clone());
        f.accept(wish);
        self.members.push(f);
        Ok(())
    }

    /// Tick only on the active pet's visible clock. Discard suspension gaps.
    pub fn tick(
        &mut self,
        seconds: u64,
        ready: bool,
        awake: bool,
        busy: bool,
        old_friend: bool,
        personality: &str,
    ) {
        self.ensure_first();
        self.live.ready = ready;
        if self.live.personality != personality {
            personality.clone_into(&mut self.live.personality)
        }
        let dt = if seconds <= 12 { seconds } else { 0 };
        let auto = self.auto();
        for f in &mut self.members {
            f.advance(dt, auto, old_friend);
            if awake
                && f.stage == Stage::Wishing
                && !f.paused
                && auto
                && f.active_secs >= WISH_DUE
                && f.stage_secs >= 120
                && f.reserved.is_none()
                && f.manual.is_none()
            {
                let wish = Wish::from_personality(personality);
                self.live.line = Some(wish.reason.clone());
                f.accept(wish);
            }
        }
        if self.considering && self.live.issued.is_none() {
            // A previous process may have delivered a billable request.
            self.postpone_adoption();
        }
        if self.can_adopt() {
            self.adoption_ticket.get_or_insert_with(ticket);
        } else if !ready || self.pause_adoptions || self.pause_drawings {
            self.adoption_ticket = None;
        }
        self.care_tick(awake, busy);
    }

    /// First visible member is the active partner in paired routines.
    pub fn visible(&self) -> Vec<String> {
        let mut ids = self
            .members
            .iter()
            .filter(|f| f.outside())
            .map(|f| f.id.clone())
            .collect::<Vec<_>>();
        if let Some(i) = ids
            .iter()
            .position(|id| *id == self.live.partner)
            .or_else(|| ids.iter().position(|id| *id == self.selected))
        {
            ids.swap(0, i)
        }
        ids
    }

    pub fn bind(&mut self, id: &str) -> bool {
        if self.member(id).is_ok_and(Member::outside) {
            id.clone_into(&mut self.live.partner);
            true
        } else {
            false
        }
    }

    pub fn take_line(&mut self) -> Option<String> {
        self.live.line.take()
    }
    pub fn take_pose(&mut self) -> Option<String> {
        self.live.pose.take()
    }

    pub fn pending_trick(&self, id: &str, trick: &str) -> bool {
        self.member(id).is_ok_and(|f| {
            f.error.is_none()
                && !f.paused
                && f.outside()
                && f.lesson
                    .iter()
                    .chain(f.lesson_queue.iter())
                    .any(|l| l.trick == trick)
        })
    }

    /// Routines may ask repeatedly during preflight. Only a missing trick
    /// queues work. Queue entries belong to the animal, never to a shared move.
    pub fn teach(&mut self, id: &str, trick: &str, drawing: &str, frames: u32) -> Result<bool> {
        let lesson = Lesson::new(trick, drawing, frames)?;
        let f = self.member(id)?;
        ensure!(f.outside(), "先叫小伙伴出来");
        if f.has(&format!("{}-trick-{trick}", f.prefix())) {
            return Ok(true);
        }
        ensure!(self.auto(), "请先允许自主进化和小伙伴绘图");
        ensure!(!f.paused && f.error.is_none(), "请在小伙伴页面继续绘图");
        ensure!(
            matches!(f.stage, Stage::Young | Stage::Adult),
            "等小伙伴长大再教新本领吧"
        );
        if !self.pending_trick(id, trick) {
            let f = self.member_mut(id)?;
            if f.lesson.is_none() {
                f.lesson = Some(lesson);
            } else {
                ensure!(f.lesson_queue.len() < 16, "本轮要学的本领太多了");
                f.lesson_queue.push(lesson);
            }
        }
        Ok(false)
    }

    pub fn snapshot(&self, dir: &Path) -> serde_json::Value {
        self.view(dir)
    }
}

#[cfg(test)]
#[path = "household/tests.rs"]
mod tests;
