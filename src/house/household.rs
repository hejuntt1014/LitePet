//! The companion roster, wishes and family activities in the native house.
use super::*;

mod activities;
mod editor;
mod illustration;
mod view;

use editor::{Edit, Form};
use view::{Member, Request, View, duration};

#[derive(Default)]
pub(super) struct State {
    data: Option<Arc<View>>,
    adding: bool,
    form: Option<Form>,
}

#[derive(Clone, Copy)]
enum Tone {
    Plain,
    Primary,
    Quiet,
    Disabled,
}

fn heading(text: impl Into<SharedString>) -> Div {
    label(text)
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(13.5))
        .line_height(px(19.6))
}

fn control(
    p: Palette,
    verb: &'static str,
    text: impl Into<String>,
    tone: Tone,
    cx: &mut Context<House>,
) -> AnyElement {
    let id = format!("household.{verb}");
    let text = text.into();
    let b = match tone {
        Tone::Plain => btn(p, id, text),
        Tone::Primary => primary(p, id, text),
        Tone::Quiet => quiet(p, id, text),
        Tone::Disabled => return btn(p, id, text).tab_stop(false).opacity(0.45).into_any_element(),
    };
    b.max_w(px(248.))
        .truncate()
        .on_click(cx.listener(move |this, _, window, cx| this.hh_action(verb, window, cx)))
        .into_any_element()
}

fn note(p: Palette, text: impl Into<SharedString>) -> Div {
    hint(p, text)
        .text_size(px(12.))
        .whitespace_normal()
        .line_height(px(19.8))
}

impl House {
    pub(super) fn receive_household(
        &mut self,
        event: &str,
        payload: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.page != "household" {
            return;
        }
        match event {
            "enter" | "leave" | "closing" => {
                self.household = State::default();
                self.clear_fields("household.");
            }
            "state" => {
                let Some(data) = View::parse(&self.state) else {
                    self.household.data = None;
                    return;
                };
                if self.household.adding && !data.can_add() {
                    self.household.adding = false;
                }
                self.household.data = Some(Arc::new(data));
            }
            "submit"
                if payload
                    .as_str()
                    .is_some_and(|key| key.starts_with("household.") && self.has_field(key)) =>
            {
                self.hh_submit(window, cx);
            }
            _ => {}
        }
    }

    fn hh_action(&mut self, verb: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.household.data.clone() else {
            return;
        };
        match verb {
            "config" | "settings" => self.go("settings", cx),
            "reveal" => self.send("show", json!({"show":true})),
            "new" | "back" => self.household.adding = verb == "new" && page.can_add(),
            "rename" => self.hh_open(Edit::Rename, cx),
            "design" => self.hh_open(Edit::Design, cx),
            "teach" => self.hh_open(Edit::Teach, cx),
            "submit" => self.hh_submit(window, cx),
            "close" => self.hh_close(cx),
            "all" | "only" | "none" => {
                let id = page.current(false).map(|m| &m.id);
                let members = page
                    .household
                    .members
                    .iter()
                    .filter(|m| m.living && (verb == "all" || (verb == "only" && Some(&m.id) == id)))
                    .map(|m| &m.id)
                    .collect::<Vec<_>>();
                self.hh_request("show", json!({"members":members}), cx);
            }
            _ => self.hh_request(verb, json!({}), cx),
        }
        cx.notify();
    }

    fn hh_request(&mut self, verb: &str, fields: Value, cx: &mut Context<Self>) {
        let Some(page) = &self.household.data else { return };
        let request = Request::new(page, self.household.adding, verb, fields);
        if let Some(message) = request.confirmation.clone() {
            self.confirm(message, cx, move |this, _, cx| this.hh_send(&request, cx));
        } else {
            self.hh_send(&request, cx);
        }
    }

