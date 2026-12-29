use super::*;
use gpui::{FocusHandle, Keystroke, Stateful};
use gpui_component::FocusTrapElement;
use shell::ROUTES;
use std::rc::Rc;

type Content = Rc<dyn Fn(&mut House, &mut Window, &mut Context<House>) -> Div>;
type Accept = Box<dyn FnOnce(&mut House, &mut Window, &mut Context<House>)>;

struct ModalFocus {
    container: FocusHandle,
    first: FocusHandle,
    previous: Option<FocusHandle>,
    entering: bool,
}
impl ModalFocus {
    fn new(cx: &App) -> Self {
        Self {
            container: cx.focus_handle(),
            first: cx.focus_handle().tab_stop(true),
            previous: None,
            entering: true,
        }
    }
    fn mount(&mut self, w: &mut Window, cx: &mut App) {
        if self.entering {
            self.previous = w.focused(cx);
            self.entering = false;
            w.focus(&self.first, cx);
        }
    }
}
struct Sheet {
    focus: ModalFocus,
    name: String,
    content: Content,
    full: bool,
}
struct Question {
    message: String,
    accept: Accept,
    focus: ModalFocus,
}
struct Notice {
    text: String,
    error: bool,
}

#[derive(Default)]
pub(super) struct Overlays {
    sheet: Option<Sheet>,
    question: Option<Question>,
    notice: Option<Notice>,
    serial: u64,
    picking_page: bool,
    selected: usize,
    results: ScrollHandle,
    restore: Option<FocusHandle>,
}

impl Overlays {
    pub(super) fn active(&self) -> bool {
        self.sheet.is_some() || self.question.is_some()
    }
    pub(super) fn full(&self) -> bool {
        self.sheet.as_ref().is_some_and(|s| s.full)
    }
    pub(super) fn reset(&mut self) {
        self.sheet = None;
        self.question = None;
        self.picking_page = false;
        self.selected = 0;
        self.restore = None;
    }
}

const SEARCH: &str = "shell.jump";
fn matching(query: &str) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    ROUTES
        .iter()
        .enumerate()
        .filter_map(|(index, (id, _, name, aliases))| {
            format!("{id} {name} {aliases}").contains(&query).then_some(index)
        })
        .collect()
}

impl House {
    pub(super) fn toast(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.notice(text.into(), false, cx);
    }

