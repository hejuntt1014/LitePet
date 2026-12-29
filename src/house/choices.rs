//! Controlled GPUI controls. Keep focus, open menus and thumb captures across snapshots.
use super::*;
use gpui::Subscription;
use gpui_component::{
    IndexPath, Sizable,
    searchable_list::{SearchableListItem, SearchableVec},
    select::{Select, SelectEvent, SelectState},
    slider::{Slider, SliderEvent, SliderState},
    tooltip::Tooltip,
};
use std::{collections::HashMap, rc::Rc, time::Instant};

type Change<T> = Rc<dyn Fn(&mut House, T, &mut Window, &mut Context<House>)>;
type Options = SearchableVec<OptionRow>;

#[derive(Default)]
pub(super) struct Choices {
    selects: HashMap<String, Picker>,
    sliders: HashMap<String, Scale>,
}

#[derive(Clone)]
struct OptionRow {
    key: String,
    text: SharedString,
}

impl SearchableListItem for OptionRow {
    type Value = String;

    fn title(&self) -> SharedString {
        self.text.clone()
    }

    fn value(&self) -> &String {
        &self.key
    }

    fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        self.text.to_lowercase().contains(&query) || self.key.to_lowercase().contains(&query)
    }

    fn render(&self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = self.text.clone();
        div()
            .id(SharedString::from(&self.key))
            .flex_1()
            .min_w_0()
            .truncate()
            .child(text.clone())
            .tooltip(move |window, cx| Tooltip::new(text.clone()).max_w(px(420.)).build(window, cx))
    }
}

struct Picker {
    state: Entity<SelectState<Options>>,
    _subscription: Subscription,
    items: Vec<(String, String)>,
    change: Change<String>,
}

// A rejected change can leave the page value unchanged even though GPUI has
// committed a different row. Compare the committed key, never the search cursor.
fn selection_mismatch(items: &[(String, String)], current: &str, selected: Option<&str>) -> bool {
    match selected {
        Some(key) => key != current,
        None => items.iter().any(|(key, _)| key == current),
    }
}

fn options(items: &[(String, String)]) -> Options {
    items
        .iter()
        .map(|(key, text)| OptionRow {
            key: key.clone(),
            text: SharedString::from(text),
        })
        .collect::<Vec<_>>()
        .into()
}

fn menu_width(items: &[(String, String)]) -> f32 {
    let width = items
        .iter()
        .map(|(_, text)| {
            text.chars()
                .map(|ch| if ch.is_ascii() { 7.5 } else { 14. })
                .sum::<f32>()
        })
        .fold(0.0, f32::max);
    (width + 52.).clamp(148., 490.)
}

struct Scale {
    state: Entity<SliderState>,
    _subscription: Subscription,
    limits: (f32, f32, f32),
    source: f32,
    change: Change<f32>,
    drag: Drag,
}

struct Drag {
    active: bool,
    last: f32,
    reported: Option<Instant>,
}

impl Drag {
    fn new(initial: f32) -> Self {
        Self {
            active: false,
            last: initial,
            reported: None,
        }
    }

    // GPUI paints each movement. Limit costly page updates to one per frame,
    // and always commit the last value on release (including keyboard steps).
    fn report(&mut self, value: f32, release: bool, now: Instant) -> bool {
        self.active = !release;
        if release {
            self.reported = None;
        }
        if !value.is_finite()
            || value == self.last
            || self
                .reported
                .is_some_and(|time| now.duration_since(time) < Duration::from_millis(16))
        {
            return false;
        }
        self.last = value;
        self.reported = self.active.then_some(now);
        true
    }
}

