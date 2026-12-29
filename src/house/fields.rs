//! Persistent native editors. Rendering a snapshot must never replace an
//! in-progress composition, reset the selection or clear undo history.
use super::*;
use gpui::{EventEmitter, Focusable, Subscription};
use gpui_component::input::{Input, InputContentType, InputEvent, InputState, Textarea, TextareaState};
use gpui_component::{Sizable, Size};
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Fields {
    editors: HashMap<String, Field>,
}

struct Field {
    control: Control,
    placeholder: String,
    _events: Subscription,
}

enum Control {
    Line {
        state: Entity<InputState>,
        secret: bool,
    },
    Area {
        state: Entity<TextareaState>,
        rows: usize,
    },
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Line,
    Secret,
    Area(usize),
}

impl Kind {
    fn action(self, key: &str, event: &InputEvent) -> Option<&'static str> {
        match event {
            InputEvent::Change => Some("input"),
            // gpui-base emits PressEnter for a newline too. Enter normally
            // submits a line; text areas use Ctrl+Enter, except chat.
            InputEvent::PressEnter { secondary, shift }
                if !shift
                    && (*secondary || key == super::chat::QUESTION || !matches!(self, Self::Area(_))) =>
            {
                Some("submit")
            }
            _ => None,
        }
    }
}

fn watch<T: EventEmitter<InputEvent> + 'static>(
    editor: &Entity<T>,
    key: &str,
    kind: Kind,
    window: &mut Window,
    cx: &mut Context<House>,
) -> Subscription {
    let key = key.to_owned();
    cx.subscribe_in(editor, window, move |this, _, event: &InputEvent, window, cx| {
        if matches!(event, InputEvent::Focus | InputEvent::Blur) {
            cx.notify();
        } else if let Some(action) = kind.action(&key, event) {
            // Values (especially secrets) stay in their originating input.
            this.dispatch(action, &json!(key), window, cx);
            cx.notify();
        }
    })
}

impl Field {
    fn new(
        key: &str,
        initial: &str,
        placeholder: &str,
        kind: Kind,
        window: &mut Window,
        cx: &mut Context<House>,
    ) -> Self {
        let placeholder = placeholder.to_owned();
        let (control, events) = match kind {
            Kind::Area(rows) => {
                let state = cx.new(|cx| {
                    TextareaState::new(window, cx)
                        .rows(rows)
                        .submit_on_enter(key == super::chat::QUESTION)
                        .placeholder(placeholder.clone())
                        .default_value(initial.to_owned())
                });
                let events = watch(&state, key, kind, window, cx);
                (Control::Area { state, rows }, events)
            }
            Kind::Line | Kind::Secret => {
                let secret = kind == Kind::Secret;
                let state = cx.new(|cx| {
                    InputState::new(window, cx)
                        .masked(secret)
                        .placeholder(placeholder.clone())
                        .default_value(initial.to_owned())
                });
                let events = watch(&state, key, kind, window, cx);
                (Control::Line { state, secret }, events)
            }
        };
        Self {
            control,
            placeholder,
            _events: events,
        }
    }

    fn compatible(&self, kind: Kind) -> bool {
        matches!(
            (&self.control, kind),
            (Control::Area { .. }, Kind::Area(_))
                | (Control::Line { secret: true, .. }, Kind::Secret)
                | (Control::Line { secret: false, .. }, Kind::Line)
        )
    }

    fn update(&mut self, placeholder: &str, kind: Kind, window: &mut Window, cx: &mut Context<House>) {
        if self.placeholder != placeholder {
            self.placeholder = placeholder.to_owned();
            match &self.control {
                Control::Line { state, .. } => state.update(cx, |s, cx| {
                    s.set_placeholder(self.placeholder.clone(), window, cx)
                }),
                Control::Area { state, .. } => state.update(cx, |s, cx| {
                    s.set_placeholder(self.placeholder.clone(), window, cx)
                }),
            }
        }
        if let (Control::Area { state, rows }, Kind::Area(next)) = (&mut self.control, kind)
            && *rows != next
        {
            state.update(cx, |s, cx| s.set_rows(next, cx));
            *rows = next;
        }
    }

    fn focused(&self, window: &Window, cx: &App) -> bool {
        match &self.control {
            Control::Line { state, .. } => state.focus_handle(cx).is_focused(window),
            Control::Area { state, .. } => state.focus_handle(cx).is_focused(window),
        }
    }