    fn hh_send(&mut self, request: &Request, cx: &mut Context<Self>) {
        if self.page != "household" {
            return;
        }
        if !self
            .household
            .data
            .as_ref()
            .is_some_and(|page| request.current(page, self.household.adding))
        {
            self.toast("小伙伴的状态已变化，请重新选择", cx);
            return;
        }
        self.send(&request.action, request.fields.clone());
        match request.action.as_str() {
            "house.design" | "house.ask" | "house.local" | "house.select" => self.household.adding = false,
            _ => {}
        }
        if matches!(
            request.action.as_str(),
            "house.rename" | "house.design" | "house.teach"
        ) {
            self.hh_close(cx);
        }
        cx.notify();
    }

    pub(super) fn render_household(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let Some(page) = self.household.data.clone() else {
            return col().child(heading("小伙伴").text_size(px(14.)));
        };
        let adding = self.household.adding;
        let h = &page.household;
        let selected = page.current(adding);
        let mut header = row().w_full().justify_between().child(
            title(format!("{}的小伙伴", page.name))
                .text_size(px(14.))
                .line_height(px(20.3))
                .flex_1()
                .min_w_0()
                .truncate(),
        );
        if adding {
            header = header.child(control(p, "back", "返回名单", Tone::Quiet, cx));
        } else if h.considering {
            header = header.child(hint(p, "正在考虑再养一只…"));
        } else if page.can_add() {
            header = header.child(control(p, "new", "＋ 再养一只", Tone::Plain, cx));
        }
        let mut body = col().gap_3().child(header);
        if h.members.len() > 1 || adding {
            body = body.child(self.hh_roster(&page, selected, cx));
        }
        if !page.prefs.show {
            body = body.child(
                card(p).child(
                    row()
                        .w_full()
                        .justify_between()
                        .child(label("主宠已隐藏，陪伴计时和小伙伴绘图暂停。").flex_1())
                        .child(control(p, "reveal", "显示主宠", Tone::Plain, cx)),
                ),
            );
        }
        let scene = self.hh_scene(&page, selected, window, cx);
        body = body.child(self.hh_intro(&page, selected, scene, window, cx));
        if let Some(m) = selected {
            if m.stage == "choosing" {
                body = body.child(self.hh_choices(&page, m, cx));
            } else if m.wish.is_some() && m.stage != "deferred" && m.batch.total > 0 {
                body = body.child(self.hh_batch(&page, m, window, cx));
            }
            if m.living {
                body = body
                    .child(self.hh_care(&page, m, cx))
                    .child(self.hh_tricks(&page, m, cx));
            }
        }
        body.child(self.hh_permissions(&page, cx))
    }

    fn hh_thumbnail(&self, url: Option<&str>, width: f32, height: f32) -> AnyElement {
        if let Some(src) = url.filter(|s| !s.is_empty()) {
            self.picture(src, width, height)
        } else {
            div()
                .w(px(width))
                .h(px(height))
                .flex()
                .items_center()
                .justify_center()
                .child(icon("paw", (width * 0.65).min(43.), self.theme.muted))
                .into_any_element()
        }
    }

