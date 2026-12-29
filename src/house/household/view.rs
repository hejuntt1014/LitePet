//! The household page is a read-only projection of the active pet. Requests
//! carry the original ticket through confirmation, even as the clock advances.
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct View {
    pub id: String,
    pub name: String,
    pub chat_ready: bool,
    pub image_ready: bool,
    pub auto_draw: bool,
    pub remaining: Option<u64>,
    pub household: Roster,
    pub routines: Vec<Routine>,
    pub portrait: String,
    pub idle: String,
    pub moves: Vec<Pose>,
    pub prefs: Prefs,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Pose {
    pub id: String,
    pub frames: usize,
}

#[derive(Deserialize)]
pub(super) struct Prefs {
    pub show: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Self { show: true }
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Roster {
    pub members: Vec<Member>,
    pub selected: String,
    pub ready: bool,
    pub auto: bool,
    pub more: bool,
    pub first: u64,
    pub choice: u64,
    pub considering: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Routine {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    pub needs_companion: bool,
    pub bundled: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Member {
    pub id: String,
    pub stage: String,
    pub label: String,
    pub elapsed: u64,
    pub active: u64,
    pub living: bool,
    pub outside: bool,
    pub wish: Option<Wish>,
    pub stats: Stats,
    pub portrait: Option<String>,
    pub looks: Option<[Option<String>; 2]>,
    pub batch: Batch,
    pub tricks: Vec<Trick>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Wish {
    pub name: String,
    pub species: String,
    pub reason: String,
    pub looks: [String; 2],
    pub preferred: usize,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Trick {
    pub trick: String,
    pub drawing: String,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Stats {
    pub meals: u64,
    pub games: u64,
    pub rests: u64,
    pub owner: u64,
    pub human: u64,
    pub warm: u64,
    pub can_grow: bool,
    pub growth: u64,
    pub damaged: bool,
    pub temperament: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Batch {
    pub done: u64,
    pub total: u64,
    pub busy: bool,
    pub manual: bool,
    pub paused: bool,
    pub interrupted: bool,
    pub slot: bool,
    pub error: Option<String>,
    pub preview: Option<String>,
    pub lesson: Option<String>,
    pub queued: u64,
    pub asset: Option<String>,
}

pub(super) fn duration(seconds: u64) -> String {
    let minutes = seconds / 60;
    match (minutes / 60, minutes % 60) {
        (0, 0) => "不到 1 分钟".into(),
        (0, m) => format!("{m} 分钟"),
        (h, 0) => format!("{h} 小时"),
        (h, m) => format!("{h} 小时 {m} 分钟"),
    }
}

impl Member {
    pub fn name(&self) -> &str {
        self.wish.as_ref().map_or("新伙伴", |w| w.name.as_str())
    }

    pub fn can_teach(&self) -> bool {
        self.outside && matches!(self.stage.as_str(), "adult" | "young") && self.batch.total == 0
    }

    pub fn has_trick(&self, id: &str) -> bool {
        self.tricks.iter().any(|t| t.trick == id)
    }

    pub fn new_trick(&self) -> String {
        let mut i = 1;
        while self.has_trick(&format!("custom_{i}")) {
            i += 1;
        }
        format!("custom_{i}")
    }

    pub fn images_due(&self) -> u64 {
        self.batch.total.saturating_sub(self.batch.done)
    }

    pub fn growth_images(&self) -> u64 {
        5 + self.tricks.len() as u64
    }

    pub fn status(&self) -> &str {
        if !self.living {
            &self.label
        } else if self.outside {
            "在身边"
        } else {
            "在窝里"
        }
    }
}

impl View {
    pub fn parse(snapshot: &Value) -> Option<Self> {
        if !snapshot["household"].is_object() {
            return None;
        }
        Self::deserialize(snapshot).ok()
    }

    pub fn current(&self, adding: bool) -> Option<&Member> {
        if adding {
            return None;
        }
        let roster = &self.household;
        roster
            .members
            .iter()
            .find(|m| m.id == roster.selected)
            .or_else(|| roster.members.first())
    }

    pub fn can_add(&self) -> bool {
        let all = &self.household.members;
        !all.is_empty() && all.iter().all(|m| m.living)
    }

    pub fn outside(&self) -> usize {
        self.household.members.iter().filter(|m| m.outside).count()
    }

    pub fn auto(&self) -> bool {
        self.household.ready && self.household.auto
    }

    pub fn permission_status(&self) -> String {
        if !self.auto_draw {
            "在设置中开启自主绘图后生效".into()
        } else if !self.household.ready {
            "请开启 AI 大脑并配置对话和生图模型".into()
        } else if !self.household.auto {
            "由你确认后绘图".into()
        } else if let Some(left) = self.remaining {
            format!("近 30 天还可自主进化 {left} 次，服务商可能按张收费")
        } else {
            "自动绘制小像、成长形象和新本领，服务商可能按张收费".into()
        }
    }

    pub fn progress_status(&self, m: &Member) -> &'static str {
        let b = &m.batch;
        if b.interrupted {
            "上次请求中断"
        } else if b.paused {
            "已暂停"
        } else if b.busy {
            "正在绘图"
        } else if b.manual {
            "等待绘图"
        } else if b.error.is_some() {
            "等待处理"
        } else if m.living && !m.outside {
            "回到身边后继续"
        } else if !self.image_ready {
            "需要生图模型"
        } else if !self.auto() {
            "等待确认"
        } else if b.slot && self.remaining == Some(0) {
            "等待下一次自主进化额度"
        } else {
            "等待自主绘图"
        }
    }

    fn picture_notice(&self) -> &'static str {
        if self.auto() {
            "已开启自主绘图，接下来可自动绘制两张小像和四组幼年动作。"
        } else {
            ""
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Ticket {
    owner: String,
    member: String,
    stage: String,
    adding: bool,
}

impl Ticket {
    pub fn of(view: &View, adding: bool) -> Self {
        let m = view.current(adding);
        Self {
            owner: view.id.clone(),
            member: m.map_or_else(String::new, |f| f.id.clone()),
            stage: m.map_or_else(String::new, |f| f.stage.clone()),
            adding,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Request {
    pub action: String,
    pub fields: Value,
    pub confirmation: Option<String>,
    ticket: Ticket,
    auto: bool,
    lesson: Option<String>,
}

impl Request {
    pub fn new(view: &View, adding: bool, verb: &str, mut fields: Value) -> Self {
        let ticket = Ticket::of(view, adding);
        let m = view.current(adding);
        let name = &view.name;
        let notice = view.picture_notice();
        let confirmation = match verb {
            "ask" => Some(format!(
                "调用一次对话模型，让{name}自己许愿。{notice}服务商可能收费，确定继续吗？"
            )),
            "local" | "design" if view.auto() => Some(format!("{notice}服务商可能收费，确定继续吗？")),
            "auto" if fields["enabled"] == true => Some(format!(
                "允许{name}在自主进化额度内许愿、绘图和学习本领？服务商可能按次收费。"
            )),
            "start" | "teach" | "grow" => {
                let n = match verb {
                    "start" => m.map_or(0, Member::images_due),
                    "grow" => m.map_or(0, Member::growth_images),
                    _ => 1,
                };
                if verb != "teach" {
                    fields["count"] = json!(n);
                    fields["asset"] = json!(m.and_then(|m| m.batch.asset.as_deref()));
                }
                Some(format!(
                    "本轮最多调用 {n} 次生图模型，服务商可能收费。要开始绘制吗？"
                ))
            }
            "cancel_lesson" => Some("取消本次学习和排队中的本领吗？".into()),
            "share" => m.map(|m| format!("从{name}的零食袋里分一份给{}吗？", m.name())),
            _ => None,
        };
        let family = format!("family.{verb}");
        let paired = matches!(
            verb,
            "call" | "welcome" | "feed" | "share" | "pat" | "play" | "rest" | "nuzzle" | "hug" | "play_all"
        ) && view
            .routines
            .iter()
            .any(|r| r.id == family && r.enabled && r.bundled);
        let action = if verb == "routine" || paired {
            fields["member"] = json!(ticket.member);
            if paired {
                fields["id"] = json!(family);
            }
            "play".into()
        } else {
            if fields["id"].is_null() {
                fields["id"] = json!(ticket.member);
            }
            format!("house.{verb}")
        };
        Self {
            action,
            fields,
            confirmation,
            ticket,
            auto: view.auto(),
            lesson: m.and_then(|member| member.batch.asset.clone()),
        }
    }

    pub fn current(&self, view: &View, adding: bool) -> bool {
        if self.ticket != Ticket::of(view, adding) || (adding && !view.can_add()) {
            return false;
        }
        let m = view.current(adding);
        match self.action.as_str() {
            "house.start" => m.is_some_and(|m| {
                !m.batch.busy
                    && !m.batch.manual
                    && m.images_due() > 0
                    && self.fields["count"] == m.images_due()
                    && self.fields["asset"].as_str() == m.batch.asset.as_deref()
            }),
            "house.grow" => m.is_some_and(|m| m.stats.can_grow && self.fields["count"] == m.growth_images()),
            "house.teach" => m.is_some_and(|m| {
                m.can_teach() && !m.has_trick(self.fields["trick"].as_str().unwrap_or_default())
            }),
            "house.cancel_lesson" => {
                m.is_some_and(|m| m.batch.lesson.is_some() && !m.batch.busy && m.batch.asset == self.lesson)
            }
            "play" if self.fields["id"] == "family.play_all" => view.outside() >= 2,
            "house.share" | "play" => m.is_some_and(|m| m.outside),
            "house.ask" | "house.local" | "house.design" => {
                self.auto == view.auto()
                    && m.is_none_or(|m| {
                        matches!(m.stage.as_str(), "waiting" | "wishing") && !m.batch.busy && !m.batch.manual
                    })
            }
            _ => true,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Value {
        json!({
            "id":"pet-one","name":"小可酱","prefs":{"show":true},
            "imageReady":true,"chatReady":true,"remaining":1,
            "household":{"ready":true,"auto":true,"more":true,"selected":"s",
                "members":[
                    {"id":"r","stage":"adult","living":true,"outside":true,"wish":{"name":"团团"}},
                    {"id":"s","stage":"young","living":true,"outside":true,
                        "wish":{"name":"绒绒","looks":["白爪","灰耳"],"preferred":0},
                        "looks":null,"portrait":null,
                        "stats":{"warm":5,"canGrow":true,"growth":10800},
                        "batch":{"error":null,"preview":null,"lesson":null,"asset":null},
                        "tricks":[{"trick":"custom_1","drawing":"抬爪"},{"trick":"paw","drawing":"拍球"}]},
                ]},
            "routines":[{"id":"family.share","enabled":true,"needs_companion":true,"bundled":true}]
        })
    }
    #[test]
    fn native_actions_keep_the_selected_member_and_scope() {
        let mut v = View::parse(&fixture()).unwrap();
        let current = v.current(false).unwrap();
        assert_eq!(current.name(), "绒绒");
        assert_eq!(current.new_trick(), "custom_2");
        let share = Request::new(&v, false, "share", json!({}));
        assert_eq!(share.action, "play");
        assert_eq!(share.fields, json!({"member":"s","id":"family.share"}));
        assert!(share.confirmation.as_deref().unwrap().contains("绒绒"));
        assert!(share.current(&v, false));
        let pat = Request::new(&v, false, "pat", json!({}));
        assert_eq!(pat.action, "house.pat");
        assert_eq!(pat.fields, json!({"id":"s"}));
        let grow = Request::new(&v, false, "grow", json!({}));
        assert_eq!(grow.fields["count"], 7);
        assert!(grow.confirmation.as_deref().unwrap().contains("7 次"));
        v.household.selected = "r".into();
        assert!(!share.current(&v, false));
        assert!(!grow.current(&v, false));
        let add = Request::new(&v, true, "local", json!({}));
        assert_eq!(add.fields["id"], "");
        assert!(add.current(&v, true));
        assert!(add.confirmation.is_some());
        v.household.auto = false;
        assert!(!add.current(&v, true));
        assert!(Request::new(&v, true, "design", json!({})).confirmation.is_none());
        assert!(Request::new(&v, true, "ask", json!({})).confirmation.is_some());
    }
    #[test]
    fn approval_cannot_jump_to_another_picture_or_another_pet() {
        let mut state = fixture();
        let m = &mut state["household"]["members"][1];
        m["stage"] = json!("preparing");
        m["batch"] = json!({"total":4,"done":2,"asset":"young-eat"});
        let mut v = View::parse(&state).unwrap();
        let request = Request::new(&v, false, "start", json!({}));
        assert_eq!(request.fields, json!({"id":"s","asset":"young-eat","count":2}));
        assert!(request.current(&v, false));
        v.household.members[1].elapsed += 10;
        assert!(request.current(&v, false));
        v.household.members[1].batch.asset = Some("young-move".into());
        assert!(!request.current(&v, false));
        v.household.members[1].batch.asset = Some("young-eat".into());
        v.household.members[1].batch.done = 1;
        assert!(!request.current(&v, false));
        v.household.members[1].batch.done = 2;
        v.id = "pet-two".into();
        assert!(!request.current(&v, false));
    }
}