    fn element(&self, p: Palette, key: &str, window: &Window, cx: &App) -> AnyElement {
        let border = if self.focused(window, cx) {
            p.accent
        } else {
            p.soft_line()
        };
        let label = if self.placeholder.is_empty() {
            "输入内容"
        } else {
            &self.placeholder
        }
        .to_owned();
        match &self.control {
            Control::Line { state, secret } => Input::new(state)
                .accessibility_id(key.to_owned())
                .aria_label(label)
                .when(*secret, |input| input.content_type(InputContentType::Password))
                .appearance(false)
                .bordered(false)
                .focus_bordered(false)
                .w_full()
                .min_w_0()
                .min_h(px(34.))
                .max_h(px(34.))
                .px(px(9.))
                .when(
                    matches!(key, "settings.model.chat.model" | "settings.model.image.model"),
                    |input| input.pr(px(32.)).font_family("Consolas"),
                )
                .when(
                    key.starts_with("settings.model.") && (key.ends_with(".base") || *secret),
                    |input| input.font_family("Consolas"),
                )
                .py(px(7.))
                .border_1()
                .border_color(border)
                .bg(p.field)
                .text_color(p.ink)
                .text_size(px(12.5))
                .line_height(px(18.))
                .rounded(px(6.))
                .into_any_element(),
            Control::Area { state, rows } => {
                let composer = key == super::chat::QUESTION;
                let studio = key == "studio.prompt";
                // GPUI positions the caret using internal insets. Account for
                // those *inside* the requested padding rather than adding it twice.
                let (size, pad_x, pad_y, height) = if composer {
                    (Size::XSmall, 5., 5., 53.)
                } else if studio {
                    (Size::Small, 13., 13., 134.)
                } else {
                    (Size::Small, 9., 7., (*rows as f32 * 18.125 + 16.).max(74.))
                };
                Textarea::new(state)
                    .accessibility_id(key.to_owned())
                    .aria_label(label)
                    .appearance(false)
                    .bordered(false)
                    .with_size(size)
                    .w_full()
                    .min_w_0()
                    .h(px(height))
                    .px(px(pad_x) - size.input_px())
                    .py(px(pad_y) - size.input_py())
                    .text_color(p.ink)
                    .text_size(px(12.5))
                    .line_height(px(if studio { 21.25 } else { 18.125 }))
                    .when(!composer, |area| {
                        area.bg(if studio { p.bg } else { p.field })
                            .border_1()
                            .border_color(border)
                            .rounded(px(if studio { 13. } else { 6. }))
                    })
                    .into_any_element()
            }
        }
    }
}

impl House {
    fn text_editor(
        &mut self,
        key: &str,
        initial: &str,
        placeholder: &str,
        kind: Kind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let fields = &mut self.fields.editors;
        // A key changing between password and ordinary input must never
        // carry its old value across the boundary.
        if fields.get(key).is_none_or(|field| !field.compatible(kind)) {
            fields.insert(
                key.to_owned(),
                Field::new(key, initial, placeholder, kind, window, cx),
            );
        }
        let field = fields.get_mut(key).expect("registered input");
        field.update(placeholder, kind, window, cx);
        field.element(self.theme, key, window, cx)
    }

    pub(super) fn field(
        &mut self,
        key: &str,
        initial: &str,
        placeholder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.text_editor(key, initial, placeholder, Kind::Line, window, cx)
    }

    pub(super) fn secret(
        &mut self,
        key: &str,
        initial: &str,
        placeholder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.text_editor(key, initial, placeholder, Kind::Secret, window, cx)
    }

    pub(super) fn area(
        &mut self,
        key: &str,
        initial: &str,
        placeholder: &str,
        rows: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.text_editor(key, initial, placeholder, Kind::Area(rows.max(1)), window, cx)
    }

    pub(super) fn value(&self, key: &str, cx: &App) -> String {
        match self.fields.editors.get(key).map(|field| &field.control) {
            Some(Control::Line { state, .. }) => state.read(cx).text().to_string(),
            Some(Control::Area { state, .. }) => state.read(cx).text().to_string(),
            None => String::new(),
        }
    }

    pub(super) fn has_field(&self, key: &str) -> bool {
        self.fields.editors.contains_key(key)
    }

    pub(super) fn set_value(
        &mut self,
        key: &str,
        value: impl Into<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(field) = self.fields.editors.get(key) else {
            return;
        };
        let value = value.into();
        match &field.control {
            Control::Line { state, .. } => state.update(cx, |s, cx| {
                if s.text() != value.as_str() {
                    s.set_value(value, window, cx);
                }
            }),
            Control::Area { state, .. } => state.update(cx, |s, cx| {
                if s.text() != value.as_str() {
                    s.set_value(value, window, cx);
                }
            }),
        }
    }

    pub(super) fn focus_field(&self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = self.fields.editors.get(key) else {
            return;
        };
        match &field.control {
            Control::Line { state, .. } => state.update(cx, |s, cx| s.focus(window, cx)),
            Control::Area { state, .. } => state.update(cx, |s, cx| s.focus(window, cx)),
        }
    }

    pub(super) fn clear_fields(&mut self, prefix: &str) {
        self.fields.editors.retain(|key, _| !key.starts_with(prefix));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_submit_intents_leave_the_editor() {
        let enter = InputEvent::PressEnter {
            secondary: false,
            shift: false,
        };
        let newline = InputEvent::PressEnter {
            secondary: false,
            shift: true,
        };
        let submit = InputEvent::PressEnter {
            secondary: true,
            shift: false,
        };
        assert_eq!(Kind::Line.action("chat.memory", &enter), Some("submit"));
        assert_eq!(Kind::Area(2).action("chat.question", &enter), Some("submit"));
        assert_eq!(Kind::Area(2).action("chat.question", &newline), None);
        assert_eq!(Kind::Area(4).action("studio.idea", &enter), None);
        assert_eq!(Kind::Area(4).action("studio.idea", &submit), Some("submit"));
        assert_eq!(
            Kind::Secret.action("settings.model.secret", &InputEvent::Change),
            Some("input")
        );
    }
}
