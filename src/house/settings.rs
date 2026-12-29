//! Native settings. Drafts last across tabs and are discarded on leaving the page.
use super::*;
use crate::provider::{Auth, Kind};
use std::collections::BTreeMap;

mod form;
mod models;
mod preferences;
use form::{Draft, Key, Models, NUMBERS, Section, Slot, permissions};

#[derive(Clone, Copy)]
struct Submission {
    section: Section,
    revision: u64,
    key_edits: [u64; 2],
    startup: Option<bool>,
}

#[derive(Clone, Copy)]
struct Probe {
    slot: Slot,
    id: u64,
    stale: bool,
}

#[derive(Default)]
pub(super) struct State {
    tab: Section,
    draft: Draft,
    models: Option<Models>,
    revisions: [u64; 4],
    key_edits: [u64; 2],
    errors: BTreeMap<Section, String>,
    saving: Option<Submission>,
    refresh: Option<Submission>,
    clearing: Option<Slot>,
    testing: Option<Probe>,
    results: [Option<(bool, String)>; 2],
}

impl State {
    fn form(&self, state: &Value) -> Models {
        self.models.clone().unwrap_or_else(|| Models::read(state))
    }
    fn busy(&self) -> bool {
        self.saving.is_some() || self.clearing.is_some() || self.refresh.is_some()
    }
    fn submission(&self, section: Section) -> Submission {
        Submission {
            section,
            revision: self.revisions[section as usize],
            key_edits: self.key_edits,
            startup: self
                .draft
                .startup
                .change()
                .filter(|_| section == Section::Desktop),
        }
    }

    fn begin_save(&mut self, request: Submission) {
        self.errors.remove(&request.section);
        self.draft.begin_save(request.section);
        self.saving = Some(request);
    }

    /// A service edit and a password edit have separate lifetimes. A successful
    /// submission retires the exact masked inputs it used, never a newer entry.
    fn acknowledged(&mut self, scope: &str) -> [bool; 2] {
        let Some(request) = self.saving else {
            return [false; 2];
        };
        let model = request.section == Section::Model;
        let expected = if model { "model" } else { "settings" };
        if scope != expected {
            return [false; 2];
        }
        self.saving = None;
        self.refresh = Some(request);
        if !model {
            return [false; 2];
        }
        Slot::ALL.map(|slot| {
            let i = slot as usize;
            if self.key_edits[i] != request.key_edits[i] {
                return false;
            }
            if let Some(form) = &mut self.models {
                // The backend switches Auto to Saved when it accepts a new key.
                if form.pending_key(slot) {
                    form.endpoints[i].auth = Auth::Saved;
                }
                form.destinations[i] = None;
            }
            true
        })
    }

    fn saved_snapshot(&mut self, state: &Value) -> Option<Section> {
        let request = self.refresh.take()?;
        let section = request.section;
        self.draft.finish_save(state, request.startup);
        if self.revisions[section as usize] != request.revision {
            return None;
        }
        if section == Section::Model {
            self.models = None;
            self.results = [None, None];
        } else {
            self.draft.reset(section);
        }
        Some(section)
    }

    fn failed_save(&mut self, state: &Value) -> Option<Section> {
        let request = self.saving.take()?;
        self.draft.finish_save(state, None);
        Some(request.section)
    }

    fn key_input(&mut self, form: &mut Models, slot: Slot, entered: bool) {
        let index = slot as usize;
        self.key_edits[index] = self.key_edits[index].wrapping_add(1);
        form.destinations[index] = entered.then(|| form::Destination::from(form.endpoint(slot)));
    }

    fn touch(&mut self, section: Section) {
        self.errors.remove(&section);
        self.revisions[section as usize] = self.revisions[section as usize].wrapping_add(1);
    }
    fn dirty(&self, section: Section, state: &Value) -> bool {
        if section == Section::Model {
            self.models.as_ref().is_some_and(|form| form.changed(state))
        } else {
            self.draft.dirty(section)
        }
    }
    fn invalidate(&mut self, slot: Slot) {
        self.results[slot as usize] = None;
        if let Some(probe) = &mut self.testing
            && probe.slot == slot
        {
            probe.stale = true;
        }
    }
    fn update_model(&mut self, form: Models, slot: Slot) {
        self.touch(Section::Model);
        self.invalidate(slot);
        if slot == Slot::Chat && form.endpoint(Slot::Image).auth == Auth::Chat {
            self.invalidate(Slot::Image);
        }
        self.models = Some(form);
    }
    fn report(&mut self, payload: &Value) {
        let Some(probe) = self.testing else { return };
        if payload["testId"].as_u64() != Some(probe.id)
            || payload["purpose"].as_str() != Some(probe.slot.key())
        {
            return;
        }
        self.testing = None;
        if !probe.stale {
            let message = payload["text"].as_str().unwrap_or("未收到测试结果").to_owned();
            self.results[probe.slot as usize] = Some((payload["ok"] == true, message));
        }
    }
}

