//! Native conversation, memory and time pages. Durable records and alarms
//! remain owned by the desktop actor. Editors are scoped to the current pet.
mod conversation;
mod organizer;

use super::*;
use chrono::{DateTime, Local};
use gpui_component::date_picker::DatePickerState;

pub(super) const QUESTION: &str = "chat.question";
const PASTE: &str = "chat.paste";
const MEMORY: &str = "chat.memory";
const REMINDER: &str = "chat.reminder";
const MINUTES: &str = "chat.minutes";

#[derive(Default)]
pub(super) struct State {
    scroll: ScrollHandle,
    last_messages: Option<u64>,
    focus_composer: bool,
    focus_paste: bool,
    diary: bool,
    picker: Option<Entity<DatePickerState>>,
}

fn content(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

fn items(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn timestamp(value: &Value, compact: bool) -> String {
    let Some(t) = value.as_i64().and_then(|t| DateTime::from_timestamp(t, 0)) else {
        return String::new();
    };
    let mask = if compact {
        "%-m月%-d日 %H:%M"
    } else {
        "%Y-%m-%d %H:%M"
    };
    t.with_timezone(&Local).format(mask).to_string()
}

fn same_entry(key: &str, saved: &Value, pet: &Value, current: &str) -> bool {
    let form = match key {
        MEMORY => "memory",
        REMINDER => "remind",
        _ => return false,
    };
    saved["form"] == form && saved["pet"] == *pet && saved["text"] == current
}

impl House {
    pub(super) fn render_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        match self.page.as_str() {
            "memory" => self.memory_page(window, cx),
            "time" => self.time_page(window, cx),
            _ => self.conversation_page(window, cx),
        }
    }

    pub(super) fn receive_chat(
        &mut self,
        event: &str,
        payload: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            "enter" => {
                self.chat.focus_paste = false;
                if self.page == "time"
                    && self.value(REMINDER, cx).trim().is_empty()
                    && self
                        .chat
                        .picker
                        .as_ref()
                        .and_then(|state| state.read(cx).date_time().start())
                        .is_some_and(|date| date <= Local::now().naive_local())
                {
                    self.chat.picker = None;
                }
                self.chat.focus_composer = self.page == "chat";
                if self.chat.focus_composer {
                    self.chat.last_messages = None;
                    self.chat.scroll.scroll_to_bottom();
                }
            }
            "state" if self.page == "chat" => self.follow_conversation(),
            "paste" if self.page == "chat" => self.open_temporary_text(cx),
            "submit" => match (self.page.as_str(), payload.as_str()) {
                ("chat", Some(QUESTION)) => self.send_question(window, cx),
                ("memory", Some(MEMORY)) if !self.chat.diary => self.add_memory(window, cx),
                ("time", Some(MINUTES)) => self.start_countdown(window, cx),
                ("time", Some(REMINDER)) => self.add_reminder(window, cx),
                _ => {}
            },
            "formSaved" => {
                let (key, page) = match payload["form"].as_str() {
                    Some("memory") => (MEMORY, "memory"),
                    Some("remind") => (REMINDER, "time"),
                    _ => return,
                };
                if self.has_field(key) && same_entry(key, payload, &self.state["id"], &self.value(key, cx)) {
                    self.set_value(key, "", window, cx);
                    if self.page == page && (key != MEMORY || !self.chat.diary) {
                        self.focus_field(key, window, cx);
                    }
                    cx.notify();
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acknowledgement_must_match_the_pet_form_and_unchanged_editor() {
        let saved = json!({"form":"memory","pet":"pet-a","text":"喜欢风铃"});
        assert!(same_entry(MEMORY, &saved, &json!("pet-a"), "喜欢风铃"));
        assert!(!same_entry(MEMORY, &saved, &json!("pet-b"), "喜欢风铃"));
        assert!(!same_entry(MEMORY, &saved, &json!("pet-a"), "新草稿"));
        assert!(!same_entry(REMINDER, &saved, &json!("pet-a"), "喜欢风铃"));
    }
}
