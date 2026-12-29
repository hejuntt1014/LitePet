use super::*;
use std::hash::{DefaultHasher, Hash, Hasher};

const ACTIONS: [(&str, &str); 4] = [
    ("summary", "总结"),
    ("translate", "翻译"),
    ("review", "审阅"),
    ("describe", "描述图片"),
];

fn service_label(s: &Value) -> String {
    let endpoint = &s["prefs"]["chat"];
    format!(
        "{}（{}）",
        content(&endpoint["model"]),
        content(&endpoint["base"])
    )
}

fn signature(s: &Value) -> u64 {
    let mut h = DefaultHasher::new();
    for key in ["chat", "busy", "chatReady", "idea", "chatError", "drop"] {
        s[key].hash(&mut h);
    }
    h.finish()
}

fn names(offer: &Value) -> String {
    items(&offer["names"])
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join("、")
}

// Only human-approved inputs are sent. Both a newly dropped file and a
// service change invalidate the approval even when the modal is still open.
#[derive(Clone, PartialEq)]
struct Recipient {
    pet: String,
    model: String,
    base: String,
}
impl Recipient {
    fn current(state: &Value) -> Self {
        let endpoint = &state["prefs"]["chat"];
        Self {
            pet: content(&state["id"]).into(),
            model: content(&endpoint["model"]).into(),
            base: content(&endpoint["base"]).into(),
        }
    }
    fn matches(&self, state: &Value) -> bool {
        state["chatReady"] == true
            && self.pet == content(&state["id"])
            && self.base == content(&state["prefs"]["chat"]["base"])
            && self.model == content(&state["prefs"]["chat"]["model"])
    }

    fn accepts_drop(&self, state: &Value, id: &str) -> bool {
        !id.is_empty() && self.matches(state) && state["drop"]["id"] == id
    }
}

impl House {
    pub(super) fn follow_conversation(&mut self) {
        let next = signature(&self.state);
        if self.chat.last_messages != Some(next) {
            let scroll = &self.chat.scroll;
            if self.chat.last_messages.is_none() || scroll.max_offset().y + scroll.offset().y <= px(72.) {
                scroll.scroll_to_bottom();
            }
            self.chat.last_messages = Some(next);
        }
    }

    pub(super) fn send_question(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state["busy"] == true {
            self.send("stop", json!({}));
            return;
        }
        if self.state["chatReady"] != true {
            self.go("settings", cx);
            return;
        }
        let input = self.value(QUESTION, cx);
        self.focus_field(QUESTION, window, cx);
        if input.trim().is_empty() {
            return;
        }
        if input.chars().count() > 4000 {
            self.toast("一次最多发送 4000 字", cx);
            return;
        }
        self.send("chat", json!({"text":input}));
        self.set_value(QUESTION, "", window, cx);
        self.chat.scroll.scroll_to_bottom();
        cx.notify();
    }