    fn hh_roster(&mut self, page: &View, selected: Option<&Member>, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let mut roster = row().w_full().flex_wrap().gap(px(9.)).mt(px(4.));
        for m in &page.household.members {
            let ticket = m.id.clone();
            let active = selected.is_some_and(|s| s.id == ticket);
            let image = self.hh_thumbnail(m.portrait.as_deref(), 40., 43.);
            roster =
                roster.child(
                    row()
                        .id(SharedString::from(format!("household.member.{ticket}")))
                        .role(gpui::Role::Button)
                        .aria_selected(active)
                        .aria_label(SharedString::from(format!("{} · {}", m.name(), m.status())))
                        .focusable()
                        .tab_stop(true)
                        .focus_visible(move |s| s.border_color(p.link))
                        .w(px(156.))
                        .py(px(6.))
                        .pl(px(7.))
                        .pr(px(13.))
                        .border_1()
                        .rounded(px(14.))
                        .cursor_pointer()
                        .border_color(if active { p.accent } else { p.line })
                        .bg(if active { p.selection } else { p.surface })
                        .hover(move |style| style.bg(p.selection))
                        .child(image)
                        .child(
                            col()
                                .min_w_0()
                                .flex_1()
                                .child(
                                    label(m.name().to_owned())
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .truncate(),
                                )
                                .child(hint(p, m.status().to_owned()).text_size(px(11.))),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.hh_request("select", json!({"id":ticket}), cx)
                        })),
                );
        }
        roster
    }

    fn hh_intro(
        &mut self,
        page: &View,
        m: Option<&Member>,
        scene: Div,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.theme;
        let mut info = col().flex_1().min_w_0().gap(px(12.));
        if let Some(f) = m
            && f.stage == "deferred"
        {
            info = info.child(heading("心愿已暂缓"));
            if let Some(w) = &f.wish {
                info = info.child(note(p, w.reason.clone()));
            }
            info = info.child(row().child(control(p, "revisit", "再聊聊", Tone::Primary, cx)));
        } else if let Some(f) = m
            && let Some(w) = &f.wish
        {
            let name = row()
                .w_full()
                .child(heading(w.name.clone()).flex_1().min_w_0().truncate())
                .child(hint(p, f.label.clone()).text_color(p.link))
                .child(control(p, "rename", "改名", Tone::Quiet, cx));
            let traits = f.stats.temperament.as_deref().unwrap_or_default();
            let description = if f.living {
                let main = if f.stats.owner >= f.stats.warm {
                    "会主动找"
                } else {
                    "正在熟悉"
                };
                let human = if f.stats.human >= f.stats.warm {
                    "喜欢你摸它"
                } else {
                    "对你还有些好奇"
                };
                format!("{main}{} · {human}", page.name)
            } else {
                w.reason.clone()
            };
            info = info
                .child(name)
                .child(hint(p, format!("{} · {traits}", w.species)))
                .child(label(description).whitespace_normal().line_height(px(20.)));
            if f.outside {
                info = info.child(
                    row()
                        .flex_wrap()
                        .child(control(p, "shelter", "回窝休息", Tone::Plain, cx))
                        .child(control(p, "call", "叫到身边", Tone::Plain, cx))
                        .child(control(p, "welcome", "重温初见", Tone::Quiet, cx)),
                );
            } else if f.living {
                info = info.child(row().child(control(p, "recall", "叫出来", Tone::Primary, cx)));
            }
        } else {
            let waiting = m.is_none_or(|f| f.stage == "waiting");
            let intro = if self.household.adding {
                "再养一只小伙伴"
            } else if waiting {
                "想和谁一起生活？"
            } else {
                "想养一只什么样的小动物？"
            };
            let line = if waiting && page.auto() && !self.household.adding {
                let remains = page.household.first.saturating_sub(m.map_or(0, |f| f.elapsed));
                format!(
                    "再陪伴 {}，{}就可以许下第一个心愿。",
                    duration(remains),
                    page.name
                )
            } else {
                format!("让{}自己取名字、挑选性格和模样，也可以一起商量。", page.name)
            };
            info = info.child(
                col()
                    .gap(px(5.))
                    .child(heading(intro))
                    .child(note(p, line).text_size(px(13.)).line_height(px(22.1))),
            );
            let b = m.map(|f| &f.batch);
            if b.is_some_and(|b| b.interrupted) {
                info = info.child(row().child(control(p, "recover", "检查上一次请求", Tone::Primary, cx)));
            } else if b.is_some_and(|b| b.busy || b.manual) {
                let dots = "·".repeat(self.frame(380, 3, window) + 1);
                info = info.child(label(format!("正在想心愿 {dots}")).text_color(p.link));
            } else {
                let mut actions = row().flex_wrap();
                if page.chat_ready {
                    actions = actions.child(control(
                        p,
                        "ask",
                        if waiting { "让它许愿" } else { "再问一次" },
                        Tone::Primary,
                        cx,
                    ));
                } else {
                    actions = actions.child(control(p, "config", "配置对话模型", Tone::Plain, cx));
                }
                actions = actions
                    .child(control(
                        p,
                        "local",
                        "按性格挑选",
                        if page.chat_ready {
                            Tone::Plain
                        } else {
                            Tone::Primary
                        },
                        cx,
                    ))
                    .child(control(p, "design", "一起设计", Tone::Plain, cx));
                if m.is_some() {
                    actions = actions.child(control(p, "defer", "先不养", Tone::Quiet, cx));
                }
                info = info.child(actions);
            }
            if let Some(error) = b.and_then(|b| b.error.as_ref()) {
                info = info.child(note(p, error.clone()).text_color(p.warning));
            }
        }
        let gap = if f32::from(window.viewport_size().width) <= 795. {
            15.
        } else {
            24.
        };
        card(p).child(row().w_full().gap(px(gap)).child(scene).child(info))
    }

    fn hh_choices(&mut self, page: &View, m: &Member, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let mut cards = row().w_full().items_stretch().gap(px(15.));
        if let Some(w) = &m.wish {
            for (i, look) in w.looks.iter().enumerate() {
                let title = if w.preferred == i {
                    format!("{}偏爱的模样", page.name)
                } else {
                    "另一种模样".to_owned()
                };
                let url = m.looks.as_ref().and_then(|pictures| pictures[i].as_deref());
                cards = cards.child(
                    col()
                        .id(SharedString::from(format!("household.choice.{i}")))
                        .role(gpui::Role::Button)
                        .aria_label(SharedString::from(format!("{title} · {look}")))
                        .focusable()
                        .tab_stop(true)
                        .focus_visible(move |s| s.border_color(p.link))
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap(px(7.))
                        .p(px(14.))
                        .bg(p.bg)
                        .border_1()
                        .border_color(p.line)
                        .rounded(px(15.))
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.selection).border_color(p.accent))
                        .child(self.hh_thumbnail(url, 131., 142.))
                        .child(heading(title).max_w_full().truncate())
                        .child(note(p, look.clone()).w_full().text_center())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.hh_request("choose", json!({"choice":i}), cx)
                        })),
                );
            }
        }
        let left = page
            .household
            .choice
            .saturating_sub(m.elapsed)
            .div_ceil(60)
            .max(1);
        card(p)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .child(heading("你更喜欢哪一只？"))
                    .child(control(
                        p,
                        "choose",
                        format!("让{}来挑", page.name),
                        Tone::Quiet,
                        cx,
                    )),
            )
            .child(cards)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .child(hint(
                        p,
                        if m.batch.paused {
                            "已暂停自动挑选".to_owned()
                        } else {
                            format!("{left} 分钟后自动选中偏爱的模样")
                        },
                    ))
                    .child(control(p, "defer", "先不养", Tone::Plain, cx)),
            )
    }

    fn hh_permissions(&self, page: &View, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let preference = |key: &'static str,
                          caption: &'static str,
                          description: String,
                          on: bool,
                          cx: &mut Context<Self>| {
            row()
                .w_full()
                .child(
                    col()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(heading(caption).text_size(px(13.)).line_height(px(19.)))
                        .child(note(p, description)),
                )
                .child(toggle(p, format!("household.pref.{key}"), on).on_click(
                    cx.listener(move |this, _, _, cx| this.hh_request(key, json!({"enabled":!on}), cx)),
                ))
        };
        let mut prefs = card(p).gap(px(12.)).child(preference(
            "auto",
            "允许自主养育和绘图",
            page.permission_status(),
            page.household.auto,
            cx,
        ));
        if page.household.members.iter().any(|m| m.living) {
            prefs = prefs.child(sep(p)).child(preference(
                "more",
                "允许再养小伙伴",
                format!("有小伙伴成年后，{}可以自己决定要不要再养一只。", page.name),
                page.household.more,
                cx,
            ));
        }
        if !page.household.ready {
            prefs = prefs.child(row().child(control(p, "settings", "模型与自主绘图设置", Tone::Quiet, cx)));
        }
        prefs
    }
}
