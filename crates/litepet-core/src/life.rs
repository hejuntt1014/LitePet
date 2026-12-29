//! The pet's inner life: needs that drift while the computer is on, a
//! persona the owner gave it, and the affection that grows between them.
//!
//! Nothing here ever punishes: needs freeze while LitePet is closed, a hungry or
//! tired pet only sulks until it is cared for, and affection never drops.
//! Pure data and arithmetic; the controller decides when things happen.

use serde::{Deserialize, Serialize};

/// Longest stretch of time one update may account for. LitePet being closed (or
/// the machine asleep) freezes the pet instead of starving it.
const MAX_STEP_SECS: i64 = 15 * 60;
const FULLNESS_PER_HOUR: f32 = 6.;
const ENERGY_PER_HOUR_AWAKE: f32 = 5.;
const ENERGY_PER_HOUR_ASLEEP: f32 = 28.;
const MOOD_BASELINE: f32 = 62.;
const MOOD_DRIFT_PER_HOUR: f32 = 5.;
const MOOD_HUNGRY_PER_HOUR: f32 = 4.;
pub const SNACK_CAP: u32 = 30;
/// Affection needed for each level (index = level).
const LEVELS: [f32; 6] = [0., 20., 60., 150., 300., 520.];

/// Treats the pet can be fed. Fish is the classic (counted in
/// `Vitals::snacks`); the rest live in `Vitals::treats` by key. Each helps a
/// different need, so feeding picks what she needs most.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Treat {
    Fish,
    Onigiri,
    Milk,
    Cake,
    Candy,
}

pub const TREATS: [Treat; 5] = [
    Treat::Fish,
    Treat::Onigiri,
    Treat::Milk,
    Treat::Cake,
    Treat::Candy,
];

