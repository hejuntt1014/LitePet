//! A runner is transient and belongs to exactly one pet, look and partner.
//! Emit side effects once at step boundaries, then sample the two tracks on a single clock.
use super::contact::Paw;
use super::physics::{self, BuddyPose, Clip, Rig};
use super::{Behavior, Interaction, Lesson, Step, partner_pose};
use crate::evolution::Evolution;
use crate::household::{Contact, Household};
use crate::playground::{PlayPrefs, Playground};
use anyhow::{Context, Result, ensure};
use litepet_core::{
    art::{Book, H, W},
    world::Ground,
};
use std::collections::VecDeque;
use std::time::Duration;

pub struct Stage<'a> {
    pub playground: &'a mut Playground,
    pub prefs: &'a PlayPrefs,
    pub house: &'a mut Household,
    pub width: f32,
    pub allow_drawing: bool,
    pub evolution: &'a mut Evolution,
    pub book: &'a Book,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    /// Empty lets the desktop supply the pose during a game or a wait.
    pub pose: String,
    pub hold: Option<u32>,
    /// Horizontal mirror. Dedicated left/right run strips never need mirroring.
    pub left: Option<bool>,
    /// Apply only to the painted body, never the simulated ground contact.
    pub offset: [f32; 2],
}

enum Asset {
    Owner(String),
    Partner(Lesson),
}

enum Phase {
    Pose(String, u32),
    Wait(u32),
    Travel(String),
    Desktop { window: bool },
    Together(Interaction),
    Trick(Lesson, Option<String>, Option<Paw>),
    Physics(Clip),
}

pub struct Runner {
    pub id: String,
    pub member: Option<String>,
    paired: bool,
    bound: bool,
    assets: VecDeque<Asset>,
    waiting: bool,
    steps: VecDeque<Step>,
    phase: Option<Phase>,
    elapsed: Duration,
    played: Duration,
}

