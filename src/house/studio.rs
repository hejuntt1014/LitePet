//! Native draft editor. Drawing, validation and persistence stay with Studio.
//! Only a deliberate button action can carry a drawing budget.
use super::*;
use std::sync::atomic::{AtomicU64, Ordering};
mod model;
use model::{
    Form, MOODS, Pending, Revision, STYLES, adoption, has_looks, has_rows, list, missing_rows, selected,
    short, text,
};
mod choices;
mod compose;
mod review;
mod styles;

static REQUEST: AtomicU64 = AtomicU64::new(1);

fn studio_card(p: Palette) -> Div {
    card(p).gap(px(17.))
}

fn studio_soft(p: Palette) -> Hsla {
    p.surface.blend(p.selection.opacity(0.66 * 0.55))
}

fn studio_strong(text: impl Into<SharedString>) -> Div {
    label(text)
        .text_size(px(15.))
        .line_height(px(22.))
        .font_weight(FontWeight::SEMIBOLD)
}

fn studio_note(p: Palette, text: impl Into<SharedString>) -> Div {
    hint(p, text).text_size(px(12.)).line_height(px(20.))
}

fn studio_cta(
    p: Palette,
    id: &'static str,
    glyph: &str,
    text: impl Into<SharedString>,
) -> gpui::Stateful<Div> {
    let text = text.into();
    primary(p, id, "").aria_label(text.clone()).gap_0().child(
        row()
            .gap(px(5.))
            .child(icon(glyph, 14., p.button_pair().1))
            .child(text),
    )
}

fn studio_banner(p: Palette) -> Div {
    row()
        .w_full()
        .gap(px(11.))
        .px(px(17.))
        .py(px(13.))
        .rounded(px(15.))
        .bg(p.surface.blend(p.selection.opacity(0.66)))
        .text_color(p.accent)
}

fn selection_ring(color: Hsla) -> Vec<gpui::BoxShadow> {
    vec![gpui::BoxShadow::new(px(0.), px(0.), color).spread_radius(px(1.))]
}

#[derive(Default)]
pub(super) struct State {
    draft: Arc<Value>,
    form: Form,
    samples: Arc<Value>,
    requested: bool,
    pending: Option<Pending>,
    edited: bool,
    more: bool,
    expanded: bool,
    focus_after: Option<&'static str>,
    player: review::Playback,
    focus: Vec<gpui::FocusHandle>,
}

impl State {
    fn revision(&self) -> Option<Revision> {
        Revision::read(&self.draft)
    }
    fn busy(&self) -> bool {
        self.draft["job"].is_object()
    }
    fn locked(&self) -> bool {
        self.busy() || self.pending.is_some()
    }
    fn can_edit(&self) -> bool {
        !self.busy() && self.pending.as_ref().is_none_or(|p| p.manual)
    }
    fn load(&mut self, draft: &Value, enter: bool) -> bool {
        let Some(next) = Revision::read(draft) else {
            return false;
        };
        if !enter && self.revision() == Some(next) {
            return false;
        }
        let carry = !enter && self.pending.as_ref().is_some_and(|p| p.carries(draft));
        let replace = !carry
            && (enter
                || self.revision().is_none_or(|old| old.id != next.id)
                || next.id == 0 && !draft["job"].is_object());
        if replace {
            self.more = false;
            self.expanded = false;
            self.focus.clear();
            self.player = review::Playback::default();
        }
        if !carry {
            self.form = Form::read(draft);
            self.edited = false;
        }
        self.draft = Arc::new(draft.clone());
        self.pending = None;
        replace
    }
    fn result(&mut self, reply: &Value) {
        let Some(ticket) = self.pending.as_ref() else {
            return;
        };
        if reply["request"].as_u64() != Some(ticket.sequence) {
            return;
        }
        let accepted = Revision::read(reply);
        if reply["ok"] != true || accepted == self.revision() {
            self.pending = None;
            self.focus_after = None;
        } else if let Some(ticket) = &mut self.pending {
            ticket.accepted = accepted;
        }
    }
    fn data(&self) -> Value {
        let mut data = self.form.payload();
        data["id"] = self.draft["id"].clone();
        data["revision"] = self.draft["revision"].clone();
        data
    }
}

impl House {
    pub(super) fn studio_shortcut(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.page != "studio" || self.picking || self.studio.revision().is_none() || self.studio.locked() {
            return;
        }
        self.scroll_top(cx);
        if self.studio.form.fresh(&self.studio.draft) {
            self.focus_field("studio.prompt", window, cx);
        } else {
            self.studio.focus_after = Some("studio.prompt");
            self.studio_submit("studio.open", json!({"target":0}), cx);
        }
    }

