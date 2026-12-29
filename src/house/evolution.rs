//! Native move library, wardrobe, and offline habit controls.
mod editor;
mod habits;
mod library;
mod preview;
mod rule_form;
mod wardrobe;

use super::*;
use editor::Edit;

#[derive(Default)]
pub(super) struct State {
    scope: Option<Owner>,
    editor: Option<editor::Editor>,
    preview: Option<preview::Track>,
    habit: Option<rule_form::Draft>,
}

#[derive(Clone, PartialEq, Eq)]
struct Owner {
    pet: String,
    look: String,
}

impl Owner {
    fn read(state: &Value) -> Self {
        Self {
            pet: word(&state["id"]).into(),
            look: word(&state["evolution"]["active"]).into(),
        }
    }
}

fn word(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn choices(values: &[(&str, &str)]) -> Vec<(String, String)> {
    values
        .iter()
        .map(|&(id, text)| (id.into(), text.into()))
        .collect()
}
fn heading(text: impl Into<SharedString>) -> Div {
    label(text).font_weight(FontWeight::SEMIBOLD).text_size(px(15.))
}
fn field_cell(p: Palette, name: &'static str, content: impl IntoElement) -> Div {
    col()
        .flex_1()
        .min_w(px(0.))
        .gap_1()
        .child(hint(p, name))
        .child(content)
}

impl House {
    pub(super) fn render_evolution(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        if self.page == "habits" {
            return self.ev_habits(window, cx);
        }
        let p = self.theme;
        if !self.state["evolution"].is_object() {
            return col().child(hint(p, "正在读取动作库…"));
        }
        col()
            .gap_3()
            .child(self.ev_wardrobe(cx))
            .child(self.ev_status(cx))
            .child(self.ev_library(cx))
    }

    pub(super) fn receive_evolution(
        &mut self,
        event: &str,
        payload: &Value,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event == "leave" && matches!(self.page.as_str(), "evolution" | "habits") {
            self.evolution = State::default();
            self.clear_fields("evolution.");
            return;
        }
        if self.page == "habits" {
            if event == "submit" && word(payload).starts_with("evolution.habit.") {
                self.ev_save_habit(cx);
            }
            return;
        }
        if self.page != "evolution" {
            return;
        }
        match event {
            "enter" | "state" if self.state["evolution"].is_object() => {
                let owner = Owner::read(&self.state);
                if self.evolution.scope.as_ref() != Some(&owner) {
                    if self.evolution.scope.is_some()
                        && (self.evolution.editor.is_some() || self.evolution.preview.is_some())
                    {
                        self.close_modal(cx);
                    }
                    self.clear_fields("evolution.move.");
                    self.evolution.editor = None;
                    self.evolution.preview = None;
                    self.evolution.scope = Some(owner);
                }
            }
            "preview" => {
                if let Some(track) = self.evolution.preview.as_mut()
                    && track.load(payload)
                {
                    cx.notify();
                }
            }
            "submit" if word(payload).starts_with("evolution.move.") => self.ev_save_edit(cx),
            _ => {}
        }
    }

    fn ev_item(&self, id: &str) -> Option<&Value> {
        list(&self.state["evolution"]["items"])
            .iter()
            .find(|p| p["pose"]["id"] == id)
    }

    fn ev_busy(&self) -> bool {
        self.state["drawing"] == true
            || self.state["working"] == true
            || self.state["evolution"]["running"].is_object()
    }

    fn ev_send(&self, action: &str, mut fields: Value) {
        if action == "evo.play" && self.state["prefs"]["show"] == false {
            self.send("show", json!({"show":true}));
        }
        fields["look"] = self.state["evolution"]["active"].clone();
        self.send(action, fields);
    }

    fn ev_close(&mut self, cx: &mut Context<Self>) {
        self.evolution.preview = None;
        self.evolution.editor = None;
        self.clear_fields("evolution.move.");
        self.close_modal(cx);
    }

    // A confirmation belongs to the pet, its look and the model endpoint
    // shown when it was opened. These may change while the dialog is up.
    fn ev_confirm(
        &mut self,
        message: String,
        action: &'static str,
        fields: Value,
        close: bool,
        cx: &mut Context<Self>,
    ) {
        let owner = Owner::read(&self.state);
        let endpoint = self.state["prefs"]["image"].clone();
        let paid = matches!(action, "evo.draw" | "evo.alpha");
        self.confirm(message, cx, move |this, _, cx| {
            if this.page != "evolution" || Owner::read(&this.state) != owner {
                return;
            }
            if paid {
                if !this.state["imageReady"].as_bool().unwrap_or_default()
                    || this.state["prefs"]["image"] != endpoint
                {
                    this.toast("请重新确认生图服务", cx);
                    return;
                }
                if this.ev_busy() {
                    this.toast("请等待当前绘图完成", cx);
                    return;
                }
                if action == "evo.alpha" && this.state["evolution"]["opaque"]["id"] != fields["id"] {
                    this.toast("请重新选择待抠图的动作", cx);
                    return;
                }
            }
            this.ev_send(action, fields.clone());
            if close {
                this.ev_close(cx)
            }
        });
    }
}