impl Stage<'_> {
    fn pose(&self, name: &str, facing: Option<bool>) -> Frame {
        let id = if name == "run" {
            if facing.unwrap_or_else(|| self.playground.left()) {
                "left"
            } else {
                "right"
            }
        } else if self.book.0.contains_key(name) {
            name
        } else {
            match name {
                "offer_paw" | "hold_companion" => "wave",
                "wash_face" | "crawl" => "think",
                _ => name,
            }
        };
        Frame {
            pose: self.book.actual(id).to_owned(),
            left: if matches!(id, "left" | "right") {
                Some(false)
            } else {
                facing
            },
            ..Frame::default()
        }
    }

    fn frames(&self, pose: &str) -> u32 {
        self.book.0.get(pose).map_or(1, |clip| clip.len().max(1))
    }

    fn geometry(&self, member: &str) -> Result<physics::Stage> {
        let home = self.house.home(member, self.width).context("小伙伴不在身边")?;
        let size = self.house.size(member, self.width).context("小伙伴不在身边")?;
        let (_, _, body, _) = self.playground.scene();
        let screen = self.playground.current_work();
        let bounds = (screen.width() > 0. && screen.height() > 0.).then_some([
            screen.left - body.x,
            screen.top - body.y,
            screen.right - body.x,
            screen.bottom - body.y,
        ]);
        let (half, height) = self.playground.body_size();
        Ok(physics::Stage {
            home,
            bounds,
            rigs: [
                Rig {
                    half: half.max(self.width * 0.15),
                    height: height.max(self.width * 0.3),
                },
                Rig {
                    half: 0.38 * size,
                    height: 0.8 * size * H as f32 / W as f32,
                },
            ],
        })
    }

    fn paired_frame(&mut self, member: &str, sample: physics::Sample<'_>) -> Frame {
        let buddy = match sample.companion_pose {
            BuddyPose::Basic(name) => name,
            BuddyPose::Trick(lesson) => &lesson.trick,
        };
        // Household positions are relative to the final owner window, including its offset.
        self.house.direct(
            member,
            buddy,
            sample.companion[0] - sample.owner[0],
            sample.companion[1] - sample.owner[1],
            !sample.facing_left,
            u64::from(sample.elapsed),
        );
        let mut frame = self.pose(sample.owner_pose, Some(sample.facing_left));
        frame.offset = sample.owner;
        frame.hold = sample.owner_frame.map(|i| i.min(self.frames(&frame.pose) - 1));
        frame
    }

    fn together(&self, member: &str, event: Interaction, t: f32, pass: Option<f32>) -> Result<Frame> {
        let home = self.house.home(member, self.width).context("小伙伴不在身边")?;
        let name = if event == Interaction::Share && t > 0.54 {
            "eat"
        } else {
            event.pose()
        };
        let mut frame = self.pose(name, Some(home[0] < 0.));
        let reach = match event {
            Interaction::Play | Interaction::PlayAll => 1. - pass.unwrap_or_default().clamp(0., 1.),
            Interaction::Hug => (t.min(1. - t) / 0.18).min(1.),
            _ => (4. * t.min(1. - t)).min(1.),
        };
        if matches!(name, "offer_paw" | "hold_companion" | "crawl") {
            frame.hold = Some((reach * (self.frames(&frame.pose) / 2) as f32).round() as u32);
        }
        Ok(frame)
    }

    fn trick(
        &mut self,
        member: &str,
        lesson: &Lesson,
        owner_pose: Option<&str>,
        paw: Option<Paw>,
        ms: u32,
    ) -> Result<Frame> {
        let [mut x, mut y] = self.house.home(member, self.width).context("小伙伴不在身边")?;
        let left = x < 0.;
        let mut frame = self.pose(partner_pose(lesson, owner_pose), Some(left));
        let n = self.frames(&frame.pose);
        let cycle = (ms as f32 / (lesson.frames * 210) as f32).fract();
        if let Some(paw) = paw {
            let reach = (4. * cycle.min(1. - cycle)).min(1.);
            x += reach * (paw.target[0] - x);
            y += reach * (paw.target[1] - y);
            frame.hold = Some((reach * paw.frame.min(n - 1) as f32).round() as u32);
        } else if frame.pose != "idle" {
            frame.hold = Some(((cycle * n as f32) as u32).min(n - 1));
        }
        // Direct tracks use 160 ms per cell, paired lessons use 210 ms per cell.
        self.house
            .direct(member, &lesson.trick, x, y, !left, u64::from(ms) * 160 / 210);
        Ok(frame)
    }
}

impl Asset {
    fn waiting(&self, stage: &Stage<'_>, id: &str) -> bool {
        match self {
            Self::Owner(name) => !stage.book.0.contains_key(name) && stage.evolution.pending(name),
            Self::Partner(lesson) => stage.house.pending_trick(id, &lesson.trick),
        }
    }

    fn acquire(&self, stage: &mut Stage<'_>, id: &str) {
        match self {
            Self::Owner(name) if !stage.book.0.contains_key(name) && stage.evolution.known(name) => {
                stage.evolution.request(name, stage.book);
            }
            Self::Partner(lesson) => {
                // A paused or unavailable drawing service leaves the companion's local pose in use.
                let _ = stage
                    .house
                    .teach(id, &lesson.trick, &lesson.drawing, lesson.frames);
            }
            _ => {}
        }
    }
}

impl Runner {
    pub(super) fn new(id: &str, item: Behavior, member: Option<&str>) -> Result<Self> {
        let member = member.filter(|id| !id.is_empty()).map(str::to_owned);
        ensure!(!item.needs_companion || member.is_some(), "请先让小伙伴出场");
        let assets = item
            .owner_drawings()
            .into_iter()
            .map(|s| Asset::Owner(s.to_owned()))
            .chain(item.lessons().into_iter().cloned().map(Asset::Partner))
            .collect();
        Ok(Self {
            id: id.to_owned(),
            member,
            paired: item.needs_companion,
            bound: false,
            assets,
            waiting: false,
            steps: item.steps.into(),
            phase: None,
            elapsed: Duration::ZERO,
            played: Duration::ZERO,
        })
    }