fn settings_heading(p: Palette, symbol: &str, text: &'static str) -> Div {
    row()
        .gap(px(7.))
        .child(icon(symbol, 15., p.accent))
        .child(label(text).font_weight(FontWeight::SEMIBOLD))
}

fn settings_tag(p: Palette, text: impl Into<SharedString>) -> Div {
    hint(p, text)
        .text_size(px(11.))
        .line_height(px(16.))
        .text_color(p.link)
        .font_weight(FontWeight::MEDIUM)
        .max_w(relative(0.52))
        .text_right()
        .px(px(7.))
        .py(px(3.))
        .rounded(px(8.))
        .bg(p.surface.blend(p.selection.opacity(0.66)))
}

fn settings_row(
    p: Palette,
    name: &'static str,
    description: impl Into<String>,
    control: impl IntoElement,
) -> Div {
    let text = description.into();
    row()
        .w_full()
        .min_h(px(52.))
        .py(px(8.))
        .justify_between()
        .gap(px(12.))
        .child(
            col()
                .flex_1()
                .min_w_0()
                .gap(px(3.))
                .max_w(relative(0.8))
                .child(label(name))
                .when(!text.is_empty(), |el| el.child(hint(p, text))),
        )
        .child(control)
}

impl House {
    pub(super) fn receive_settings(
        &mut self,
        event: &str,
        payload: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(self.page.as_str(), "settings" | "brain") {
            return;
        }
        match event {
            "leave" | "closing" => {
                self.clear_fields("settings.");
                self.settings = State::default();
            }
            "enter" => {
                self.clear_fields("settings.");
                self.settings = State::default();
                if self.page == "brain" {
                    self.settings.tab = Section::Brain;
                }
                self.settings.draft.sync_destination(&self.state);
            }
            "state" => {
                self.settings.draft.sync_destination(&self.state);
                if let Some(section) = self.settings.saved_snapshot(&self.state) {
                    self.clear_fields(&format!("settings.{}.", section.key()));
                }
                self.settings_startup();
            }
            "input" | "submit" => {
                let Some(key) = payload.as_str().filter(|key| key.starts_with("settings.")) else {
                    return;
                };
                if !self.has_field(key) {
                    return;
                }
                if event == "submit" {
                    if key.starts_with(&format!("settings.{}.", self.settings.tab.key())) {
                        self.submit_settings(window, cx);
                    }
                } else if key.starts_with("settings.model.") {
                    self.settings_model_input(key, cx);
                } else if let Some((name, ..)) = NUMBERS.iter().find(|(name, ..)| name.field() == key) {
                    let input = self.value(key, cx);
                    let raw = input
                        .trim()
                        .parse::<u32>()
                        .map(Value::from)
                        .unwrap_or_else(|_| Value::String(input));
                    self.settings_change(*name, raw, cx);
                }
            }
            "startupStatus" if self.settings.draft.startup.requested => {
                self.settings.draft.startup.receive(payload);
            }
            "saved" => {
                let retire = self.settings.acknowledged(payload.as_str().unwrap_or_default());
                for slot in Slot::ALL {
                    if retire[slot as usize] {
                        self.clear_fields(&slot.field("secret"));
                    }
                }
            }
            "modelCleared" => {
                if let Some(slot) = self.settings.clearing
                    && payload["purpose"].as_str() == Some(slot.key())
                {
                    self.settings.clearing = None;
                }
            }
            "tested" => self.settings.report(payload),
            "error" => {
                let section = if let Some(failed) = self.settings.failed_save(&self.state) {
                    failed
                } else if self.settings.clearing.take().is_some() {
                    Section::Model
                } else {
                    return;
                };
                self.settings
                    .errors
                    .insert(section, payload.as_str().unwrap_or("设置操作失败").to_owned());
            }
            _ => return,
        }
        cx.notify();
    }

    fn settings_startup(&mut self) {
        let startup = &mut self.settings.draft.startup;
        if self.settings.tab == Section::Desktop && !startup.requested {
            startup.requested = true;
            self.send("startup.status", json!({}));
        }
    }

    fn settings_change(&mut self, key: Key, value: Value, cx: &mut Context<Self>) {
        self.settings.draft.change(&self.state, key, value);
        self.settings.touch(key.section());
        cx.notify();
    }

    fn settings_error(&mut self, text: String, cx: &mut Context<Self>) {
        self.settings.errors.insert(self.settings.tab, text.clone());
        self.toast(text, cx);
        cx.notify();
    }

