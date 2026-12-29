//! Habit rules and the current pet's reusable routines.
use super::*;
use std::collections::BTreeSet;

pub(super) fn available(state: &Value) -> Vec<(String, String)> {
    // The dispatcher resolves a routine before a pose with the same ID.
    let routines = list(&state["routines"]);
    let ids = routines.iter().map(|v| word(&v["id"])).collect::<BTreeSet<_>>();
    list(&state["moves"])
        .iter()
        .filter(|m| m["routineDisabled"] != true && !ids.contains(word(&m["id"])))
        .map(|m| (word(&m["id"]).to_owned(), word(&m["label"]).to_owned()))
        .chain(
            routines
                .iter()
                .filter(|r| r["enabled"] == true)
                .map(|r| (word(&r["id"]).to_owned(), format!("组合 · {}", word(&r["label"])))),
        )
        .collect()
}

fn step_text(step: &Value, moves: &[Value]) -> String {
    let pose = |id: &str| {
        moves
            .iter()
            .find(|m| m["id"] == id)
            .map(|m| word(&m["label"]).to_owned())
            .unwrap_or_else(|| {
                match id {
                    "run" => "跑步",
                    "crawl" => "匍匐前进",
                    "offer_paw" => "伸手碰爪",
                    "hold_companion" => "接抱小伙伴",
                    "wash_face" => "揉脸洗脸",
                    _ => id,
                }
                .to_owned()
            })
    };
    if let Some(id) = step["pose"].as_str() {
        return format!("{} · {} 毫秒", pose(id), step["ms"].as_u64().unwrap_or_default());
    }
    if let Some(id) = step["move"].as_str() {
        let destination = match word(&step["to"]) {
            "cursor" => "鼠标旁边",
            "left_edge" => "左边缘",
            "right_edge" => "右边缘",
            _ => "前方",
        };
        return format!("{} · 前往{destination}", pose(id));
    }
    if let Some(n) = step["wait_ms"].as_u64() {
        return format!("等待 {n} 毫秒");
    }
    if let Some(play) = step["together"].as_str() {
        return match play {
            "hug" => "抱抱小伙伴",
            "call" => "叫小伙伴过来",
            "feed" => "喂食",
            "share" => "分享零食",
            "rest" => "一起休息",
            "play" => "一起玩球",
            "play_all" => "大家一起玩",
            "nuzzle" => "蹭一蹭",
            _ => "和小伙伴互动",
        }
        .to_owned();
    }
    if let Some(action) = step["desktop"].as_str() {
        return match action {
            "climb" => "爬墙",
            "hang" => "悬挂",
            "windows" => "巡视窗沿",
            "sit" => "坐在窗边",
            "peek" => "探头",
            "push" => "推窗",
            "chase" => "追鼠标",
            "taskbar" => "从任务栏探头",
            "hop" => "跳一跳",
            "look" => "注视鼠标",
            _ => "桌面互动",
        }
        .to_owned();
    }
    if let Some(drawing) = step["drawing"].as_str() {
        return format!("小伙伴 · {drawing}");
    }
    let beats = list(&step["physics"]["beats"]);
    let duration: u64 = beats.iter().filter_map(|b| b["ms"].as_u64()).sum();
    format!("合作表演 · {} 段 · {duration} 毫秒", beats.len())
}

impl House {
    pub(super) fn ev_habits(&self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let rules = list(&self.state["rules"]);
        let routines = list(&self.state["routines"]);
        let mut header = row().justify_between().flex_wrap().child(
            row()
                .child(heading("动作习惯"))
                .child(hint(p, format!("{} / 80", rules.len()))),
        );
        let mut actions = row().child(
            quiet(p, "evolution.habit.chat", "直接教它")
                .on_click(cx.listener(|this, _, _, cx| this.go("chat", cx))),
        );
        if rules.len() < 80 {
            actions = actions.child(
                primary(p, "evolution.habit.new", "添加习惯")
                    .on_click(cx.listener(|this, _, _, cx| this.ev_open_habit(None, None, cx))),
            );
        }
        header = header.child(actions);
        let mut habits = card(p).child(header);
        if self.state["prefs"]["habits"] == false {
            habits = habits.child(
                row()
                    .justify_between()
                    .child(hint(p, "自动执行习惯已关闭。可以在桌面设置中开启。").text_color(p.warning))
                    .child(
                        quiet(p, "evolution.habit.settings", "打开设置")
                            .on_click(cx.listener(|this, _, _, cx| this.go("settings", cx))),
                    ),
            );
        } else {
            habits = habits.child(hint(
                p,
                format!(
                    "可以对{}说「工作日连续忙 50 分钟，就伸个懒腰提醒我喝水」。已学会的习惯可以离线执行。",
                    word(&self.state["name"])
                ),
            ));
        }
        if rules.is_empty() {
            habits = habits.child(hint(p, "还没有习惯。").py_3());
        }
        for item in rules {
            let rule = &item["rule"];
            let id = word(&rule["id"]).to_owned();
            let key = id.clone();
            let play = word(&rule["play"]).to_owned();
            let off = rule["off"] == true;
            let reason = word(&item["unavailable"]);
            let blocked = !reason.is_empty();
            let title = word(&item["line"]).to_owned();
            let text = word(&rule["say"]).to_owned();
            let mut about = col()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(label(title.clone()).text_color(if off { p.muted } else { p.ink }));
            if !text.is_empty() {
                about = about.child(hint(p, text));
            }
            if blocked {
                about = about.child(hint(p, reason.to_owned()).text_color(p.warning));
            }
            let mut ops = row().gap_1();
            if !blocked {
                ops = ops.child(
                    icon_btn(p, format!("evolution.habit.play.{id}"), "play")
                        .aria_label("试演动作")
                        .on_click(cx.listener(move |this, _, _, _| this.send("play", json!({"id":play})))),
                );
            }
            let edit_id = format!("evolution.habit.edit.{id}");
            let edit = if blocked {
                btn(p, edit_id, "更换动作")
            } else {
                icon_btn(p, edit_id, "edit").aria_label("编辑习惯")
            };
            ops = ops
                .child(
                    edit.on_click(
                        cx.listener(move |this, _, _, cx| this.ev_open_habit(Some(&key), None, cx)),
                    ),
                )
                .child(self.ev_management("rule", &id, &title, !off, true, cx));
            habits = habits.child(sep(p)).child(row().child(about).child(ops));
        }

        let mut groups = card(p).child(
            row().justify_between().child(heading("组合动作")).child(
                quiet(p, "evolution.routine.chat", "教它新组合")
                    .on_click(cx.listener(|this, _, _, cx| this.go("chat", cx))),
            ),
        );
        if routines.is_empty() {
            groups = groups.child(hint(p, "还没有组合动作。"));
        }
        for (i, routine) in routines.iter().enumerate() {
            if i > 0 {
                groups = groups.child(sep(p));
            }
            groups = groups.child(self.ev_routine_row(routine, cx));
        }
        col().gap_3().child(habits).child(groups)
    }