    fn prepare(&mut self, stage: &mut Stage<'_>) -> Result<bool> {
        if !self.bound {
            self.paired |= stage.evolution.needs_companion(&self.id)
                || self.assets.iter().any(
                    |asset| matches!(asset, Asset::Owner(name) if stage.evolution.needs_companion(name)),
                );
            if self.paired {
                let id = self.member.as_deref().context("请先让小伙伴出场")?;
                ensure!(stage.house.bind(id), "请先让小伙伴出场");
                if self.steps.iter().any(|step| {
                    matches!(
                        step,
                        Step::Together {
                            together: Interaction::PlayAll
                        }
                    )
                }) {
                    ensure!(stage.house.visible().len() >= 2, "需要至少两只小伙伴在场");
                }
            } else {
                self.member = None;
            }
            self.bound = true;
        }
        if let Some(id) = &self.member {
            ensure!(stage.house.size(id, stage.width).is_some(), "小伙伴已回窝");
        }
        let id = self.member.as_deref().unwrap_or_default();
        while let Some(asset) = self.assets.front() {
            // The host reserves credit before dispatch. Using the final credit
            // must not cut short the job that just started.
            if !stage.allow_drawing && !self.waiting {
                self.assets.clear();
                break;
            }
            if !self.waiting && !asset.waiting(stage, id) {
                asset.acquire(stage, id);
            }
            if asset.waiting(stage, id) {
                self.waiting = true;
                ensure!(self.elapsed.as_secs() < 180, "动作还在准备中，请稍后再试");
                return Ok(false);
            }
            self.assets.pop_front();
            self.waiting = false;
            self.elapsed = Duration::ZERO;
        }
        Ok(true)
    }

    pub fn play(&mut self, dt: f32, mut stage: Stage<'_>) -> Result<Option<Frame>> {
        ensure!(
            dt.is_finite() && dt >= 0. && stage.width.is_finite() && stage.width > 0.,
            "无法取得桌面尺寸或时间"
        );
        let delta = Duration::from_secs_f32(dt.min(300.));
        self.elapsed += delta;
        if !self.prepare(&mut stage)? {
            return Ok(Some(stage.pose("waiting", None)));
        }
        self.played += delta;
        let member = self.member.as_deref().unwrap_or_default();
        if self.played.as_secs() >= 240 {
            if matches!(self.phase, Some(Phase::Travel(_) | Phase::Desktop { .. })) {
                stage.playground.action("stop", stage.prefs);
            }
            anyhow::bail!("这次表演时间太长了");
        }
        let mut carry = Duration::ZERO;
        loop {
            if self.phase.is_none() {
                if self.steps.front().is_some_and(|s| {
                    s.paired()
                        && !matches!(
                            s,
                            Step::Together {
                                together: Interaction::Call
                            }
                        )
                }) && !stage.house.meet(member, stage.width)
                {
                    ensure!(self.elapsed.as_secs() < 15, "这里够不到小伙伴");
                    return Ok(Some(stage.pose("wave", None)));
                }
                let Some(step) = self.steps.pop_front() else {
                    return Ok(None);
                };
                self.elapsed = if matches!(step, Step::Wait { .. } | Step::Pose { .. }) {
                    carry
                } else {
                    Duration::ZERO
                };
                self.phase = Some(Phase::begin(step, &mut stage, member)?);
            }
            let Some(phase) = self.phase.as_ref() else {
                return Ok(None);
            };
            let ms = self.elapsed.as_millis().min(u128::from(u32::MAX)) as u32;
            let (frame, done) = phase.sample(&mut stage, member, ms)?;
            if !done {
                return Ok(Some(frame));
            }
            // Timed poses share the clock across a dropped render frame. A new
            // desktop action or interaction always gets its own first frame.
            carry = match phase {
                Phase::Wait(duration) | Phase::Pose(_, duration) => self
                    .elapsed
                    .saturating_sub(Duration::from_millis(u64::from(*duration))),
                _ => Duration::ZERO,
            };
            self.phase = None;
            self.elapsed = Duration::ZERO;
        }
    }
}