impl Treat {
    pub fn key(self) -> &'static str {
        match self {
            Treat::Fish => "fish",
            Treat::Onigiri => "onigiri",
            Treat::Milk => "milk",
            Treat::Cake => "cake",
            Treat::Candy => "candy",
        }
    }

    pub fn emoji(self) -> &'static str {
        match self {
            Treat::Fish => "🐟",
            Treat::Onigiri => "🍙",
            Treat::Milk => "🥛",
            Treat::Cake => "🍰",
            Treat::Candy => "🍬",
        }
    }

    /// (zh, en) names.
    pub fn name(self) -> (&'static str, &'static str) {
        match self {
            Treat::Fish => ("小鱼干", "dried fish"),
            Treat::Onigiri => ("饭团", "rice ball"),
            Treat::Milk => ("草莓牛奶", "strawberry milk"),
            Treat::Cake => ("小蛋糕", "little cake"),
            Treat::Candy => ("糖果", "candy"),
        }
    }

    /// (fullness, mood, energy, affection) it gives.
    fn effect(self) -> (f32, f32, f32, f32) {
        match self {
            Treat::Fish => (26., 5., 0., 1.5),
            Treat::Onigiri => (40., 3., 0., 1.2),
            Treat::Milk => (12., 4., 18., 1.2),
            Treat::Cake => (14., 14., 0., 2.),
            Treat::Candy => (4., 9., 4., 1.),
        }
    }

    /// How often each kind drops, out of 100.
    fn weight(self) -> f64 {
        match self {
            Treat::Fish => 40.,
            Treat::Onigiri => 15.,
            Treat::Milk => 15.,
            Treat::Cake => 10.,
            Treat::Candy => 20.,
        }
    }

    /// A random kind for a drop, from a roll in [0, 1).
    pub fn roll(roll: f64) -> Treat {
        let mut left = roll.clamp(0., 0.999_999) * TREATS.iter().map(|treat| treat.weight()).sum::<f64>();
        for treat in TREATS {
            if left < treat.weight() {
                return treat;
            }
            left -= treat.weight();
        }
        Treat::Fish
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Vitals {
    pub fullness: f32,
    pub mood: f32,
    pub energy: f32,
    pub affection: f32,
    pub snacks: u32,
    /// Treats other than fish, by `Treat::key`.
    pub treats: std::collections::BTreeMap<String, u32>,
    /// Treats found while playing today (day number, count): a few a day.
    pub found: (i64, u32),
    /// Unix seconds of the last update.
    pub updated_at: i64,
    /// Pats in the current petting streak and when it started; petting has
    /// diminishing returns so a frantic rub doesn't max everything out.
    pub pats: u32,
    pub pats_since: i64,
    pub pokes: u32,
    pub pokes_since: i64,
}

impl Default for Vitals {
    fn default() -> Self {
        Self {
            fullness: 80.,
            mood: 70.,
            energy: 85.,
            affection: 0.,
            snacks: 3,
            treats: std::collections::BTreeMap::new(),
            found: (0, 0),
            updated_at: 0,
            pats: 0,
            pats_since: 0,
            pokes: 0,
            pokes_since: 0,
        }
    }
}

/// How the pet feels overall, from the most pressing need down.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Feeling {
    Sleepy,
    Hungry,
    Grumpy,
    Happy,
    Content,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fed {
    Ate(Treat),
    Full,
    NoSnacks,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Poked {
    Giggle,
    Annoyed,
}

impl Vitals {
    /// Advance the needs to `now`. `asleep` restores energy instead of
    /// spending it. Returns whether anything changed.
    pub fn advance(&mut self, now: i64, asleep: bool) -> bool {
        if self.updated_at == 0 || now <= self.updated_at {
            self.updated_at = now.max(self.updated_at);
            return false;
        }
        let secs = (now - self.updated_at).min(MAX_STEP_SECS);
        self.updated_at = now;
        let hours = secs as f32 / 3600.;
        self.fullness = (self.fullness - FULLNESS_PER_HOUR * hours).clamp(0., 100.);
        self.energy = if asleep {
            self.energy + ENERGY_PER_HOUR_ASLEEP * hours
        } else {
            self.energy - ENERGY_PER_HOUR_AWAKE * hours
        }
        .clamp(0., 100.);
        let toward = MOOD_BASELINE - self.mood;
        let drift = (MOOD_DRIFT_PER_HOUR * hours).min(toward.abs()) * toward.signum();
        self.mood += drift;
        if self.fullness < 25. {
            self.mood -= MOOD_HUNGRY_PER_HOUR * hours;
        }
        // Even a hungry, neglected pet keeps a little cheer: it sulks, it
        // never despairs.
        self.mood = self.mood.clamp(15., 100.);
        true
    }

    pub fn feeling(&self) -> Feeling {
        if self.energy < 18. {
            Feeling::Sleepy
        } else if self.fullness < 25. {
            Feeling::Hungry
        } else if self.mood < 35. {
            Feeling::Grumpy
        } else if self.mood >= 78. {
            Feeling::Happy
        } else {
            Feeling::Content
        }
    }

    /// How many of a treat she has.
    pub fn stash(&self, treat: Treat) -> u32 {
        match treat {
            Treat::Fish => self.snacks,
            other => self.treats.get(other.key()).copied().unwrap_or(0),
        }
    }

    fn set_stash(&mut self, treat: Treat, count: u32) {
        match treat {
            Treat::Fish => self.snacks = count,
            other => {
                self.treats.insert(other.key().to_owned(), count);
            }
        }
    }

    pub fn share_treat(&mut self) -> Option<Treat> {
        let treat = TREATS.into_iter().find(|t| self.stash(*t) > 0)?;
        self.set_stash(treat, self.stash(treat) - 1);
        Some(treat)
    }

    pub fn has_treats(&self) -> bool {
        TREATS.iter().any(|treat| self.stash(*treat) > 0)
    }

    /// Feed her the treat that does her the most good right now.
    pub fn feed(&mut self) -> Fed {
        if !self.has_treats() {
            return Fed::NoSnacks;
        }
        let good = |treat: Treat| {
            let (full, mood, energy, _) = treat.effect();
            full.min(100. - self.fullness) + mood.min(100. - self.mood) + energy.min(100. - self.energy)
        };
        // A full tummy still has room for a sweet, not a meal.
        let stuffed = self.fullness >= 96.;
        let Some(treat) = TREATS
            .into_iter()
            .filter(|treat| self.stash(*treat) > 0 && !(stuffed && treat.effect().0 > 5.))
            .max_by(|a, b| {
                good(*a)
                    .total_cmp(&good(*b))
                    .then(self.stash(*a).cmp(&self.stash(*b)))
            })
        else {
            return Fed::Full;
        };
        self.feed_treat(treat)
    }

    /// A snack chosen by the owner is never swapped for another item.
    pub fn feed_treat(&mut self, treat: Treat) -> Fed {
        if self.stash(treat) == 0 {
            return Fed::NoSnacks;
        }
        let (full, mood, energy, love) = treat.effect();
        if self.fullness >= 96.0 && full > 5.0 {
            return Fed::Full;
        }
        self.set_stash(treat, self.stash(treat) - 1);
        self.fullness = (self.fullness + full).min(100.);
        self.mood = (self.mood + mood).min(100.);
        self.energy = (self.energy + energy).min(100.);
        self.love(love);
        Fed::Ate(treat)
    }

    /// One stroke over the head. Returns whether this one still counted.
    pub fn pat(&mut self, now: i64) -> bool {
        if now - self.pats_since > 10 * 60 {
            self.pats = 0;
            self.pats_since = now;
        }
        self.pats += 1;
        let worth = 1. / (1. + self.pats as f32 * 0.25);
        if worth < 0.12 {
            return false;
        }
        self.mood = (self.mood + 7. * worth).min(100.);
        self.love(0.8 * worth);
        true
    }

    /// A tap on the pet. A few are fun; a barrage is not.
    pub fn poke(&mut self, now: i64) -> Poked {
        if now - self.pokes_since > 8 {
            self.pokes = 0;
            self.pokes_since = now;
        }
        self.pokes += 1;
        if self.pokes > 4 {
            self.mood = (self.mood - 3.).max(15.);
            Poked::Annoyed
        } else {
            self.mood = (self.mood + 1.5).min(100.);
            Poked::Giggle
        }
    }

    /// Something the owner did together with the pet (a chat, an answered
    /// question): a little affection, never more than `amount`.
    pub fn love(&mut self, amount: f32) {
        self.affection += amount.max(0.);
    }

    /// The brain may nudge the mood, within a small range per reply.
    pub fn nudge_mood(&mut self, delta: f32) {
        self.mood = (self.mood + delta.clamp(-3., 3.)).clamp(15., 100.);
    }

    /// A treat dropped (finished work, a lucky find). Returns whether it fit
    /// in the stash.
    pub fn earn(&mut self, treat: Treat) -> bool {
        let before = self.stash(treat);
        self.set_stash(treat, (before + 1).min(SNACK_CAP));
        self.stash(treat) != before
    }

    /// Whether today's lucky finds (while being petted or playing) aren't
    /// used up yet; counts this one.
    pub fn may_find(&mut self, now: i64) -> bool {
        const PER_DAY: u32 = 6;
        let day = now.div_euclid(86_400);
        if self.found.0 != day {
            self.found = (day, 0);
        }
        if self.found.1 >= PER_DAY {
            return false;
        }
        self.found.1 += 1;
        true
    }

    pub fn level(&self) -> usize {
        LEVELS
            .iter()
            .rposition(|need| self.affection >= *need)
            .unwrap_or(0)
    }

    /// Affection needed for the next level (None at the top).
    pub fn next_level_at(&self) -> Option<f32> {
        LEVELS.get(self.level() + 1).copied()
    }

    /// Progress toward the next level in [0, 1] (1 at the top level).
    pub fn level_progress(&self) -> f32 {
        let level = self.level();
        let Some(next) = LEVELS.get(level + 1) else {
            return 1.;
        };
        let floor = LEVELS[level];
        ((self.affection - floor) / (next - floor)).clamp(0., 1.)
    }
}

/// Level names, shared by the UI and the brain's prompt.
pub fn level_name(level: usize) -> (&'static str, &'static str) {
    const NAMES: [(&str, &str); 6] = [
        ("初识", "New friend"),
        ("熟悉", "Familiar"),
        ("亲近", "Close"),
        ("知己", "Best friend"),
        ("家人", "Family"),
        ("灵魂伙伴", "Soulmate"),
    ];
    NAMES[level.min(NAMES.len() - 1)]
}

/// Who the pet is, as the owner described it on first meeting.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Persona {
    pub name: String,
    /// A preset key from [`PERSONALITIES`] or `custom`.
    pub personality: String,
    /// How the pet addresses the owner.
    pub call_user: String,
    pub catchphrase: String,
    /// Free-form background: likes, quirks, story.
    pub notes: String,
}

/// (key, zh label, en label, description for the brain).
pub const PERSONALITIES: [(&str, &str, &str, &str); 5] = [
    (
        "cheerful",
        "元气",
        "Cheerful",
        "元气满满、爱撒娇、对什么都好奇，说话活泼，常用语气词和颜文字",
    ),
    (
        "tsundere",
        "傲娇",
        "Tsundere",
        "嘴硬心软的傲娇，表面嫌弃主人，其实非常在意和关心主人",
    ),
    (
        "gentle",
        "温柔",
        "Gentle",
        "温柔体贴、说话轻声细语，会照顾主人的情绪和作息",
    ),
    (
        "snarky",
        "毒舌",
        "Snarky",
        "机灵毒舌、爱吐槽，但分寸得当，吐槽完会给出真正有用的建议",
    ),
    (
        "calm",
        "沉稳",
        "Calm",
        "沉稳可靠、话不多，像个靠谱的小助手，关键时刻提醒主人",
    ),
];

pub fn personality_text(key: &str) -> Option<&'static str> {
    PERSONALITIES
        .iter()
        .find(|(id, ..)| *id == key)
        .map(|(.., text)| *text)
}