    fn ev_management(
        &self,
        kind: &'static str,
        id: &str,
        name: &str,
        enabled: bool,
        can_delete: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.theme;
        let what = if kind == "rule" { "习惯" } else { "组合动作" };
        let key = id.to_owned();
        let mut ops = row().child(
            toggle(p, format!("evolution.{kind}.toggle.{id}"), enabled)
                .aria_label(format!("启用{what}「{name}」"))
                .on_click(cx.listener(move |this, _, _, _| {
                    this.send(
                        if kind == "rule" { "rule.off" } else { "routine.off" },
                        json!({"id":key,"off":enabled}),
                    );
                })),
        );
        if can_delete {
            let owner = word(&self.state["id"]).to_owned();
            let action = if kind == "rule" {
                "rule.delete"
            } else {
                "routine.delete"
            };
            let id = id.to_owned();
            let prompt = format!("删除{what}「{name}」？");
            ops = ops.child(
                icon_btn(p, format!("evolution.{kind}.delete.{id}"), "trash")
                    .aria_label(format!("删除{what}"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let owner = owner.clone();
                        let id = id.clone();
                        this.confirm(prompt.clone(), cx, move |this, _, _| {
                            if this.page == "habits" && this.state["id"] == owner {
                                this.send(action, json!({"id":id}));
                            }
                        });
                    })),
            );
        } else {
            ops = ops.child(div().w(px(28.)));
        }
        ops
    }

    fn ev_routine_row(&self, routine: &Value, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let id = word(&routine["id"]).to_owned();
        let name = word(&routine["label"]).to_owned();
        let steps = routine["steps"].as_u64().unwrap_or_default();
        let pair = if routine["needs_companion"] == true {
            " · 需要小伙伴"
        } else {
            ""
        };
        let enabled = routine["enabled"] == true;
        let mut ops = row().gap_1();
        if enabled {
            let play = id.clone();
            ops = ops.child(
                icon_btn(p, format!("evolution.routine.play.{id}"), "play")
                    .aria_label("表演组合动作")
                    .on_click(cx.listener(move |this, _, _, _| this.send("play", json!({"id":play})))),
            );
        }
        let inspect = id.clone();
        ops = ops
            .child(
                quiet(p, format!("evolution.routine.details.{id}"), "查看")
                    .on_click(cx.listener(move |this, _, _, cx| this.ev_show_sequence(&inspect, cx))),
            )
            .child(self.ev_management("routine", &id, &name, enabled, routine["bundled"] != true, cx));
        row()
            .child(
                col()
                    .flex_1()
                    .min_w_0()
                    .child(label(name).text_color(if enabled { p.ink } else { p.muted }))
                    .child(hint(p, format!("{steps} 步{pair}"))),
            )
            .child(ops)
    }

    fn ev_show_sequence(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(routine) = list(&self.state["routines"]).iter().find(|r| r["id"] == id) else {
            return;
        };
        let title = word(&routine["label"]).to_owned();
        let id = id.to_owned();
        self.modal(title, cx, move |this, _, cx| {
            let p = this.theme;
            let Some(routine) = list(&this.state["routines"]).iter().find(|r| r["id"] == id) else {
                return col().child(hint(p, "这个组合动作已移除。"));
            };
            let mut block = col().gap_2();
            for (i, step) in list(&routine["sequence"]).iter().enumerate() {
                let desc = step_text(step, list(&this.state["moves"]));
                block = block.child(
                    row()
                        .items_start()
                        .child(hint(p, format!("{:02}", i + 1)).w(px(24.)).text_color(p.link))
                        .child(label(desc).flex_1()),
                );
            }
            let mut ops = row().flex_wrap().justify_end().child(
                quiet(p, "evolution.routine.adjust", "聊聊怎么调整").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.close_modal(cx);
                        this.go("chat", cx);
                    },
                )),
            );
            if routine["enabled"] == true {
                let play = id.clone();
                let seed = id.clone();
                if list(&this.state["rules"]).len() < 80 {
                    ops = ops.child(btn(p, "evolution.routine.asHabit", "设为习惯").on_click(
                        cx.listener(move |this, _, _, cx| this.ev_open_habit(None, Some(&seed), cx)),
                    ));
                }
                ops = ops.child(
                    primary(p, "evolution.routine.perform", "表演")
                        .on_click(cx.listener(move |this, _, _, _| this.send("play", json!({"id":play})))),
                );
            }
            block.child(sep(p)).child(ops)
        });
    }
}
