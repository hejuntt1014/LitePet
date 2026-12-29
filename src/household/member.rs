//! One animal's persisted story. Time is counted only while its owner is visible.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(super) const FIRST_WISH: u64 = 30 * 60;
pub(super) const WISH_DUE: u64 = 2 * 3600;
pub(super) const CHOICE_TIME: u64 = 10 * 60;
pub(super) const NEXT_ADOPTION: u64 = 6 * 3600;
pub(super) const GROWTH_TIME: u64 = 3 * 3600;

pub(super) fn ticket() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Stage {
    #[default]
    Waiting,
    Wishing,
    Sketching,
    Choosing,
    Preparing,
    Young,
    Growing,
    Adult,
    Deferred,
}

impl Stage {
    pub fn label(self) -> &'static str {
        match self {
            Self::Waiting => "等候心愿",
            Self::Wishing => "许愿中",
            Self::Sketching => "画小像",
            Self::Choosing => "挑选模样",
            Self::Preparing => "准备见面",
            Self::Young => "幼年",
            Self::Growing => "成长中",
            Self::Adult => "成年",
            Self::Deferred => "已暂缓",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Temperament {
    Shy,
    Playful,
    #[default]
    #[serde(other)]
    Curious,
}

impl Temperament {
    pub fn warm_after(self) -> u32 {
        match self {
            Self::Shy => 5,
            Self::Curious => 3,
            Self::Playful => 2,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Shy => "慢热",
            Self::Curious => "好奇",
            Self::Playful => "爱玩",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(super) struct Wish {
    pub name: String,
    pub species: String,
    pub reason: String,
    pub looks: [String; 2],
    pub preferred: usize,
    #[serde(default)]
    pub temperament: Temperament,
}

pub(super) fn clean(text: &str, max: usize) -> Result<String> {
    let s = text.trim();
    ensure!(
        !s.is_empty() && s.chars().count() <= max && !s.chars().any(|c| c.is_control() && c != '\n'),
        "请输入 1 至 {max} 个有效字符"
    );
    Ok(s.to_owned())
}

impl Wish {
    pub fn validate(mut self) -> Result<Self> {
        self.name = clean(&self.name, 32)?;
        self.species = clean(&self.species, 48)?;
        self.reason = clean(&self.reason, 280)?;
        self.looks = [clean(&self.looks[0], 360)?, clean(&self.looks[1], 360)?];
        ensure!(
            self.preferred < 2 && self.looks[0] != self.looks[1],
            "需要两种不同的模样和有效的偏好"
        );
        Ok(self)
    }

    pub fn from_personality(personality: &str) -> Self {
        let (species, name, reason, looks, temperament) = match personality {
            "cheerful" | "snarky" => (
                "小雀",
                "啾啾",
                "我想养一只小雀，我走窗沿，它在旁边一蹦一蹦地陪我。",
                [
                    "肉桂色的小雀，脸颊是奶油色。",
                    "石板灰的小雀，胸前有一块白色羽毛。",
                ],
                Temperament::Playful,
            ),
            "gentle" | "calm" => (
                "小兔",
                "绒绒",
                "我想照顾一只小兔，等它放心了，让它靠着我打盹。",
                ["沙色垂耳兔，鼻尖雪白。", "炭灰色小兔，脚爪是浅色的。"],
                Temperament::Shy,
            ),
            _ => (
                "小猫",
                "糯糯",
                "我想养只小猫，和它一起坐在窗沿上。",
                ["白爪银灰色小猫。", "姜黄色小猫，胸前是奶油色。"],
                Temperament::Curious,
            ),
        };
        Self {
            species: species.into(),
            name: name.into(),
            reason: reason.into(),
            looks: looks.map(str::to_owned),
            preferred: 0,
            temperament,
        }
    }
}

pub(super) const POSES: [(&str, &str, u32); 4] = [
    ("idle", "原地安静站立，轻轻呼吸、眨眼", 4),
    ("move", "按物种自然的步态朝右走或蹦跳，首尾无缝循环", 6),
    ("eat", "低头小口咀嚼，不画食物或餐具", 4),
    ("rest", "放松身体，蜷伏入睡，轻轻呼吸", 4),
];

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(super) struct Lesson {
    pub trick: String,
    pub drawing: String,
    pub frames: u32,
}

impl Lesson {
    pub fn new(trick: &str, drawing: &str, frames: u32) -> Result<Self> {
        ensure!(
            !trick.is_empty()
                && trick.len() <= 36
                && trick
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
                && POSES.iter().all(|(id, ..)| *id != trick),
            "本领标识需要 1 至 36 个小写字母、数字或下划线，且不能与基础动作同名"
        );
        ensure!((2..=8).contains(&frames), "本领需要 2 至 8 帧");
        Ok(Self {
            trick: trick.to_owned(),
            drawing: clean(drawing, 500)?,
            frames,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Batch {
    Wish,
    Looks,
    Birth,
    Growth,
    Lesson(String),
    Repair(String),
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub(super) struct Member {
    pub id: String,
    pub stage: Stage,
    pub active_secs: u64,
    pub stage_secs: u64,
    pub wish: Option<Wish>,
    pub chosen: usize,
    pub drawings: Vec<String>,
    pub paid: bool,
    pub reserved: Option<String>,
    pub lesson: Option<Lesson>,
    pub lessons: BTreeMap<String, Lesson>,
    pub lesson_queue: Vec<Lesson>,
    pub sheltered: bool,
    pub first_meeting_pending: bool,
    pub meals: u32,
    pub games: u32,
    pub rests: u32,
    pub trust_owner: u32,
    pub trust_person: u32,
    pub next_meal: u64,
    pub next_play: u64,
    pub next_rest: u64,
    pub next_pat: u64,
    pub error: Option<String>,
    pub paused: bool,
    pub candidate: Option<String>,
    #[serde(skip)]
    pub manual: Option<Batch>,
}

impl Member {
    pub fn new() -> Self {
        Self {
            id: ticket(),
            ..Default::default()
        }
    }

    pub fn living(&self) -> bool {
        matches!(self.stage, Stage::Young | Stage::Growing | Stage::Adult)
    }

    pub fn outside(&self) -> bool {
        self.living() && !self.sheltered
    }

    pub fn enter(&mut self, stage: Stage) {
        if self.stage != Stage::Deferred && stage != Stage::Deferred {
            self.error = None;
        }
        self.stage = stage;
        self.stage_secs = 0;
        self.manual = None;
    }

    pub fn accept(&mut self, wish: Wish) {
        self.wish = Some(wish);
        self.enter(Stage::Sketching);
    }

    pub fn choose(&mut self, choice: Option<usize>) -> Result<()> {
        ensure!(self.stage == Stage::Choosing, "小像还没准备好");
        let i = choice.unwrap_or_else(|| self.wish.as_ref().map_or(0, |w| w.preferred));
        ensure!(i < 2, "请选择一张小像");
        self.chosen = i;
        self.enter(Stage::Preparing);
        Ok(())
    }

    pub fn revisit(&mut self) -> Result<()> {
        ensure!(self.stage == Stage::Deferred, "已在准备中");
        self.enter(if self.wish.is_none() {
            Stage::Wishing
        } else if self.has("look-0") && self.has("look-1") {
            Stage::Choosing
        } else {
            Stage::Sketching
        });
        self.paused = false;
        Ok(())
    }

    pub fn ready_to_grow(&self) -> bool {
        self.stage == Stage::Young
            && self.outside()
            && self.stage_secs >= GROWTH_TIME
            && self.meals >= 2
            && self.games >= 1
            && self.rests >= 1
            && self.missing().is_none()
            && self.reserved.is_none()
    }

    pub fn advance(&mut self, dt: u64, auto: bool, old_friend: bool) {
        self.active_secs = self.active_secs.saturating_add(dt);
        if !self.sheltered && (auto || self.living() || self.stage == Stage::Choosing) {
            self.stage_secs = self.stage_secs.saturating_add(dt);
        }
        if self.paused || self.reserved.is_some() || self.error.is_some() {
            return;
        }
        match self.stage {
            Stage::Waiting if auto && (old_friend || self.stage_secs >= FIRST_WISH) => {
                self.enter(Stage::Wishing)
            }
            Stage::Choosing if self.stage_secs >= CHOICE_TIME => {
                let _ = self.choose(None);
            }
            Stage::Young if auto && self.ready_to_grow() => {
                self.paid = false;
                self.enter(Stage::Growing);
            }
            _ => {}
        }
    }

    pub fn prefix(&self) -> &'static str {
        if self.stage == Stage::Adult {
            "adult"
        } else {
            "young"
        }
    }

    pub fn has(&self, asset: &str) -> bool {
        self.drawings.iter().any(|done| done == asset)
    }

    pub fn lesson_for(&self, asset: &str) -> Option<&Lesson> {
        let (_, id) = asset.split_once("-trick-")?;
        self.lesson
            .as_ref()
            .filter(|l| l.trick == id)
            .or_else(|| self.lessons.get(id))
    }

    pub fn frames_for(&self, asset: &str) -> u32 {
        if let Some(l) = self.lesson_for(asset) {
            return l.frames;
        }
        POSES
            .iter()
            .find(|(id, ..)| asset.ends_with(&format!("-{id}")))
            .map_or(1, |(_, _, n)| *n)
    }

    pub fn missing(&self) -> Option<String> {
        let prefix = match self.stage {
            Stage::Sketching => {
                return ["look-0", "look-1"]
                    .into_iter()
                    .find(|s| !self.has(s))
                    .map(str::to_owned);
            }
            Stage::Growing if !self.has("adult-portrait") => return Some("adult-portrait".into()),
            Stage::Young | Stage::Adult if self.lesson.is_some() => {
                return self
                    .lesson
                    .as_ref()
                    .map(|l| format!("{}-trick-{}", self.prefix(), l.trick));
            }
            Stage::Preparing | Stage::Young => "young",
            Stage::Growing | Stage::Adult => "adult",
            _ => return None,
        };
        POSES
            .iter()
            .map(|(id, ..)| format!("{prefix}-{id}"))
            .chain(self.lessons.keys().map(|id| format!("{prefix}-trick-{id}")))
            .find(|id| !self.has(id))
    }

    pub fn batch(&self) -> Option<Batch> {
        Some(match self.stage {
            Stage::Wishing => Batch::Wish,
            Stage::Sketching => Batch::Looks,
            Stage::Preparing => Batch::Birth,
            Stage::Growing => Batch::Growth,
            Stage::Young | Stage::Adult => {
                if let Some(l) = &self.lesson {
                    Batch::Lesson(l.trick.clone())
                } else {
                    Batch::Repair(self.missing()?)
                }
            }
            _ => return None,
        })
    }

    pub fn progress(&self) -> (usize, usize) {
        match self.stage {
            Stage::Sketching | Stage::Choosing => {
                (self.drawings.iter().filter(|a| a.starts_with("look-")).count(), 2)
            }
            Stage::Preparing => (
                self.drawings.iter().filter(|a| a.starts_with("young-")).count(),
                4,
            ),
            Stage::Growing => (
                self.drawings.iter().filter(|a| a.starts_with("adult-")).count(),
                5 + self.lessons.len(),
            ),
            _ if self.batch().is_some() => (0, 1),
            _ => (0, 0),
        }
    }

    pub fn requires_slot(&self) -> bool {
        self.lesson
            .as_ref()
            .map_or(!self.paid, |l| !self.lessons.contains_key(&l.trick))
    }

    pub fn reference(&self, asset: &str) -> Option<String> {
        if asset.starts_with("look-") {
            None
        } else if asset.starts_with("young-") || asset == "adult-portrait" {
            Some(format!("look-{}", self.chosen))
        } else {
            Some("adult-portrait".into())
        }
    }

    pub fn received(&mut self, asset: &str) -> Result<()> {
        ensure!(
            self.missing().as_deref() == Some(asset),
            "这张图片对应的阶段已结束"
        );
        self.drawings.push(asset.into());
        self.reserved = None;
        self.candidate = None;
        self.error = None;
        if let Some(lesson) = self.lesson.take() {
            self.lessons.insert(lesson.trick.clone(), lesson);
            self.lesson = (!self.lesson_queue.is_empty()).then(|| self.lesson_queue.remove(0));
            self.manual = None;
        } else {
            self.paid = true;
            if self.missing().is_none() {
                match self.stage {
                    Stage::Sketching => self.enter(Stage::Choosing),
                    Stage::Preparing => {
                        self.first_meeting_pending = true;
                        self.enter(Stage::Young);
                    }
                    Stage::Growing => self.enter(Stage::Adult),
                    _ => self.manual = None,
                }
            }
        }
        Ok(())
    }
}