    fn submit_settings(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.settings.busy() {
            return;
        }
        let section = self.settings.tab;
        let request = self.settings.submission(section);
        if section == Section::About {
            return;
        }
        if section == Section::Model {
            match self.settings_model_payload(None, cx) {
                Ok(data) => self.settings_send(request, data, cx),
                Err(reason) => self.settings_error(reason, cx),
            }
            return;
        }
        let data = match self.settings.draft.payload(section, &self.state) {
            Ok(data) => data,
            Err(reason) => {
                self.settings_error(reason, cx);
                return;
            }
        };
        let confirm = permissions(&self.state, &data);
        if confirm.is_empty() {
            self.settings_send(request, data, cx);
        } else {
            let prompt = format!("确认开启以下权限？\n\n{}", confirm.join("\n\n"));
            self.confirm(prompt, cx, move |this, _, cx| {
                if this.settings.busy() || this.settings.tab != section {
                    return;
                }
                let current = this.settings.draft.payload(section, &this.state);
                match current {
                    Ok(next)
                        if this.settings.revisions[section as usize] == request.revision
                            && permissions(&this.state, &next) == confirm =>
                    {
                        this.settings_send(request, next, cx)
                    }
                    _ => this.settings_error("请核对当前权限后重新保存。".into(), cx),
                }
            });
        }
    }

    fn settings_send(&mut self, request: Submission, data: Value, cx: &mut Context<Self>) {
        self.settings.begin_save(request);
        self.send(
            if request.section == Section::Model {
                "model.save"
            } else {
                "settings"
            },
            data,
        );
        cx.notify();
    }

    pub(super) fn render_settings_footer(&self, cx: &mut Context<Self>) -> Option<Div> {
        let p = self.theme;
        let section = self.settings.tab;
        let usage = &self.state["usage"];
        let summary = match section {
            Section::Model => "密钥仅存本机".to_owned(),
            Section::Desktop => "保存后应用到桌面".to_owned(),
            Section::Brain => {
                let count = usage["evolutions"].as_u64().unwrap_or(0);
                let reports = usage["reports"].as_u64().unwrap_or(0);
                if reports > 0 {
                    format!("自动进化已用 {count} 次　今日主动对话 {reports} 次")
                } else {
                    format!("自动进化已用 {count} 次")
                }
            }
            Section::About => return None,
        };
        let status = match self.settings.errors.get(&section) {
            Some(reason) => hint(p, reason.clone()).text_color(p.red),
            None => hint(p, summary),
        };
        let busy = self.settings.busy();
        let text = if self.settings.clearing.is_some() {
            "正在清除密钥…".into()
        } else if busy {
            "正在保存…".into()
        } else {
            format!("保存{}", section.name())
        };
        let save = primary(p, "settings.save-foot", text)
            .flex_row_reverse()
            .child(icon("check", 14., p.button_pair().1))
            .when(busy, |button| button.opacity(0.52))
            .when(!busy, |button| {
                button.on_click(cx.listener(|this, _, window, cx| this.submit_settings(window, cx)))
            });
        Some(
            row()
                .w_full()
                .flex_none()
                .justify_between()
                .gap(px(12.))
                .px(px(4.))
                .py(px(10.))
                .border_t_1()
                .border_color(p.soft_line())
                .bg(p.surface)
                .child(status.flex_1().min_w_0())
                .child(save),
        )
    }

    pub(super) fn render_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let active = self.settings.tab;
        let usage = &self.state["usage"];
        let tokens = usage["tokens"].as_u64().unwrap_or(0);
        let draws = usage["draws"].as_u64().unwrap_or(0);
        let heading = row()
            .w_full()
            .justify_between()
            .child(title("设置"))
            .child(hint(p, format!("今日 · {tokens} tokens　绘图 {draws} 次")).text_size(px(12.5)));
        let mut tabs = row()
            .flex_none()
            .gap(px(3.))
            .p(px(3.))
            .rounded(px(9.))
            .bg(p.paper.blend(p.chrome.opacity(0.42)));
        tabs = self.liquid_tabs(
            tabs,
            "settings",
            Section::ALL.iter().position(|v| *v == active).unwrap_or(0),
            cx,
        );
        for section in Section::ALL {
            let dirty = self.settings.dirty(section, &self.state);
            tabs = tabs.child(
                tab(
                    p,
                    format!("settings.tab.{}", section.key()),
                    section.name(),
                    active == section,
                )
                .relative()
                .font_weight(FontWeight::SEMIBOLD)
                .when(dirty, |button| {
                    button.aria_label(format!("{}，未保存", section.name())).child(
                        div()
                            .absolute()
                            .top(px(5.))
                            .right(px(4.))
                            .size(px(5.))
                            .rounded_full()
                            .bg(p.link),
                    )
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.settings.tab = section;
                    this.scroll_top(cx);
                    this.settings_startup();
                    cx.notify();
                })),
            );
        }
        col()
            .gap(px(12.))
            .child(heading)
            .child(row().child(tabs))
            .child(match active {
                Section::Model => self.settings_models(window, cx),
                Section::Desktop => self.settings_desktop(window, cx),
                Section::Brain => self.settings_privacy(window, cx),
                Section::About => self.settings_about(cx),
            })
    }
}

#[cfg(test)]
mod tests;