impl House {
    pub(super) fn select(
        &mut self,
        id: &str,
        current: &str,
        choices: Vec<(String, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
        on_change: impl Fn(&mut House, String, &mut Window, &mut Context<House>) + 'static,
    ) -> AnyElement {
        let change: Change<String> = Rc::new(on_change);
        let width = menu_width(&choices);
        let searchable = choices.len() >= 8 || width >= 400.;
        let map = &mut self.choices.selects;
        // A select's search input is configured when its entity is created.
        if let Some(old) = map.get(id)
            && old.items != choices
            && (old.items.len() >= 8 || menu_width(&old.items) >= 400.) != searchable
        {
            map.remove(id);
        }
        let slot = map.entry(id.to_owned()).or_insert_with(|| {
            let index = choices
                .iter()
                .position(|(value, _)| value == current)
                .map(IndexPath::new);
            let state =
                cx.new(|cx| SelectState::new(options(&choices), index, window, cx).searchable(searchable));
            let key = id.to_owned();
            let subscription = cx.subscribe_in(
                &state,
                window,
                move |this, source, event: &SelectEvent<Options>, window, cx| {
                    let SelectEvent::Confirm(Some(value)) = event else {
                        return;
                    };
                    let Some(slot) = this.choices.selects.get(&key) else {
                        return;
                    };
                    if slot.state.entity_id() != source.entity_id()
                        || source.read(cx).selected_value() != Some(value)
                    {
                        return;
                    }
                    let callback = slot.change.clone();
                    callback(this, value.clone(), window, cx);
                    cx.notify();
                },
            );
            Picker {
                state,
                _subscription: subscription,
                items: choices.clone(),
                change: change.clone(),
            }
        });
        // The callback can capture a different pet or record on every render.
        slot.change = change;
        let replaced = slot.items != choices;
        let selected = slot.state.read(cx).selected_value().map(String::as_str);
        if replaced || selection_mismatch(&choices, current, selected) {
            slot.items = choices;
            slot.state.update(cx, |state, cx| {
                if replaced {
                    state.set_items(options(&slot.items), window, cx);
                }
                state.set_selected_value(&current.to_owned(), window, cx);
            });
        }
        let viewport = window.viewport_size();
        let empty = slot.items.is_empty();
        // Select renders the menu as a deferred popup. Its bounds are relative
        // to the window, even when the trigger belongs to a scrolling card.
        Select::new(&slot.state)
            .id(SharedString::from(id))
            .small()
            .placeholder(if empty { "暂无选项" } else { "请选择" })
            .search_placeholder("搜索选项")
            .disabled(empty)
            .menu_width(px(width).min(viewport.width - px(32.)))
            .menu_max_h(px(300.).min(viewport.height * 0.5))
            .w_full()
            .min_w_0()
            .rounded(px(6.))
            .h(px(34.))
            .px(px(9.))
            .py(px(7.))
            .text_size(px(12.5))
            .text_color(self.theme.ink)
            .border_color(self.theme.soft_line())
            .bg(self.theme.field)
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn slider(
        &mut self,
        id: &str,
        current: f32,
        min: f32,
        max: f32,
        step: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
        on_change: impl Fn(&mut House, f32, &mut Window, &mut Context<House>) + 'static,
    ) -> AnyElement {
        let disabled = !min.is_finite() || !max.is_finite() || min >= max;
        let (min, max) = if disabled { (0., 1.) } else { (min, max) };
        let step = if step.is_finite() && step > 0. { step } else { 1. };
        let current = if disabled || !current.is_finite() {
            min
        } else {
            current.clamp(min, max)
        };
        let limits = (min, max, step);
        let change: Change<f32> = Rc::new(on_change);
        let map = &mut self.choices.sliders;
        if map.get(id).is_some_and(|old| old.limits != limits) {
            map.remove(id);
        }
        let slot = map.entry(id.to_owned()).or_insert_with(|| {
            let state = cx.new(|_| {
                SliderState::new()
                    .min(min)
                    .max(max)
                    .step(step)
                    .default_value(current)
            });
            let key = id.to_owned();
            let subscription = cx.subscribe_in(
                &state,
                window,
                move |this, source, event: &SliderEvent, window, cx| {
                    let Some(slot) = this.choices.sliders.get_mut(&key) else {
                        return;
                    };
                    if slot.state.entity_id() != source.entity_id() {
                        return;
                    }
                    let (v, release) = match event {
                        SliderEvent::Change(v) => (v.start(), false),
                        SliderEvent::Release(v) => (v.start(), true),
                    };
                    if slot.drag.report(v, release, Instant::now()) {
                        let callback = slot.change.clone();
                        callback(this, v, window, cx);
                    }
                },
            );
            Scale {
                state,
                _subscription: subscription,
                limits,
                source: current,
                change: change.clone(),
                drag: Drag::new(current),
            }
        });
        slot.change = change;
        if current != slot.source {
            slot.source = current;
            if !slot.drag.active && slot.state.read(cx).value().start() != current {
                slot.drag = Drag::new(current);
                slot.state
                    .update(cx, |state, cx| state.set_value(current, window, cx));
            }
        }
        Slider::new(&slot.state)
            .horizontal()
            .disabled(disabled)
            .tab_stop(!disabled)
            .w_full()
            .min_w_0()
            .bg(self.theme.primary)
            .text_color(self.theme.primary)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejected_selection_returns_to_the_same_page_value() {
        let options = vec![("1".into(), "草稿一".into()), ("2".into(), "草稿二".into())];
        assert!(!selection_mismatch(&options, "1", Some("1")));
        // The backend refused 2, so the page still renders 1.
        assert!(selection_mismatch(&options, "1", Some("2")));
        assert!(!selection_mismatch(&options, "1", Some("1")));
        // When 2 was accepted there is no reason to reset the menu or search.
        assert!(!selection_mismatch(&options, "2", Some("2")));
    }

    #[test]
    fn an_unavailable_selection_is_cleared_only_once() {
        let options = vec![("0".into(), "我的草稿".into())];
        assert!(selection_mismatch(&options, "removed", Some("0")));
        assert!(!selection_mismatch(&options, "removed", None));
        assert!(selection_mismatch(&options, "0", None));
        assert!(!selection_mismatch(&[], "", None));
    }

    #[test]
    fn typing_matches_both_title_and_value() {
        let option = OptionRow {
            key: "OpenAI".to_owned(),
            text: "自定义服务".into(),
        };
        assert!(option.matches("服务"));
        assert!(option.matches(" openai "));
        assert!(!option.matches("其他"));
    }

    #[test]
    fn a_fast_drag_reports_the_final_step_exactly_once() {
        let t = Instant::now();
        let mut drag = Drag::new(0.);
        assert!(drag.report(1., false, t));
        assert!(!drag.report(2., false, t + Duration::from_millis(2)));
        assert!(drag.report(2., true, t + Duration::from_millis(3)));
        assert!(!drag.active);
        assert!(drag.report(3., false, t + Duration::from_millis(4)));
        assert!(!drag.report(3., true, t + Duration::from_millis(5)));
        assert!(!drag.active);
    }
}