    pub(super) fn notice(&mut self, text: String, error: bool, cx: &mut Context<Self>) {
        self.overlays.serial = self.overlays.serial.wrapping_add(1);
        let version = self.overlays.serial;
        self.overlays.notice = Some(Notice { text, error });
        let delay = cx
            .background_executor()
            .timer(Duration::from_millis(if error { 5800 } else { 3000 }));
        cx.spawn(async move |weak, cx| {
            delay.await;
            let _ = weak.update(cx, |this, cx| {
                if version == this.overlays.serial {
                    this.overlays.notice = None;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn modal(
        &mut self,
        name: impl Into<String>,
        cx: &mut Context<Self>,
        content: impl Fn(&mut House, &mut Window, &mut Context<House>) -> Div + 'static,
    ) {
        self.overlays.sheet = Some(Sheet {
            name: name.into(),
            full: false,
            content: Rc::new(content),
            focus: ModalFocus::new(cx),
        });
        self.overlays.picking_page = false;
        cx.notify();
    }

    pub(super) fn fullscreen(
        &mut self,
        name: impl Into<String>,
        cx: &mut Context<Self>,
        content: impl Fn(&mut House, &mut Window, &mut Context<House>) -> Div + 'static,
    ) {
        self.modal(name, cx, content);
        if let Some(sheet) = &mut self.overlays.sheet {
            sheet.full = true;
        }
    }

    pub(super) fn close_modal(&mut self, cx: &mut Context<Self>) {
        if let Some(sheet) = self.overlays.sheet.take() {
            self.overlays.restore = sheet.focus.previous;
        }
        self.overlays.picking_page = false;
        self.clear_fields("chat.paste");
        self.clear_fields("household.");
        self.clear_fields(SEARCH);
        cx.notify();
    }

    pub(super) fn confirm(
        &mut self,
        message: impl Into<String>,
        cx: &mut Context<Self>,
        accept: impl FnOnce(&mut House, &mut Window, &mut Context<House>) + 'static,
    ) {
        self.overlays.question = Some(Question {
            message: message.into(),
            accept: Box::new(accept),
            focus: ModalFocus::new(cx),
        });
        cx.notify();
    }

    pub(super) fn licenses(&mut self, message: String, cx: &mut Context<Self>) {
        let text = SharedString::from(message);
        self.modal("开源许可", cx, move |this, _, _| {
            let text = text.clone();
            col().gap_3().child(hint(this.theme, text).line_height(px(20.)))
        });
    }

    pub(super) fn find_page(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.overlays.active() {
            return;
        }
        self.clear_fields(SEARCH);
        self.modal("快速打开", cx, |this, w, cx| this.search_panel(w, cx));
        self.overlays.picking_page = true;
        self.overlays.selected = 0;
        self.overlays.results = ScrollHandle::new();
        cx.on_next_frame(w, |this, w, cx| this.focus_field(SEARCH, w, cx));
    }

    fn search_panel(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let list = matching(&self.value(SEARCH, cx));
        let selected = self.overlays.selected;
        let mut items = col()
            .id("jump-list")
            .max_h(px(286.))
            .overflow_y_scroll()
            .track_scroll(&self.overlays.results);
        if list.is_empty() {
            items = items.child(hint(p, "没有匹配的页面").p_3());
        }
        for (i, id) in list.into_iter().enumerate() {
            let (page, glyph, name, _) = ROUTES[id];
            let entry = row()
                .id(SharedString::from(format!("jump-{page}")))
                .aria_label(name)
                .h(px(34.))
                .flex_shrink_0()
                .px_2()
                .rounded_md()
                .cursor_pointer()
                .when(selected == i, |d| d.bg(p.selection))
                .hover(|s| s.bg(p.accent.opacity(0.17)))
                .child(icon(glyph, 15., p.ink))
                .child(label(name).flex_1())
                .when(page == self.page, |d| d.child(icon("check", 14., p.link)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.close_modal(cx);
                    this.go(page, cx);
                }));
            items = items.child(entry);
        }
        col()
            .gap_2()
            .child(self.field(SEARCH, "", "搜索页面或功能…", w, cx))
            .child(items)
    }

    pub(super) fn dispatch_overlay(&mut self, event: &str, payload: &Value, cx: &mut Context<Self>) {
        if !self.overlays.picking_page || payload != SEARCH {
            return;
        }
        match event {
            "input" => {
                self.overlays.selected = 0;
                self.overlays.results.scroll_to_item(0);
            }
            "submit" => {
                let matches = matching(&self.value(SEARCH, cx));
                if let Some(&item) = matches.get(self.overlays.selected) {
                    self.close_modal(cx);
                    self.go(ROUTES[item].0, cx);
                }
            }
            _ => {}
        }
    }

    pub(super) fn overlay_keys(&mut self, key: &Keystroke, _w: &mut Window, cx: &mut Context<Self>) -> bool {
        if key.key == "escape" && self.overlays.active() {
            if let Some(q) = self.overlays.question.take() {
                self.overlays.restore = q.focus.previous;
            } else {
                self.close_modal(cx);
            }
            cx.notify();
            return true;
        }
        if self.overlays.question.is_some() {
            return false;
        }
        if self.overlays.picking_page && matches!(key.key.as_str(), "up" | "down") {
            let n = matching(&self.value(SEARCH, cx)).len();
            if n > 0 {
                self.overlays.selected =
                    (self.overlays.selected + if key.key == "down" { 1 } else { n - 1 }) % n;
                self.overlays.results.scroll_to_item(self.overlays.selected);
                cx.notify();
            }
            return true;
        }
        false
    }

    fn sheet(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let s = self.overlays.sheet.as_mut()?;
        s.focus.mount(w, cx);
        let first = s.focus.first.clone();
        let focus = s.focus.container.clone();
        let p = self.theme;
        let full = s.full;
        let name = s.name.clone();
        let content = s.content.clone();
        let body = content(self, w, cx);
        let dismiss = icon_btn(p, "dismiss-sheet", "x")
            .aria_label("关闭")
            .track_focus(&first)
            .on_click(cx.listener(|this, _, _, cx| this.close_modal(cx)));
        if full {
            return Some(
                div()
                    .absolute()
                    .inset_0()
                    .occlude()
                    .bg(p.bg)
                    .overflow_hidden()
                    .child(body)
                    .child(
                        div()
                            .absolute()
                            .top(px(14.))
                            .right(px(14.))
                            .rounded_md()
                            .shadow_sm()
                            .bg(p.surface)
                            .child(dismiss),
                    ),
            );
        }
        let width = if self.overlays.picking_page { 490. } else { 660. };
        let height = (f32::from(w.viewport_size().height) - 142.).max(230.);
        let pane = card(p)
            .w(px(width))
            .bg(p.surface)
            .shadow_lg()
            .gap_3()
            .child(row().w_full().justify_between().child(title(name)).child(dismiss))
            .child(
                col()
                    .id("dialog-content")
                    .max_h(px(height))
                    .overflow_y_scroll()
                    .child(body.flex_shrink_0()),
            );
        Some(
            shade()
                .child(
                    div()
                        .id("outside-dialog")
                        .absolute()
                        .inset_0()
                        .on_click(cx.listener(|this, _, _, cx| this.close_modal(cx))),
                )
                .child(pane.occlude().focus_trap("sheet-trap", &focus)),
        )
    }

    fn question(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let q = self.overlays.question.as_mut()?;
        q.focus.mount(w, cx);
        let trap = q.focus.container.clone();
        let text = q.message.clone();
        let p = self.theme;
        let cancel = btn(p, "question-cancel", "取消")
            .track_focus(&q.focus.first)
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some(q) = this.overlays.question.take() {
                    this.overlays.restore = q.focus.previous;
                }
                cx.notify();
            }));
        let accept = primary(p, "question-accept", "确认").on_click(cx.listener(|this, _, w, cx| {
            if let Some(q) = this.overlays.question.take() {
                this.overlays.restore = q.focus.previous;
                (q.accept)(this, w, cx);
            }
            cx.notify();
        }));
        Some(
            shade().child(
                card(p)
                    .bg(p.surface)
                    .shadow_lg()
                    .w(px(414.))
                    .p(px(20.))
                    .gap(px(20.))
                    .child(label(text).text_size(px(14.)).line_height(px(23.)))
                    .child(row().w_full().justify_end().child(cancel).child(accept))
                    .focus_trap("confirm-trap", &trap),
            ),
        )
    }

    pub(super) fn add_overlays(
        &mut self,
        mut root: Stateful<Div>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if let Some(previous) = self.overlays.restore.take() {
            w.focus(&previous, cx);
        }
        if let Some(sheet) = self.sheet(w, cx) {
            root = root.child(sheet);
        }
        if let Some(question) = self.question(w, cx) {
            root = root.child(question);
        }
        if self.picking {
            root = root.child(shade().child(label("读取文件…").text_color(rgb(0xffffff))));
        }
        if let Some(n) = &self.overlays.notice {
            let p = self.theme;
            let tone = if n.error { p.red } else { p.positive };
            root = root.child(
                row()
                    .absolute()
                    .bottom(px(20.))
                    .left_0()
                    .right_0()
                    .justify_center()
                    .child(
                        row()
                            .id("notice")
                            .p_3()
                            .rounded_lg()
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.line)
                            .max_w(px(540.))
                            .occlude()
                            .shadow_md()
                            .child(icon(if n.error { "x" } else { "check" }, 16., tone))
                            .child(label(n.text.clone()))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.overlays.notice = None;
                                cx.notify();
                            })),
                    ),
            );
        }
        root
    }
}

fn shade() -> Div {
    div()
        .absolute()
        .inset_0()
        .occlude()
        .bg(rgba(0x11132764))
        .flex()
        .items_center()
        .justify_center()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn page_search_includes_aliases_and_filters_unrelated_terms() {
        for (term, target) in [
            ("图标", "wallpaper"),
            ("OpenAI", "settings"),
            ("衣柜", "evolution"),
            ("Petdex", "gallery"),
        ] {
            assert_eq!(ROUTES[matching(term)[0]].0, target);
        }
        assert!(matching("zzz123").is_empty());
    }
}
