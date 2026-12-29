//! The live form is kept outside snapshots, including while a new server
//! report or a change in the pet's needs re-renders the surrounding page.
use super::*;
use litepet_core::rules::MoveRule;
use uuid::Uuid;

const TRIGGERS: &[(&str, &str)] = &[
    ("busy", "连续工作"),
    ("idle", "离开电脑"),
    ("back", "回到电脑前"),
    ("time", "每天定时"),
    ("random", "偶尔"),
    ("pat", "被摸头"),
    ("poke", "被戳"),
    ("fed", "吃完零食"),
    ("start", "启动时"),
    ("thrown", "被抛出"),
    ("pomodoro", "专注结束"),
    ("cursor_rest", "鼠标停留"),
    ("music", "开始放歌"),
    ("typing", "开始打字"),
    ("app", "切换到应用"),
    ("battery", "电量低"),
    ("charging", "开始充电"),
    ("cpu", "处理器繁忙"),
    ("hungry", "肚子饿"),
    ("sleepy", "犯困"),
    ("happy", "开心"),
    ("grumpy", "心情不好"),
    ("feel", "有特定感受"),
];
const SAY: &str = "evolution.habit.say";
const HOURS: &str = "evolution.habit.hours";
const COOLDOWN: &str = "evolution.habit.cooldown";
const CHANCE: &str = "evolution.habit.chance";
const AT: &str = "evolution.habit.at";
const APP: &str = "evolution.habit.app";
const PCT: &str = "evolution.habit.pct";
const FEEL: &str = "evolution.habit.feel";
const EVERY: &str = "evolution.habit.every";
const MIN: &str = "evolution.habit.min";

#[derive(Clone)]
pub(super) struct Draft {
    rule: MoveRule,
    editing: bool,
    advanced: bool,
}

fn time_of_day(text: &str) -> Option<String> {
    let (h, m) = text.trim().split_once([':', '：'])?;
    let (h, m) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?);
    (h < 24 && m < 60).then(|| format!("{h:02}:{m:02}"))
}

fn hours(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text == "全天" {
        return Some(String::new());
    }
    let (a, b) = text.split_once(['-', '–', '~', '至'])?;
    let (a, b) = (a.trim().parse::<u32>().ok()?, b.trim().parse::<u32>().ok()?);
    if a == 0 && b == 24 {
        return Some(String::new());
    }
    (a <= 24 && b <= 24 && a % 24 != b % 24).then(|| format!("{a}-{b}"))
}

fn positive(text: &str, max: u32) -> Option<u32> {
    text.trim().parse::<u32>().ok().filter(|n| (1..=max).contains(n))
}

impl Draft {
    fn from_rule(mut rule: MoveRule, editing: bool) -> Self {
        rule.days = match rule.days.as_str() {
            "weekday" | "weekdays" | "工作日" => "weekday",
            "weekend" | "weekends" | "周末" => "weekend",
            _ => "",
        }
        .into();
        let advanced = !rule.hours.is_empty() || rule.chance() < 1. || !matches!(rule.cooldown, 0 | 30);
        Self {
            rule,
            editing,
            advanced,
        }
    }

    fn new(play: &str) -> Self {
        Self::from_rule(
            MoveRule {
                id: format!("rule-{}", Uuid::new_v4().simple()),
                on: "busy".into(),
                play: play.into(),
                min: 50,
                every: 50,
                pct: 20,
                at: "09:00".into(),
                ..Default::default()
            },
            false,
        )
    }