    pub(super) fn receive_studio(
        &mut self,
        event: &str,
        payload: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            "styleSamples" => {
                self.studio.samples = Arc::new(payload.clone());
                self.studio.requested = true;
                if self.page == "studio" {
                    cx.notify()
                }
            }
            "studio.result" => {
                self.studio.result(payload);
                if self.page == "studio" {
                    cx.notify()
                }
            }
            "leave" | "closing" if self.page == "studio" => {
                self.studio_flush();
                self.studio.pending = None;
                self.studio.focus_after = None;
                if !self.studio.samples.is_object() {
                    self.studio.requested = false;
                }
            }
            "enter" | "state" if self.page == "studio" => {
                let d = &self.state["studio"];
                let show_samples = d.is_object() && d["outfit"] != true && !has_looks(d);
                if self.studio.load(d, event == "enter") {
                    self.clear_fields("studio.");
                }
                if show_samples && !self.studio.requested {
                    self.studio.requested = true;
                    self.send("studio.samples", json!({}));
                }
            }
            "input" if self.page == "studio" && self.studio.can_edit() => {
                let key = text(payload);
                if !key.starts_with("studio.") || !self.has_field(key) {
                    return;
                }
                let variant = selected(&self.studio.draft);
                let mut input = self.value(key, cx);
                if let Some(max) = Form::limit(key)
                    && let Some((end, _)) = input.char_indices().nth(max)
                {
                    input.truncate(end);
                    self.set_value(key, input.clone(), window, cx);
                }
                if self.studio.form.input(key, &input, variant) {
                    self.studio_changed(cx);
                }
            }
            // Enter can save an edit, but never starts a paid request.
            "submit" if self.page == "studio" && text(payload).starts_with("studio.") => {
                if !self.studio.locked() {
                    self.studio_submit("studio.save", json!({"manual":true}), cx);
                }
            }
            _ => {}
        }
    }

    fn studio_autosave(&self, flush: bool) {
        if !self.studio.edited || self.studio.busy() || self.studio.revision().is_none() {
            return;
        }
        let mut data = self.studio.data();
        data["flush"] = flush.into();
        if let Some(request) = self.studio.pending.as_ref().filter(|p| p.manual) {
            data["afterSave"] = request.sequence.into();
        }
        self.send("studio.autosave", data);
    }

    fn studio_flush(&mut self) {
        self.studio_autosave(true);
        self.studio.edited = false;
    }

    fn studio_changed(&mut self, cx: &mut Context<Self>) {
        self.studio.edited = true;
        if let Some(p) = &mut self.studio.pending {
            p.typed = true;
        }
        self.studio_autosave(false);
        cx.notify();
    }

    fn studio_settings(&mut self, cx: &mut Context<Self>) {
        self.studio_flush();
        self.go("settings", cx);
    }

    fn studio_submit(&mut self, action: &'static str, extra: Value, cx: &mut Context<Self>) {
        if self.page != "studio"
            || self.picking
            || self.studio.revision().is_none()
            || self.studio.pending.is_some()
            || (self.studio.busy() && !matches!(action, "studio.stop" | "studio.view"))
        {
            return;
        }
        if let Some(calls) = extra["calls"].as_u64() {
            if calls == 0 {
                return;
            }
            if self.state["imageReady"] != true {
                self.studio_settings(cx);
                return;
            }
            if self.state["drawing"] == true {
                self.toast("请等待当前绘图完成", cx);
                return;
            }
        }
        let sequence = REQUEST.fetch_add(1, Ordering::Relaxed);
        let mut body = self.studio.data();
        if let (Some(fields), Value::Object(extras)) = (body.as_object_mut(), extra) {
            fields.extend(extras);
        }
        body["request"] = sequence.into();
        self.studio.pending = Some(Pending {
            sequence,
            manual: body["manual"] == true,
            typed: false,
            accepted: None,
        });
        self.send(action, body);
        // A lost reply may request a fresh snapshot, never a second generation.
        let timeout = cx.background_executor().timer(Duration::from_secs(20));
        cx.spawn(async move |this, cx| {
            timeout.await;
            let _ = this.update(cx, |this, cx| {
                if this.page == "studio"
                    && this
                        .studio
                        .pending
                        .as_ref()
                        .is_some_and(|p| p.sequence == sequence)
                {
                    this.studio.pending = None;
                    this.studio.focus_after = None;
                    this.toast("尚未收到操作结果，请检查当前草稿。", cx);
                    this.send("page", json!({"page":"studio"}));
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn studio_generate(&mut self, cx: &mut Context<Self>) {
        if self.state["imageReady"] != true {
            return self.studio_settings(cx);
        }
        let d = &self.studio.draft;
        let outfit = d["outfit"] == true;
        if self.studio.form.prompt.trim().is_empty() && (outfit || text(&d["source"]).is_empty()) {
            self.toast(
                if outfit {
                    "请描述新造型"
                } else {
                    "请描述外观或添加参考图"
                },
                cx,
            );
            return;
        }
        let calls = self.studio.form.preview_calls(d);
        self.studio_submit("studio.generate", json!({"calls":calls}), cx);
    }

    fn studio_adopt(&mut self, partial: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.studio.locked() {
            return;
        }
        let d = &self.studio.draft;
        let decision = match adoption(
            d,
            &self.studio.form,
            &self.state["id"],
            &self.state["outfitNames"],
            partial,
        ) {
            Ok(decision) => decision,
            Err(message) => {
                self.studio.expanded = true;
                if self.studio.form.name().is_empty() || d["outfitFor"] == self.state["id"] {
                    self.scroll_top(cx);
                    if self.has_field("studio.name") {
                        self.focus_field("studio.name", window, cx)
                    } else {
                        self.studio.focus_after = Some("studio.name");
                    }
                }
                self.toast(message, cx);
                cx.notify();
                return;
            }
        };
        let revision = self.studio.revision();
        let look = d["look"] == true;
        self.confirm(decision.question, cx, move |this, _, cx| {
            if revision != this.studio.revision() {
                return;
            }
            this.studio_submit(
                "studio.adopt",
                json!({"partial":partial,"confirm":true,
                "acceptMissing":partial,"look":look,"replaceOutfit":decision.replace}),
                cx,
            );
        });
    }

    fn studio_egg(&self, window: &mut Window, stopping: bool) -> Div {
        let step = if stopping { 0 } else { self.frame(160, 8, window) };
        let lift = [0., 0., 2., 4., 2., 0., 1., 0.][step];
        let shell = div()
            .absolute()
            .bottom(px(lift))
            .left(px(2.))
            .w(px(30.))
            .h(px(36.))
            .rounded(px(15.))
            .bg(rgb(0xfff9df))
            .border_2()
            .border_color(rgb(0xb07a38))
            .children([(3., 16., 6.), (14., 6., 5.), (17., 21., 8.)].map(|(x, y, r)| {
                div()
                    .absolute()
                    .top(px(y))
                    .left(px(x))
                    .size(px(r))
                    .rounded_full()
                    .bg(rgb(0xedbf69))
            }));
        div()
            .relative()
            .flex_shrink_0()
            .w(px(34.))
            .h(px(37.))
            .child(shell)
    }

    pub(super) fn render_studio(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let d = self.studio.draft.clone();
        if !d.is_object() {
            return col().child(hint(p, "正在读取草稿…"));
        }
        let chosen = d["candidates"][selected(&d)]["ready"] == true;
        let motion = chosen && has_rows(&d);
        let mut body = col().gap(px(16.)).child(self.studio_header(&d, window, cx));
        let job = &d["job"];
        if job["key"] == "source" {
            body = body.child(
                studio_banner(p)
                    .child(icon("image", 17., p.accent))
                    .child(label("正在读取参考图…")),
            );
        } else if job.is_object() {
            let stopping = job["stopping"] == true;
            let state = if stopping {
                "等待本次请求结束".to_string()
            } else {
                format!("正在绘制{}", text(&job["label"]))
            };
            body = body.child(
                studio_banner(p)
                    .child(self.studio_egg(window, stopping))
                    .child(
                        col()
                            .flex_1()
                            .gap(px(3.))
                            .child(studio_strong(state))
                            .child(studio_note(
                                p,
                                format!("{} / {} 次调用 · 结果自动保存到本机", job["index"], job["total"]),
                            )),
                    )
                    .when(!stopping, |r| {
                        r.child(
                            btn(p, "studio-stop", "")
                                .aria_label("暂停")
                                .gap_0()
                                .child(row().gap(px(5.)).child(icon("pause", 14., p.ink)).child("暂停"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.studio_submit("studio.stop", json!({}), cx)
                                })),
                        )
                    }),
            );
        } else {
            let note = text(&d["notice"]);
            let explained = list(&d["candidates"])
                .iter()
                .chain(
                    list(&d["rows"])
                        .iter()
                        .filter(|r| r["key"] == d["focus"])
                        .map(|r| &r["result"]),
                )
                .any(|r| !text(&r["error"]).is_empty() && note.ends_with(text(&r["error"])));
            if !note.is_empty() && !explained && !(d["saved"] == true && self.studio.edited) {
                let color = if d["saved"] == true { p.positive } else { p.link };
                body = body.child(
                    studio_banner(p)
                        .child(icon("info", 17., color))
                        .child(label(note.to_owned()).text_color(color).flex_1()),
                );
            }
        }
        if !has_looks(&d) {
            body = body.child(self.studio_composer(&d, window, cx));
        } else {
            body = body.child(self.studio_choices(&d, chosen, motion, window, cx));
            if motion {
                body = body.child(self.studio_review(&d, window, cx));
            }
            if chosen && !self.studio.busy() && missing_rows(&d) > 0 {
                body = body.child(self.studio_hatch(&d, cx));
            }
        }
        if !self.studio.locked()
            && let Some(key) = self.studio.focus_after.take()
        {
            let weak = cx.weak_entity();
            let target = self.studio.revision();
            window.on_next_frame(move |window, cx| {
                let _ = weak.update(cx, |this, cx| {
                    if this.page == "studio" && this.studio.revision() == target {
                        this.focus_field(key, window, cx);
                    }
                });
            });
        }
        body
    }
}

#[cfg(test)]
mod tests;