impl Phase {
    fn begin(step: Step, stage: &mut Stage<'_>, member: &str) -> Result<Self> {
        Ok(match step {
            Step::Pose { pose, ms } => Self::Pose(pose, ms),
            Step::Wait { wait_ms } => Self::Wait(wait_ms),
            Step::Physics { physics } => Self::Physics(
                Clip::compile(physics, stage.geometry(member)?).context("这里没有足够的空间表演")?,
            ),
            Step::Together { together } => {
                stage.house.care(member, together.key())?;
                Self::Together(together)
            }
            Step::Trick { lesson, owner_pose } => {
                let paw = if lesson.trick == "paw" {
                    let geometry = stage.geometry(member)?;
                    let pose = partner_pose(&lesson, owner_pose.as_deref());
                    Some(Paw::measure(
                        stage.book,
                        pose,
                        stage.width,
                        geometry.home,
                        geometry.rigs,
                    ))
                } else {
                    None
                };
                Self::Trick(lesson, owner_pose, paw)
            }
            Step::Travel { pose, to, stride } => {
                let window = matches!(stage.playground.scene().3, Some(Ground::Window(_)));
                let speed = if stage.evolution.has_motion(&pose) {
                    stage
                        .evolution
                        .stride(&pose, window)
                        .context("这个姿势在这里走不了")?
                } else {
                    1.
                };
                let stride = stride.unwrap_or(speed);
                ensure!((0.05..=4.).contains(&stride), "步幅超出范围");
                stage.playground.travel(to.key(), stride);
                ensure!(!stage.playground.arrived(), "这里还不能走动");
                Self::Travel(pose)
            }
            Step::Desktop { desktop } => {
                ensure!(
                    stage.playground.try_action(&desktop, stage.prefs),
                    "这个桌面玩法暂时不可用"
                );
                Self::Desktop {
                    window: desktop == "windows",
                }
            }
        })
    }

    fn sample(&self, stage: &mut Stage<'_>, member: &str, ms: u32) -> Result<(Frame, bool)> {
        if ms >= 60_000 && matches!(self, Self::Travel(_) | Self::Desktop { .. }) {
            stage.playground.action("stop", stage.prefs);
            anyhow::bail!("这一步暂时做不了");
        }
        Ok(match self {
            Self::Wait(until) => (Frame::default(), ms >= *until),
            Self::Pose(pose, until) => (stage.pose(pose, None), ms >= *until),
            Self::Travel(pose) => {
                let frame = if pose == "run" || !stage.book.0.contains_key(pose) {
                    Frame::default()
                } else {
                    stage.pose(pose, Some(stage.playground.left()))
                };
                (frame, ms > 0 && stage.playground.arrived())
            }
            Self::Desktop { window } => {
                let done = ms > 0 && !stage.playground.busy();
                ensure!(
                    !done || !window || matches!(stage.playground.scene().3, Some(Ground::Window(_))),
                    "没找到适合停留的窗沿"
                );
                (Frame::default(), done)
            }
            Self::Together(event) => match stage.house.contact(member, event.key()) {
                Contact::Waiting => (stage.pose("waiting", None), false),
                Contact::Active { progress, pass } => {
                    (stage.together(member, *event, progress, pass)?, false)
                }
                Contact::Done => (Frame::default(), true),
            },
            Self::Trick(lesson, pose, paw) => {
                let duration = lesson.frames * 420;
                (
                    stage.trick(member, lesson, pose.as_deref(), *paw, ms.min(duration))?,
                    ms >= duration,
                )
            }
            Self::Physics(clip) => (stage.paired_frame(member, clip.sample(ms)), clip.finished(ms)),
        })
    }
}