    fn condition(&self) -> Option<(&'static str, &'static str, String, &'static str)> {
        let r = &self.rule;
        let minutes = |default| r.minutes(default).to_string();
        match r.on.as_str() {
            "idle" => Some((MIN, "离开多久（分钟）", minutes(10), "1 至 1440")),
            "back" => Some((MIN, "至少离开几分钟", minutes(5), "1 至 1440")),
            "busy" => Some((MIN, "连续工作时长（分钟）", minutes(60), "1 至 1440")),
            "random" => Some((
                EVERY,
                "平均间隔（分钟）",
                if r.every == 0 { 30 } else { r.every }.to_string(),
                "1 至 1440",
            )),
            "app" => Some((APP, "应用或窗口名称", r.app.clone(), "如，记事本")),
            "feel" => Some((FEEL, "感受", r.feel.clone(), "如，想念")),
            "time" => Some((
                AT,
                "每天几点",
                if r.at.is_empty() {
                    "09:00".to_owned()
                } else {
                    r.at.clone()
                },
                "09:00",
            )),
            "battery" => Some((
                PCT,
                "电量低至（%）",
                if r.pct == 0 { 20 } else { r.pct }.to_string(),
                "1 至 100",
            )),
            _ => None,
        }
    }

    fn payload(&self, read: impl Fn(&str) -> Option<String>) -> Result<Value, &'static str> {
        let mut rule = self.rule.clone();
        if rule.play.is_empty() {
            return Err("请选择要表演的动作");
        }
        if !TRIGGERS.iter().any(|(id, _)| *id == rule.on) {
            return Err("请选择触发条件");
        }
        if let Some((key, _, initial, _)) = self.condition() {
            let value = read(key).unwrap_or(initial);
            let text = value.trim();
            match key {
                MIN => rule.min = positive(text, 1440).ok_or("时长应为 1 至 1440 分钟")?,
                EVERY => rule.every = positive(text, 1440).ok_or("间隔应为 1 至 1440 分钟")?,
                AT => rule.at = time_of_day(text).ok_or("请用 24 小时制填写时间，如 09:00")?,
                PCT => rule.pct = positive(text, 100).ok_or("电量应为 1 至 100 的整数")?,
                APP => {
                    if text.is_empty() || text.chars().count() > 40 {
                        return Err("应用或窗口名称请填 1 至 40 个字");
                    }
                    rule.app = text.to_owned();
                }
                FEEL => {
                    if text.is_empty() || text.chars().count() > 20 {
                        return Err("感受请填 1 至 20 个字");
                    }
                    rule.feel = text.to_owned();
                }
                _ => unreachable!(),
            }
        }
        // An unrelated rule should not retain a previous window title.
        if rule.on != "app" {
            rule.app.clear()
        }
        if rule.on != "feel" {
            rule.feel.clear()
        }
        if rule.on != "time" {
            rule.at.clear()
        }
        if let Some(say) = read(SAY) {
            rule.say = say.trim().to_owned();
            if rule.say.chars().count() > 40 {
                return Err("想说的话请控制在 40 个字以内");
            }
        }
        if let Some(text) = read(HOURS) {
            rule.hours = hours(&text).ok_or("请填写生效时段，如 9-18 或 22-6，全天生效可留空")?;
        }
        if let Some(text) = read(COOLDOWN) {
            rule.cooldown = positive(&text, 1440).ok_or("冷却时间应为 1 至 1440 分钟")?;
        }
        if let Some(text) = read(CHANCE) {
            let percent = text
                .trim()
                .parse::<f32>()
                .ok()
                .filter(|p| *p > 0. && *p <= 100.)
                .ok_or("触发概率应大于 0%，不超过 100%")?;
            rule.chance = percent / 100.;
        }
        if rule.on == "time" && !rule.hours.is_empty() {
            let minute = rule.at_minute().ok_or("请填写正确的时间")?;
            if !(0..7).any(|day| rule.in_window(minute / 60, day)) {
                return Err("定时时间不在生效时段内");
            }
        }
        Ok(json!(rule))
    }
}