    fn chat_header(&mut self, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let badge = if self.state["busy"] == true {
            "正在思考…"
        } else if self.state["chatReady"] == true {
            content(&self.state["prefs"]["chat"]["model"])
        } else {
            "本地陪伴"
        }
        .to_owned();
        let name = content(&self.state["name"]).to_owned();
        let photo = content(&self.state["portrait"]).to_owned();
        row()
            .w_full()
            .flex_shrink_0()
            .gap(px(10.))
            .child(
                div()
                    .size(px(48.))
                    .flex_shrink_0()
                    .rounded_full()
                    .overflow_hidden()
                    .bg(p.surface.blend(p.selection.opacity(0.66)))
                    .child(self.picture(&photo, 48., 48.)),
            )
            .child(
                col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        label(name)
                            .text_size(px(13.5))
                            .line_height(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate(),
                    )
                    .child(hint(p, badge).truncate()),
            )
            .child(
                btn(p, "chat-open-memory", "记忆")
                    .flex_row_reverse()
                    .child(icon("book", 15., p.ink))
                    .on_click(cx.listener(|this, _, _, cx| this.go("memory", cx))),
            )
            .child(
                icon_btn(p, "chat-clear", "trash")
                    .aria_label("清空对话")
                    .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new("清空对话").build(window, cx))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let pet = this.state["id"].clone();
                        this.confirm(
                            "清空这只宠物的对话记录？长期记忆和日记会保留。",
                            cx,
                            move |this, _, _| {
                                if this.state["id"] == pet {
                                    this.send("chat.erase", json!({}));
                                }
                            },
                        );
                    })),
            )
    }

    fn conversation_welcome(&mut self, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let ready = self.state["chatReady"] == true;
        let name = content(&self.state["name"]);
        let who = content(&self.state["persona"]["call_user"]).trim();
        let greeting = if !ready {
            format!("和{name}说说话")
        } else if who.is_empty() {
            "我在听～".into()
        } else {
            format!("我在听，{who}～")
        };
        let frames = items(&self.state["moves"])
            .iter()
            .find(|m| m["id"] == "idle")
            .and_then(|m| m["frames"].as_u64())
            .unwrap_or(1)
            .clamp(1, 16) as usize;
        let strip = content(&self.state["idle"]).to_owned();
        let image = if !strip.is_empty() {
            self.animated_sprite(&strip, frames, 1600 / frames as u64, 146., 158.)
        } else {
            let src = content(&self.state["portrait"]).to_owned();
            self.picture(&src, 146., 158.)
        };
        let note = if ready {
            "可以聊聊今天的事，也可以教我一个新习惯。"
        } else {
            "在模型服务里选好对话模型，就能开始聊天。"
        };
        col()
            .flex_grow(1.)
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .child(image)
            .child(
                label(greeting)
                    .max_w(px(360.))
                    .text_center()
                    .text_size(px(13.5))
                    .line_height(px(20.))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(hint(p, note).max_w(px(360.)).text_center())
            .when(!ready, |this| {
                this.child(
                    primary(p, "chat-configure", "设置对话模型")
                        .on_click(cx.listener(|this, _, _, cx| this.go("settings", cx))),
                )
            })
    }

    fn message_bubble(&self, index: usize, message: &Value, limit: f32, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let mine = message["kind"] == "user";
        let mut at = timestamp(&message["at"], true);
        if message["transient"] == true {
            at.push_str(" · 临时消息");
        }
        let text = content(&message["text"]).to_owned();
        let bubble = div()
            .flex()
            .flex_col()
            .max_w(px(limit))
            .min_w_0()
            .gap(px(5.))
            .group("chat-message")
            .when(mine, |this| this.items_end())
            .when(!mine, |this| this.items_start())
            .child(
                div()
                    .min_w_0()
                    .max_w_full()
                    .rounded(px(8.))
                    .px(px(16.))
                    .py(px(12.))
                    .bg(if mine { p.message } else { p.paper })
                    .border_1()
                    .border_color(p.soft_line())
                    .text_color(p.ink)
                    .text_size(px(13.5))
                    .line_height(px(23.))
                    .child(text.clone()),
            )
            .child(
                row()
                    .gap_1()
                    .when(mine, |this| this.flex_row_reverse())
                    .child(hint(p, at).text_size(px(11.)).line_height(px(16.)))
                    .child(
                        quiet(p, format!("chat-copy-{index}"), "复制")
                            .text_size(px(11.))
                            .text_color(p.muted)
                            .min_h(px(16.))
                            .h(px(16.))
                            .py_0()
                            .px_1()
                            .opacity(0.)
                            .group_hover("chat-message", |s| s.opacity(1.))
                            .focus_visible(|s| s.opacity(1.))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.clone()));
                                this.toast("已复制", cx);
                            })),
                    ),
            );
        row()
            .flex_shrink_0()
            .w_full()
            .when(mine, |this| this.justify_end())
            .child(bubble)
    }

    fn message_feed(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let p = self.theme;
        let messages = items(&self.state["chat"]);
        let limit = ((self.content_width(window) - 16.) * 0.8).min(600.);
        let mut feed = col()
            .gap(px(18.))
            .pt(px(18.))
            .pb(px(18.))
            .px(px(8.))
            .border_t_1()
            .border_color(p.surface.blend(p.line.opacity(0.30)))
            .flex_1()
            .min_h_0()
            .id("chat-messages")
            .overflow_y_scroll()
            .track_scroll(&self.chat.scroll);
        if messages.is_empty() && self.state["busy"] != true {
            feed = feed.child(self.conversation_welcome(cx));
        } else {
            for (index, m) in messages.iter().enumerate() {
                feed = feed.child(self.message_bubble(index, m, limit, cx));
            }
        }
        if self.state["busy"] == true {
            feed = feed.child(
                row()
                    .flex_shrink_0()
                    .px_3()
                    .py_2()
                    .child(icon("sparkles", 15., p.accent))
                    .child(hint(p, "正在想…")),
            );
        }
        if self.state["idea"] == true {
            feed = feed.child(
                row().flex_shrink_0().child(
                    btn(p, "chat-look-idea", "看看新造型的想法")
                        .on_click(cx.listener(|this, _, _, cx| this.go("evolution", cx))),
                ),
            );
        }
        feed.into_any_element()
    }

    fn confirm_attachment(&mut self, task: &'static str, action: &'static str, cx: &mut Context<Self>) {
        if self.state["chatReady"] != true {
            self.go("settings", cx);
            return;
        }
        if self.state["busy"] == true {
            self.toast("请先等当前回复完成，或停止回复。", cx);
            return;
        }
        let recipient = Recipient::current(&self.state);
        let offer = &self.state["drop"];
        let id = content(&offer["id"]).to_owned();
        if id.is_empty() {
            return;
        }
        let prompt = format!(
            "将「{}」的内容发送给 {} 进行{}？图片和 PDF 需要视觉模型，PDF 最多读取前 4 页。",
            names(offer),
            service_label(&self.state),
            action
        );
        self.confirm(prompt, cx, move |this, _, cx| {
            if !recipient.accepts_drop(&this.state, &id) {
                this.toast("附件或模型已变更，请重新选择。", cx);
                return;
            }
            if this.state["busy"] == true {
                this.toast("请先等当前回复完成。", cx);
                return;
            }
            this.send("file.send", json!({"id":id,"task":task}));
        });
    }

    fn offer_panel(&self, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let mut actions = row().flex_wrap();
        for (task, action) in ACTIONS {
            actions = actions.child(
                btn(p, format!("chat-file-{task}"), action)
                    .on_click(cx.listener(move |this, _, _, cx| this.confirm_attachment(task, action, cx))),
            );
        }
        let offer = &self.state["drop"];
        let count = items(&offer["names"]).len();
        card(p)
            .flex_shrink_0()
            .p_2()
            .child(
                row()
                    .w_full()
                    .child(icon("upload", 15., p.accent))
                    .child(label(names(offer)).flex_1().min_w_0().truncate())
                    .when(count > 1, |this| this.child(hint(p, format!("{count} 个文件"))))
                    .child(
                        quiet(p, "chat-cancel-file", "移除")
                            .on_click(cx.listener(|this, _, _, _| this.send("file.cancel", json!({})))),
                    ),
            )
            .child(actions)
    }

    pub(super) fn open_temporary_text(&mut self, cx: &mut Context<Self>) {
        if self.state["chatReady"] != true {
            self.go("settings", cx);
            return;
        }
        if self.state["busy"] == true {
            self.toast("请先等当前回复完成，或停止回复。", cx);
            return;
        }
        self.clear_fields(PASTE);
        self.chat.focus_paste = true;
        self.chat.focus_composer = false;
        let recipient = Recipient::current(&self.state);
        let description = format!(
            "发送给 {}。结果只在聊天页临时显示，关闭窗口后清除。",
            service_label(&self.state)
        );
        self.modal("临时处理文字", cx, move |this, window, cx| {
            let area = this.area(PASTE, "", "粘贴需要解释、翻译或总结的文字", 7, window, cx);
            if std::mem::take(&mut this.chat.focus_paste) {
                this.focus_field(PASTE, window, cx);
            }
            let recipient = recipient.clone();
            col()
                .gap_3()
                .child(area)
                .child(hint(this.theme, description.clone()))
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .child(btn(this.theme, "chat-paste-cancel", "取消").on_click(cx.listener(
                            |this, _, _, cx| {
                                this.clear_fields(PASTE);
                                this.close_modal(cx);
                            },
                        )))
                        .child(
                            primary(this.theme, "chat-paste-send", "发送").on_click(cx.listener(
                                move |this, _, window, cx| {
                                    let text = this.value(PASTE, cx);
                                    let text = text.trim();
                                    if text.is_empty() {
                                        this.focus_field(PASTE, window, cx);
                                        return;
                                    }
                                    if text.chars().count() > 6000 {
                                        this.toast("一次最多处理 6000 字", cx);
                                        return;
                                    }
                                    if !recipient.matches(&this.state) {
                                        this.toast("对话模型已变更，请重新确认。", cx);
                                        return;
                                    }
                                    if this.state["busy"] == true {
                                        this.toast("请先等当前回复完成。", cx);
                                        return;
                                    }
                                    this.send("paste", json!({"text":text}));
                                    this.clear_fields(PASTE);
                                    this.close_modal(cx);
                                },
                            )),
                        ),
                )
        });
    }

    fn composer(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let placeholder = format!("想和{}说点什么？", content(&self.state["name"]));
        let input = self.area(QUESTION, "", &placeholder, 2, window, cx);
        if std::mem::take(&mut self.chat.focus_composer) {
            self.focus_field(QUESTION, window, cx);
        }
        let busy = self.state["busy"] == true;
        let text = if busy {
            "停止"
        } else if self.state["chatReady"] == true {
            "发送"
        } else {
            "设置模型"
        };
        let submit = primary(p, "chat-send", text).when(!busy && self.state["chatReady"] == true, |button| {
            button
                .flex_row_reverse()
                .child(icon("send", 14., p.button_pair().1))
        });
        card(p)
            .bg(p.surface)
            .rounded(px(12.))
            .px(px(12.))
            .py(px(10.))
            .gap(px(4.))
            .child(input)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .child(
                        hint(p, "Enter 发送 · Shift + Enter 换行")
                            .pl(px(6.))
                            .text_size(px(12.)),
                    )
                    .child(
                        row()
                            .gap(px(10.))
                            .child(
                                btn(p, "chat-paste", "临时处理文字")
                                    .px(px(7.))
                                    .py(px(4.))
                                    .on_click(cx.listener(|this, _, _, cx| this.open_temporary_text(cx))),
                            )
                            .child(
                                icon_btn(p, "chat-preferences", "settings")
                                    .bg(Hsla::transparent_black())
                                    .border_color(Hsla::transparent_black())
                                    .aria_label("模型设置")
                                    .tooltip(|window, cx| {
                                        gpui_component::tooltip::Tooltip::new("模型设置").build(window, cx)
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| this.go("settings", cx))),
                            )
                            .child(
                                submit.on_click(
                                    cx.listener(|this, _, window, cx| this.send_question(window, cx)),
                                ),
                            ),
                    ),
            )
    }

    pub(super) fn conversation_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let mut body = col()
            .flex_1()
            .min_h_0()
            .gap(px(12.))
            .child(self.chat_header(cx))
            .child(self.message_feed(window, cx));
        if self.state["drop"].is_object() {
            body = body.child(self.offer_panel(cx));
        }
        if let Some(error) = self.state["chatError"].as_str().filter(|s| !s.is_empty()) {
            body = body.child(label(error.to_owned()).text_color(p.red).flex_shrink_0());
        }
        body.child(self.composer(window, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Value {
        json!({"id":"demo","chatReady":true,"prefs":{"chat":{"base":"https://model.invalid/v1","model":"sample"}},
          "drop":{"id":"one","names":["demo.txt"]},"chat":[]})
    }

    #[test]
    fn file_permission_expires_when_any_destination_or_the_drop_changes() {
        let original = fixture();
        let recipient = Recipient::current(&original);
        assert!(recipient.accepts_drop(&original, "one"));
        for (key, value) in [
            ("/id", json!("other")),
            ("/chatReady", json!(false)),
            ("/prefs/chat/base", json!("https://other.invalid/v1")),
            ("/prefs/chat/model", json!("other-model")),
            ("/drop/id", json!("two")),
        ] {
            let mut next = original.clone();
            *next.pointer_mut(key).unwrap() = value;
            assert!(!recipient.accepts_drop(&next, "one"));
        }
    }

    #[test]
    fn only_conversation_changes_move_the_scroll_anchor() {
        let mut state = fixture();
        let first = signature(&state);
        state["now"] = json!(1700000000);
        state["vitals"] = json!({"energy":50});
        assert_eq!(signature(&state), first);
        state["chat"] = json!([{"kind":"pet","text":"你好","transient":true}]);
        assert_ne!(signature(&state), first);
    }
}
