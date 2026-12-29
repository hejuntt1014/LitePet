use super::*;
use chrono::{LocalResult, NaiveDateTime, TimeZone};
use gpui_component::{date_picker::DatePicker, time_field::TimePrecision};

fn countdown(raw: &str) -> Option<u32> {
    raw.trim().parse::<u32>().ok().filter(|m| (1..=1440).contains(m))
}

fn future_at(zone: &impl TimeZone, selected: NaiveDateTime, now: i64) -> Result<i64, &'static str> {
    let at = match zone.from_local_datetime(&selected) {
        LocalResult::Single(at) => at.timestamp(),
        LocalResult::None => return Err("这个本地时间不存在，请重新选择。"),
        LocalResult::Ambiguous(_, _) => return Err("这个本地时间对应两个时刻，请重新选择。"),
    };
    if at <= now {
        Err("请选择将来的时间")
    } else {
        Ok(at)
    }
}

fn clock(timer: &Value, focus: i64, now: i64) -> (String, f32) {
    let (duration, left) = if let Some(until) = timer["until"].as_i64() {
        let minutes = timer["minutes"].as_i64().unwrap_or(focus).clamp(1, 1440);
        (minutes * 60, until.saturating_sub(now).max(0))
    } else {
        (focus * 60, focus * 60)
    };
    let fraction = (1. - left as f32 / duration.max(1) as f32).clamp(0., 1.);
    (format!("{:02}:{:02}", left / 60, left % 60), fraction)
}

impl House {
    pub(super) fn add_memory(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.value(MEMORY, cx);
        if text.trim().is_empty() {
            self.focus_field(MEMORY, window, cx);
            return;
        }
        if text.chars().count() > 180 {
            self.toast("一条记忆最多 180 字", cx);
            return;
        }
        self.send("memory.add", json!({"text":text}));
    }

