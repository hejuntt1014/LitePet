//! Display-only routines. Model replies describe a bounded sequence, never code.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

mod catalog;
mod contact;
mod physics;
mod runner;

pub use catalog::Catalog;
pub use runner::{Frame, Runner, Stage};

fn pose_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 36
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Lesson {
    trick: String,
    drawing: String,
    frames: u32,
}

impl Lesson {
    fn valid(&self) -> bool {
        pose_id(&self.trick)
            && !matches!(self.trick.as_str(), "idle" | "move" | "eat" | "rest")
            && !self.drawing.trim().is_empty()
            && self.drawing.chars().count() <= 360
            && !self.drawing.chars().any(|ch| ch.is_control() && ch != '\n')
            && (2..=8).contains(&self.frames)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Target {
    Cursor,
    LeftEdge,
    RightEdge,
    Ahead,
}

impl Target {
    fn key(self) -> &'static str {
        match self {
            Self::Cursor => "cursor",
            Self::LeftEdge => "left_edge",
            Self::RightEdge => "right_edge",
            Self::Ahead => "ahead",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Interaction {
    Call,
    Hug,
    Feed,
    Share,
    Play,
    PlayAll,
    Nuzzle,
    Rest,
}

impl Interaction {
    fn key(self) -> &'static str {
        match self {
            Self::Call => "call",
            Self::Hug => "hug",
            Self::Feed => "feed",
            Self::Share => "share",
            Self::Play => "play",
            Self::PlayAll => "play_all",
            Self::Nuzzle => "nuzzle",
            Self::Rest => "rest",
        }
    }

    fn pose(self) -> &'static str {
        match self {
            Self::Call => "wave",
            Self::Feed | Self::Play | Self::PlayAll | Self::Share => "offer_paw",
            Self::Hug => "hold_companion",
            Self::Nuzzle => "crawl",
            Self::Rest => "yawn",
        }
    }

    fn duration(self) -> u32 {
        match self {
            Self::Call => 1500,
            Self::Play | Self::PlayAll => 5200,
            Self::Hug => 3400,
            Self::Rest => 4000,
            Self::Nuzzle => 1900,
            Self::Feed | Self::Share => 3300,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Step {
    Physics {
        physics: physics::Scene,
    },
    Trick {
        #[serde(flatten)]
        lesson: Lesson,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        owner_pose: Option<String>,
    },
    Together {
        together: Interaction,
    },
    Travel {
        #[serde(rename = "move")]
        pose: String,
        to: Target,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stride: Option<f32>,
    },
    Pose {
        pose: String,
        ms: u32,
    },
    Wait {
        wait_ms: u32,
    },
    Desktop {
        desktop: String,
    },
}

impl Step {
    fn paired(&self) -> bool {
        matches!(
            self,
            Self::Physics { .. } | Self::Trick { .. } | Self::Together { .. }
        )
    }

    fn valid(&self) -> bool {
        match self {
            Self::Physics { physics } => physics.valid(),
            Self::Travel { pose, stride, .. } => {
                pose_id(pose) && stride.is_none_or(|n| (0.05..=4.).contains(&n))
            }
            Self::Pose { pose, ms } => pose_id(pose) && (1..=30_000).contains(ms),
            Self::Trick { lesson, owner_pose } => lesson.valid() && owner_pose.as_deref().is_none_or(pose_id),
            Self::Wait { wait_ms } => (1..=30_000).contains(wait_ms),
            Self::Together { .. } => true,
            Self::Desktop { desktop } => matches!(
                desktop.as_str(),
                "climb" | "hang" | "windows" | "sit" | "peek" | "push" | "chase" | "taskbar" | "hop" | "look"
            ),
        }
    }

    fn duration(&self) -> u32 {
        match self {
            Self::Pose { ms, .. } => *ms,
            Self::Wait { wait_ms } => *wait_ms,
            Self::Together { together } => together.duration(),
            Self::Trick { lesson, .. } => lesson.frames * 420,
            Self::Physics { physics } => physics.beats.iter().map(|b| b.ms).sum::<u32>() + 420,
            Self::Desktop { .. } | Self::Travel { .. } => 0,
        }
    }
}

fn partner_pose<'a>(lesson: &Lesson, pose: Option<&'a str>) -> &'a str {
    pose.unwrap_or(match lesson.trick.as_str() {
        "paw" => "offer_paw",
        "wash_face" => "wash_face",
        _ => "idle",
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Behavior {
    pub label: String,
    #[serde(default)]
    pub needs_companion: bool,
    steps: Vec<Step>,
    #[serde(default)]
    updated_at: i64,
}

impl Behavior {
    fn normalize(mut self) -> Option<Self> {
        self.label = self.label.trim().to_owned();
        if self.label.is_empty()
            || self.label.chars().count() > 32
            || self.label.chars().any(char::is_control)
            || !(1..=16).contains(&self.steps.len())
            || !self.steps.iter().all(Step::valid)
            || self.steps.iter().map(Step::duration).sum::<u32>() > 180_000
        {
            return None;
        }
        self.needs_companion |= self.steps.iter().any(Step::paired);
        Some(self)
    }

    pub fn owner_drawings(&self) -> Vec<&str> {
        let mut poses: Vec<&str> = Vec::new();
        for step in &self.steps {
            match step {
                Step::Physics { physics } => {
                    poses.extend(physics.beats.iter().filter_map(|b| b.owner_pose.as_deref()))
                }
                Step::Pose { pose, .. } | Step::Travel { pose, .. } => poses.push(pose),
                Step::Trick { lesson, owner_pose } => poses.push(partner_pose(lesson, owner_pose.as_deref())),
                Step::Together { together } => {
                    poses.push(together.pose());
                    if *together == Interaction::Share {
                        poses.push("eat");
                    }
                }
                _ => {}
            }
        }
        let mut seen = BTreeSet::new();
        poses.retain(|pose| !matches!(*pose, "idle" | "run") && seen.insert(*pose));
        poses
    }

    fn lessons(&self) -> Vec<&Lesson> {
        let mut lessons = Vec::new();
        for step in &self.steps {
            match step {
                Step::Trick { lesson, .. } => lessons.push(lesson),
                Step::Physics { physics } => {
                    lessons.extend(physics.beats.iter().filter_map(|b| match &b.companion_pose {
                        Some(physics::BuddyPose::Trick(lesson)) => Some(lesson),
                        _ => None,
                    }));
                }
                _ => {}
            }
        }
        let mut seen = BTreeSet::new();
        lessons.retain(|lesson| seen.insert(&lesson.trick));
        lessons
    }
}

pub fn contract() -> &'static str {
    r#"
可在 behaviors 里编排可重复的桌面玩法。例 {"behaviors":{"visit":{"label":"悄悄靠近","steps":[{"move":"run","to":"cursor","stride":0.45},{"wait_ms":350},{"pose":"wave","ms":900}]}},"emote":"visit"}。ID 用小写字母、数字或下划线，最多 32 字符。同 ID 更新，{"off":true} 暂停，{"steps":[]} 遗忘自创玩法。emote 可立即表演，rules.play 可引用玩法 ID。每套 1–16 步，单步 1–30000 毫秒，优先复用现有姿势。move 选 run 或已学的姿势，to 选 cursor、ahead、left_edge、right_edge，stride 是每轮前进的身宽数（0.05–4）。{"desktop":"climb"} 只调用已开启的 climb、hang、windows、sit、peek、push、chase、taskbar、hop、look。
小伙伴出场时可写 needs_companion:true。{"together":"hug"} 可选 call、hug、nuzzle、feed、share、play、play_all（至少两只小伙伴）、rest。{"trick":"paw","drawing":"伸出前爪碰手，停一下再收回","frames":4,"owner_pose":"offer_paw"} 让它学一个 2–8 帧动作，你同时做 owner_pose。
双人位移例 {"physics":{"beats":[{"actor":"companion","ms":500,"motion":{"op":"attach","at":"shoulder"},"companion_pose":"move"},{"actor":"owner","ms":900,"motion":{"op":"place","offset":[0.4,0]},"owner_pose":"run"},{"actor":"companion","ms":600,"motion":{"op":"release"},"arc":0.3}]}}。每段最多 32 拍、120 秒。touch 到达对方 at，attach 持续跟随，contact 选自己的接触点，均可用 feet、belly、back、hand、elbow、shoulder、head 或 [朝前半身宽数,向上身高数]。禁止互相绑定。place 的 offset 从自身起点算 [朝前身高数,向上身高数]（各±2），arc 为抛物线高度（0–1.5），hold 原地等候，release 归位。可选 owner_frame 固定某帧（从 0 起），companion_pose 用 idle、move、eat、rest 或包含 trick、drawing、frames 的对象。不能用脚本。 "#
}

#[cfg(test)]
mod tests;