impl House {
    pub(super) fn ev_open_habit(&mut self, id: Option<&str>, play: Option<&str>, cx: &mut Context<Self>) {
        let rules = list(&self.state["rules"]);
        let available = habits::available(&self.state);
        let form = if let Some(id) = id {
            let Some(rule) = rules
                .iter()
                .find(|item| item["rule"]["id"] == id)
                .and_then(|item| serde_json::from_value::<MoveRule>(item["rule"].clone()).ok())
            else {
                self.toast("请重新选择习惯", cx);
                return;
            };
            Draft::from_rule(rule, true)
        } else {
            if rules.len() >= 80 {
                self.toast("每只宠物最多 80 条习惯", cx);
                return;
            }
            let Some(action) = play.or_else(|| {
                available
                    .iter()
                    .find(|(id, _)| id == "stretch")
                    .or(available.first())
                    .map(|(id, _)| id.as_str())
            }) else {
                self.toast("请先为宠物添加一个动作", cx);
                return;
            };
            Draft::new(action)
        };
        self.clear_fields("evolution.habit.");
        self.evolution.habit = Some(form);
        self.modal(
            if id.is_some() {
                "编辑习惯"
            } else {
                "添加习惯"
            },
            cx,
            |this, window, cx| this.ev_habit_form(window, cx),
        );
    }

    pub(super) fn ev_save_habit(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.evolution.habit.as_ref() else {
            return;
        };
        let rules = list(&self.state["rules"]);
        let mut rule = match draft.payload(|key| self.has_field(key).then(|| self.value(key, cx))) {
            Ok(rule) => rule,
            Err(message) => {
                self.toast(message, cx);
                return;
            }
        };
        if draft.editing {
            let Some(existing) = rules.iter().find(|item| item["rule"]["id"] == draft.rule.id) else {
                self.toast("这条习惯已移除", cx);
                return;
            };
            rule["off"] = existing["rule"]["off"].clone();
        } else if rules.len() >= 80 {
            self.toast("每只宠物最多 80 条习惯", cx);
            return;
        }
        if !habits::available(&self.state)
            .iter()
            .any(|(id, _)| id == &draft.rule.play)
        {
            self.toast("请选择当前造型能表演的动作或已启用的组合", cx);
            return;
        }
        self.send("rule.add", json!({"rule":rule}));
        self.ev_close_habit(cx);
    }

    fn ev_close_habit(&mut self, cx: &mut Context<Self>) {
        self.evolution.habit = None;
        self.clear_fields("evolution.habit.");
        self.close_modal(cx);
    }