    fn memory_rows(&self, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let diary = self.chat.diary;
        let key = if diary { "diary" } else { "memories" };
        let records = items(&self.state[key]);
        let mut group = card(p).gap(px(15.));
        if records.is_empty() {
            let text = if diary {
                format!(
                    "有了值得记住的事，{} 会在这里写下来。",
                    content(&self.state["name"])
                )
            } else {
                "暂时还没记下什么。".into()
            };
            return group.child(
                label(text)
                    .text_color(p.muted)
                    .text_center()
                    .line_height(px(22.))
                    .py(px(30.))
                    .px(px(17.)),
            );
        }
        for (i, record) in records.iter().enumerate() {
            let Some(id) = record["id"].as_i64() else { continue };
            if i > 0 {
                group = group.child(sep(p));
            }
            let pet = self.state["id"].clone();
            let prompt = if diary {
                "删除这篇日记？"
            } else {
                "删除这条记忆？"
            };
            group = group.child(
                row()
                    .w_full()
                    .items_start()
                    .flex_shrink_0()
                    .child(
                        col()
                            .flex_1()
                            .gap_1()
                            .child(
                                label(content(&record["text"]).to_owned())
                                    .text_size(px(13.))
                                    .line_height(px(21.45)),
                            )
                            .child(hint(p, timestamp(&record["at"], false))),
                    )
                    .child(
                        icon_btn(p, format!("chat-delete-{key}-{id}"), "trash")
                            .bg(Hsla::transparent_black())
                            .border_color(Hsla::transparent_black())
                            .aria_label("删除记录")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let pet = pet.clone();
                                this.confirm(prompt, cx, move |this, _, _| {
                                    if this.state["id"] == pet {
                                        this.send("memory.forget", json!({"row":id}));
                                    }
                                });
                            })),
                    ),
            );
        }
        group
    }

    pub(super) fn memory_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let diary = self.chat.diary;
        let mut tabs = row()
            .p(px(3.))
            .gap(px(3.))
            .rounded(px(9.))
            .bg(p.paper.blend(p.chrome.opacity(0.42)));
        tabs = self.liquid_tabs(tabs, "memory", usize::from(diary), cx);
        for (key, text, value) in [("chat-memories", "长期记忆", false), ("chat-diary", "日记", true)] {
            tabs = tabs.child(tab(p, key, text, diary == value).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.chat.diary = value;
                    this.scroll_top(cx);
                    cx.notify();
                },
            )));
        }
        let mut body = col()
            .gap(px(12.))
            .child(
                row().w_full().justify_between().child(title("记忆与日记")).child(
                    quiet(p, "chat-erase-all", "清空全部记录")
                        .text_color(p.red)
                        .on_click(cx.listener(|this, _, _, cx| {
                            let pet = this.state["id"].clone();
                            this.confirm(
                                "清空当前宠物的长期记忆、日记和对话记录？此操作无法撤销。",
                                cx,
                                move |this, _, _| {
                                    if this.state["id"] == pet {
                                        this.send("memory.erase", json!({}));
                                    }
                                },
                            );
                        })),
                ),
            )
            .child(row().child(tabs));
        if !diary {
            let prompt = format!("让{}记住…", content(&self.state["name"]));
            let note = if self.state["prefs"]["memories"] == true {
                "最近 24 条记忆会随对话发送给当前模型。"
            } else {
                "长期记忆已暂停，已保存的内容不会加入新对话。"
            };
            body = body.child(
                col()
                    .gap(px(12.))
                    .child(
                        row()
                            .w_full()
                            .gap(px(10.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(self.field(MEMORY, "", &prompt, window, cx)),
                            )
                            .child(
                                primary(p, "chat-remember", "记住")
                                    .on_click(cx.listener(|this, _, window, cx| this.add_memory(window, cx))),
                            ),
                    )
                    .child(hint(p, note)),
            );
        }
        body.child(self.memory_rows(cx))
    }

    pub(super) fn start_countdown(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state["senses"]["timer"].is_object() {
            return;
        }
        let Some(minutes) = countdown(&self.value(MINUTES, cx)) else {
            self.toast("请输入 1 到 1440 之间的整数分钟", cx);
            self.focus_field(MINUTES, window, cx);
            return;
        };
        self.send("countdown", json!({"minutes":minutes}));
    }

    fn clock_panel(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let senses = &self.state["senses"];
        let timer = &senses["timer"];
        let active = timer.is_object();
        let focus = senses["prefs"]["focus_minutes"]
            .as_i64()
            .unwrap_or(25)
            .clamp(1, 240);
        let rest = senses["prefs"]["break_minutes"]
            .as_i64()
            .unwrap_or(5)
            .clamp(1, 60);
        let heading = match timer["kind"].as_str() {
            Some("focus") => "专注中".to_string(),
            Some("break") => "休息中".to_string(),
            Some("timer") => "倒计时".to_string(),
            _ => format!("和{}一起专注", content(&self.state["name"])),
        };
        if active {
            let _ = self.frame(1000, 60, window);
        }
        let (digits, fraction) = clock(timer, focus, Local::now().timestamp());
        let control = primary(p, "chat-focus", if active { "停止计时" } else { "开始专注" })
            .flex_row_reverse()
            .mb(px(12.))
            .child(icon(
                if active { "pause" } else { "play" },
                14.,
                p.button_pair().1,
            ));
        card(p)
            .items_center()
            .gap(px(12.))
            .child(label(heading).font_weight(FontWeight::BOLD))
            .child(
                div()
                    .text_size(px(46.))
                    .line_height(px(62.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child(digits),
            )
            .when(active, |this| {
                this.child(
                    div()
                        .w(px(220.))
                        .h(px(4.))
                        .rounded_full()
                        .bg(p.line)
                        .child(div().w(relative(fraction)).h_full().rounded_full().bg(p.accent)),
                )
            })
            .child(control.on_click(cx.listener(|this, _, _, _| this.send("focus", json!({})))))
            .child(hint(p, format!("专注 {focus} 分钟，休息 {rest} 分钟")))
    }

    fn countdown_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let busy = self.state["senses"]["timer"].is_object();
        let field = self.field(MINUTES, "10", "分钟", window, cx);
        let control = btn(p, "chat-countdown", "开始")
            .when(busy, |button| button.opacity(0.52).cursor_default())
            .when(!busy, |button| {
                button.on_click(cx.listener(|this, _, window, cx| this.start_countdown(window, cx)))
            });
        card(p).child(
            row()
                .gap(px(10.))
                .w_full()
                .child(label("倒计时").font_weight(FontWeight::BOLD))
                .child(div().w(px(95.)).flex_shrink_0().child(field))
                .child(label("分钟"))
                .child(div().flex_1())
                .child(control),
        )
    }

    pub(super) fn add_reminder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.value(REMINDER, cx);
        if text.trim().is_empty() {
            self.focus_field(REMINDER, window, cx);
            return;
        }
        if text.chars().count() > 160 {
            self.toast("一条提醒最多 160 字", cx);
            return;
        }
        let Some(selected) = self
            .chat
            .picker
            .as_ref()
            .and_then(|picker| picker.read(cx).date_time().start())
        else {
            self.toast("请选择提醒时间", cx);
            return;
        };
        match future_at(&Local, selected, Local::now().timestamp()) {
            Ok(at) => self.send("remind", json!({"text":text,"at":at})),
            Err(reason) => self.toast(reason, cx),
        }
    }

    fn reminder_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let input = self.field(REMINDER, "", "比如，给阳台的花浇水", window, cx);
        let picker = self.chat.picker.get_or_insert_with(|| {
            cx.new(|cx| {
                let initial = (Local::now() + chrono::Duration::hours(1)).naive_local();
                let mut picker = DatePickerState::new(window, cx)
                    .time_precision(TimePrecision::Minute)
                    .date_format("%Y.%m.%d %H:%M");
                picker.set_date_time(initial, window, cx);
                picker
            })
        });
        let panel = card(p)
            .gap(px(12.))
            .child(
                label("定时提醒")
                    .text_size(px(13.5))
                    .line_height(px(20.))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(
                row()
                    .w_full()
                    .gap(px(8.))
                    .child(div().flex_1().min_w_0().child(input))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .w(px(225.))
                            .h(px(35.))
                            .flex_shrink_0()
                            .rounded(px(6.))
                            .bg(p.field)
                            .border_1()
                            .border_color(p.soft_line())
                            .child(
                                DatePicker::new(picker)
                                    .appearance(false)
                                    .placeholder("选择日期和时间"),
                            ),
                    )
                    .child(
                        primary(p, "chat-add-reminder", "添加")
                            .min_h(px(35.))
                            .on_click(cx.listener(|this, _, window, cx| this.add_reminder(window, cx))),
                    ),
            );
        let mut reminders = col().gap(px(12.));
        for reminder in items(&self.state["senses"]["reminders"]) {
            let id = content(&reminder["id"]).to_owned();
            if id.is_empty() {
                continue;
            }
            reminders = reminders.child(
                row()
                    .w_full()
                    .child(
                        col()
                            .flex_1()
                            .gap_1()
                            .child(label(content(&reminder["text"]).to_owned()))
                            .child(hint(p, timestamp(&reminder["at"], false))),
                    )
                    .child(
                        icon_btn(p, format!("chat-remove-reminder-{id}"), "trash").on_click(
                            cx.listener(move |this, _, _, _| this.send("remind.remove", json!({"id":id}))),
                        ),
                    ),
            );
        }
        panel.child(reminders)
    }

    pub(super) fn time_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        col()
            .gap(px(12.))
            .child(title("专注与提醒"))
            .child(self.clock_panel(window, cx))
            .child(self.countdown_panel(window, cx))
            .child(self.reminder_panel(window, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::FixedOffset;

    #[test]
    fn timer_boundaries_survive_late_and_early_ticks() {
        let timer = json!({"minutes":25,"until":1600});
        assert_eq!(clock(&Value::Null, 25, 100).0, "25:00");
        assert_eq!(clock(&timer, 25, 101).0, "24:59");
        assert_eq!(clock(&timer, 25, 1800), ("00:00".to_owned(), 1.));
        assert_eq!(clock(&timer, 25, 50).1, 0.);
        assert_eq!(countdown(" 1440 "), Some(1440));
        for raw in ["0", "-2", "1.5", "1441", ""] {
            assert_eq!(countdown(raw), None);
        }
    }

    #[test]
    fn selected_wall_time_is_local_and_future_only() {
        let zone = FixedOffset::east_opt(8 * 3600).unwrap();
        let when = NaiveDateTime::parse_from_str("2027-01-02 08:30", "%Y-%m-%d %H:%M").unwrap();
        let midnight = DateTime::parse_from_rfc3339("2027-01-02T00:30:00Z")
            .unwrap()
            .timestamp();
        assert_eq!(future_at(&zone, when, midnight - 1), Ok(midnight));
        assert!(future_at(&zone, when, midnight).is_err());
    }
}