    fn ev_habit_form(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let Some(draft) = self.evolution.habit.clone() else {
            return col();
        };
        let rule = &draft.rule;
        let triggers = self.select(
            "evolution.habit.trigger",
            &rule.on,
            choices(TRIGGERS),
            window,
            cx,
            |this, value, _, cx| {
                if let Some(d) = this.evolution.habit.as_mut() {
                    d.rule.on = value;
                    cx.notify();
                }
            },
        );
        let mut actions = habits::available(&self.state);
        if !actions.iter().any(|(id, _)| *id == rule.play) {
            actions.insert(0, (rule.play.clone(), "请重新选择动作".into()));
        }
        let moves = self.select(
            "evolution.habit.action",
            &rule.play,
            actions,
            window,
            cx,
            |this, value, _, cx| {
                if let Some(d) = this.evolution.habit.as_mut() {
                    d.rule.play = value;
                    cx.notify();
                }
            },
        );
        let days = self.select(
            "evolution.habit.days",
            if rule.days.is_empty() { "all" } else { &rule.days },
            choices(&[("all", "每天"), ("weekday", "工作日"), ("weekend", "周末")]),
            window,
            cx,
            |this, value, _, cx| {
                if let Some(d) = this.evolution.habit.as_mut() {
                    d.rule.days = if value == "all" { String::new() } else { value };
                    cx.notify();
                }
            },
        );
        let mut timing = row().items_start();
        if let Some((key, name, initial, placeholder)) = draft.condition() {
            let input = self.field(key, &initial, placeholder, window, cx);
            timing = timing.child(field_cell(p, name, input));
        }
        timing = timing.child(field_cell(p, "生效日期", days));
        let say = self.field(SAY, &rule.say, "可选，最多 40 个字", window, cx);
        let mut form = col()
            .gap_3()
            .child(
                row()
                    .items_start()
                    .child(field_cell(p, "触发条件", triggers))
                    .child(field_cell(p, "动作", moves)),
            )
            .child(timing)
            .child(col().gap_1().child(hint(p, "想说的话")).child(say));
        let sense = match rule.on.as_str() {
            "app" => Some(("window", "当前应用和窗口标题")),
            "typing" => Some(("typing", "陪你打字")),
            "music" => Some(("music", "听歌跳舞")),
            "battery" | "cpu" | "charging" => Some(("system", "电脑状态")),
            _ => None,
        };
        if let Some((key, text)) = sense
            && self.state["senses"]["prefs"][key] == false
        {
            form = form.child(
                hint(p, format!("要触发这条习惯，请先在「大脑」中开启「{text}」。")).text_color(p.warning),
            );
        }
        form = form.child(
            row().child(
                quiet(
                    p,
                    "evolution.habit.advanced",
                    if draft.advanced {
                        "收起更多条件"
                    } else {
                        "更多条件"
                    },
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(form) = this.evolution.habit.as_mut() {
                        form.advanced = !form.advanced;
                        cx.notify();
                    }
                })),
            ),
        );
        if draft.advanced {
            let active = self.field(HOURS, &rule.hours, "全天或 9-18", window, cx);
            let cooldown = self.field(
                COOLDOWN,
                &(rule.cooldown_secs() / 60).to_string(),
                "30",
                window,
                cx,
            );
            let chance = self.field(CHANCE, &(rule.chance() * 100.).to_string(), "100", window, cx);
            form = form.child(
                row()
                    .items_start()
                    .child(field_cell(p, "生效时段", active))
                    .child(field_cell(p, "冷却（分钟）", cooldown))
                    .child(field_cell(p, "触发概率（%）", chance)),
            );
        }
        form.child(sep(p)).child(
            row()
                .justify_end()
                .child(
                    btn(p, "evolution.habit.cancel", "取消")
                        .on_click(cx.listener(|this, _, _, cx| this.ev_close_habit(cx))),
                )
                .child(
                    primary(
                        p,
                        "evolution.habit.save",
                        if draft.editing { "保存" } else { "添加" },
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.ev_save_habit(cx))),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edited_habit_preserves_its_identity_and_obeys_overnight_windows() {
        let draft = Draft::from_rule(
            MoveRule {
                id: "tea".into(),
                play: "wave".into(),
                on: "time".into(),
                off: true,
                days: "weekdays".into(),
                at: "19:00".into(),
                ..Default::default()
            },
            true,
        );
        let value = draft
            .payload(|key| match key {
                AT => Some("7：05".into()),
                HOURS => Some("22-8".into()),
                SAY => Some("喝水".into()),
                _ => None,
            })
            .unwrap();
        let rule = MoveRule::from_brain(&value, 99).unwrap();
        assert_eq!(rule.id, "tea");
        assert_eq!(rule.at, "07:05");
        assert!(rule.off && rule.in_window(7, 1) && !rule.in_window(7, 6));
        assert!(
            draft
                .payload(|key| match key {
                    AT => Some("27:09".into()),
                    _ => None,
                })
                .is_err()
        );
        assert!(
            draft
                .payload(|key| match key {
                    HOURS => Some("9-18".into()),
                    _ => None,
                })
                .is_err()
        );
    }
    #[test]
    fn reminder_trigger_changes_clear_stale_app_titles_and_do_not_enable_disabled_routines() {
        let draft = Draft::from_rule(
            MoveRule {
                id: "occasion".into(),
                play: "wave".into(),
                on: "random".into(),
                app: "private title".into(),
                ..Default::default()
            },
            true,
        );
        let value = draft.payload(|key| (key == EVERY).then(|| "15".into())).unwrap();
        assert_eq!(value["every"], 15);
        assert_eq!(value["app"], "");
        let state = json!({"moves":[{"id":"wave","label":"招手"},{"id":"offer_paw","label":"伸手碰爪","routineDisabled":true}],
            "routines":[{"id":"partner","label":"伙伴","enabled":false}]});
        assert_eq!(
            habits::available(&state),
            vec![("wave".to_owned(), "招手".to_owned())]
        );
    }
}
