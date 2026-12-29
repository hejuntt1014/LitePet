//! Shared companion summary and navigation, display settings and pet profile.
use super::*;
use gpui_component::tooltip::Tooltip;
use litepet_core::{art, life::PERSONALITIES};

mod options;
mod persona;

#[derive(Default)]
pub(super) struct State {
    personality: String,
    pending_size: Option<u32>,
}

const GROUPS: &[(&str, &str)] = &[
    ("home", "陪伴"),
    ("evolution", "动作库"),
    ("games", "小游戏"),
    ("household", "生活"),
    ("brain", "大脑"),
    ("gallery", "换宠物"),
];
const MOVES: &[(&str, &str)] = &[("evolution", "主宠动作"), ("habits", "动作习惯")];
const LIFE: &[(&str, &str)] = &[
    ("household", "小伙伴"),
    ("memory", "记忆与日记"),
    ("time", "专注与提醒"),
];

fn group(page: &str) -> &str {
    match page {
        "habits" => "evolution",
        "memory" | "time" => "household",
        "persona" => "home",
        _ => page,
    }
}

fn about(persona: &Value) -> String {
    let personality = persona["personality"].as_str().unwrap_or_default();
    let trait_name = PERSONALITIES
        .iter()
        .find(|(id, ..)| *id == personality)
        .map_or(personality, |(_, label, ..)| *label);
    let mut parts = Vec::new();
    if !trait_name.is_empty() {
        parts.push(trait_name.to_owned());
    }
    for (key, caption) in [("call_user", "叫你"), ("catchphrase", "口头禅")] {
        if let Some(value) = persona[key].as_str().filter(|s| !s.is_empty()) {
            parts.push(format!("{caption}「{value}」"));
        }
    }
    parts.join(" · ")
}

fn learned(moves: &[Value]) -> usize {
    moves
        .iter()
        .filter_map(|m| m["id"].as_str())
        .filter(|id| !matches!(*id, "neutral" | art::LOOK) && !art::ATLAS.iter().any(|(key, ..)| key == id))
        .count()
}

fn meter(p: Palette, caption: &'static str, value: String, fraction: f32, tint: Hsla) -> Div {
    col()
        .flex_1()
        .min_w_0()
        .gap(px(4.))
        .child(
            row()
                .w_full()
                .justify_between()
                .gap(px(6.))
                .text_size(px(11.))
                .line_height(px(16.))
                .child(caption)
                .child(div().font_family("Segoe UI").truncate().child(value)),
        )
        .child(
            div()
                .w_full()
                .h(px(5.))
                .rounded_full()
                .bg(p.surface.blend(p.muted.opacity(0.12)))
                .child(
                    div()
                        .h_full()
                        .rounded_full()
                        .w(relative(fraction.clamp(0., 1.)))
                        .bg(tint),
                ),
        )
}

fn meters(p: Palette, state: &Value, compact: bool) -> Div {
    let v = &state["vitals"];
    let mut bars = row()
        .w_full()
        .gap(px(if compact { 10. } else { 15. }))
        .mt(px(4.))
        .min_w_0();
    for (key, caption, tint) in [
        ("fullness", "饱腹", 0xf6a54a),
        ("mood", "心情", 0xf07aa0),
        ("energy", "精力", 0x6cc3a8),
    ] {
        let amount = v[key].as_f64().unwrap_or_default().round().clamp(0., 100.) as u32;
        bars = bars.child(meter(
            p,
            caption,
            amount.to_string(),
            amount as f32 / 100.,
            rgb(tint).into(),
        ));
    }
    let affinity = v["affection"].as_f64().unwrap_or_default().floor() as u32;
    let points = state["nextLevel"]
        .as_f64()
        .map_or_else(|| affinity.to_string(), |next| format!("{affinity}/{next:.0}"));
    bars.child(meter(
        p,
        "好感",
        points,
        state["progress"].as_f64().unwrap_or_default() as f32,
        rgb(0xe2725b).into(),
    ))
}

fn badge(text: impl IntoElement, foreground: u32, fill: u32) -> Div {
    div()
        .flex_none()
        .rounded(px(10.))
        .bg(rgb(fill))
        .text_color(rgb(foreground))
        .px(px(7.))
        .py(px(2.))
        .text_size(px(10.5))
        .line_height(px(15.25))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

impl House {
    pub(super) fn receive_home(
        &mut self,
        event: &str,
        payload: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            "enter" => {
                self.home.pending_size = None;
                if self.page == "persona" {
                    self.clear_fields("home.persona.");
                    self.home.personality = persona::choice(&self.state["persona"]).to_owned();
                }
            }
            "state" if self.home.pending_size.map(u64::from) == self.state["prefs"]["size"].as_u64() => {
                self.home.pending_size = None;
            }
            "submit"
                if self.page == "persona"
                    && payload.as_str().is_some_and(|s| s.starts_with("home.persona.")) =>
            {
                self.save_companion(window, cx);
            }
            _ => {}
        }
    }

    pub(super) fn render_home(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        if self.page == "persona" {
            self.render_companion_editor(window, cx)
        } else {
            self.render_pet_options(window, cx)
        }
    }

    pub(super) fn render_pet_header(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let compact = f32::from(window.viewport_size().width) <= 910.;
        let diameter = if compact { 90. } else { 104. };
        let avatar_w = diameter - 10.;
        let avatar_h = avatar_w * art::H as f32 / art::W as f32;
        let state = &self.state;
        let moves = state["moves"].as_array().map_or(&[][..], Vec::as_slice);
        let count = moves
            .iter()
            .find(|m| m["id"] == "idle")
            .and_then(|m| m["frames"].as_u64())
            .unwrap_or(1)
            .max(1) as usize;
        let avatar = match state["idle"].as_str().filter(|s| !s.is_empty()) {
            Some(sheet) => self.animated_sprite(sheet, count, 1650 / count as u64, avatar_w, avatar_h),
            None => self.picture(state["portrait"].as_str().unwrap_or_default(), avatar_w, avatar_h),
        };
        let portrait = div()
            .id("home.avatar")
            .role(gpui::Role::Button)
            .aria_label("摸摸头")
            .focusable()
            .tab_stop(true)
            .border_1()
            .border_color(Hsla::transparent_black())
            .focus_visible(move |s| s.border_color(p.link))
            .size(px(diameter))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(p.surface.blend(p.chrome.opacity(0.34)))
            .cursor_pointer()
            .hover(move |s| s.bg(p.selection))
            .tooltip(|w, cx| Tooltip::new("摸摸头").build(w, cx))
            .child(avatar)
            .on_click(cx.listener(|this, _, _, _| this.send("care", json!({"id":"pat"}))));
        let name = state["name"].as_str().unwrap_or_default().to_owned();
        let level = state["level"].as_u64().unwrap_or(1).saturating_sub(1);
        let level_name = state["levelName"].as_str().unwrap_or_default();
        let identity = row()
            .gap(px(10.))
            .w_full()
            .min_w_0()
            .child(
                title(name.clone())
                    .text_size(px(18.))
                    .line_height(px(26.))
                    .font_weight(FontWeight(650.))
                    .min_w_0()
                    .truncate()
                    .id("home.name")
                    .tooltip(move |w, cx| Tooltip::new(name.clone()).build(w, cx)),
            )
            .child(badge(
                row()
                    .gap(px(2.75))
                    .child(div().font_family("Segoe UI").child(format!("♥ Lv{level}")))
                    .child(level_name.to_owned()),
                0xc2410c,
                0xffedd5,
            ))
            .when(state["sleeping"] == true, |r| {
                r.child(badge("睡着了 Zz".to_owned(), 0x4f6aa3, 0xe7edf8))
            });
        let traits = about(&state["persona"]);
        let details = col()
            .flex_1()
            .min_w_0()
            .gap(px(7.))
            .child(identity)
            .when(!traits.is_empty(), |d| {
                d.child(
                    hint(p, traits.clone())
                        .text_size(px(12.))
                        .line_height(px(17.5))
                        .truncate()
                        .id("home.traits")
                        .tooltip(move |w, cx| Tooltip::new(traits.clone()).build(w, cx)),
                )
            })
            .child(meters(p, state, compact))
            .child(self.pet_stash(learned(moves), compact, cx));
        let bottom = p
            .surface
            .blend(p.chrome.opacity(0.15))
            .opacity(p.paper.a * 0.85 + 0.15);
        let summary = card(p)
            .p(px(14.))
            .gap(px(14.))
            .mb(px(2.))
            .rounded(px(14.))
            .bg(gpui::linear_gradient(
                160.,
                gpui::linear_color_stop(p.paper, 0.),
                gpui::linear_color_stop(bottom, 1.),
            ))
            .child(
                row()
                    .w_full()
                    .gap(px(if compact { 12. } else { 16. }))
                    .child(portrait)
                    .child(details),
            )
            .child(self.pet_actions(compact, cx));

        let current = group(&self.page);
        let mut header = col()
            .gap(px(12.))
            .child(summary)
            .child(self.pet_tabs(GROUPS, current, false, cx));
        let nested = match current {
            "evolution" => MOVES,
            "household" => LIFE,
            _ => &[],
        };
        if !nested.is_empty() {
            header = header.child(self.pet_tabs(nested, &self.page, true, cx));
        }
        header
    }

    fn pet_tabs(
        &self,
        items: &'static [(&'static str, &'static str)],
        selected: &str,
        nested: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.theme;
        let mut tabs = row()
            .p(px(3.))
            .gap(px(3.))
            .bg(if p.scene {
                p.chrome.opacity(0.78)
            } else {
                p.surface.blend(p.chrome.opacity(0.42))
            })
            .rounded(px(9.))
            .when(!nested, |tabs| tabs.w_full());
        let key = if nested {
            if items.len() == 2 { "motions" } else { "life" }
        } else {
            "companion"
        };
        tabs = self.liquid_tabs(
            tabs,
            key,
            items.iter().position(|(id, _)| *id == selected).unwrap_or(0),
            cx,
        );
        for &(id, caption) in items {
            let item = tab(p, format!("home.tab.{nested}.{id}"), caption, id == selected)
                .when_else(
                    nested,
                    |t| {
                        t.text_size(px(12.))
                            .line_height(px(17.))
                            .px(px(12.))
                            .py(px(3.))
                            .min_h(px(25.))
                    },
                    |t| t.flex_1().min_w_0().px(px(3.)).min_h(px(29.5)),
                )
                .when(id == "gallery", |t| {
                    t.gap(px(3.)).child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::NORMAL)
                            .font_family("Segoe UI")
                            .text_color(p.muted)
                            .child(self.state["petCount"].as_u64().unwrap_or(1).to_string()),
                    )
                })
                .on_click(cx.listener(move |this, _, _, cx| this.go(id, cx)));
            tabs = tabs.child(item);
        }
        if nested { row().child(tabs) } else { tabs }
    }

    fn pet_stash(&self, moves: usize, compact: bool, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let mut stash = row()
            .gap(px(8.))
            .flex_none()
            .text_size(px(11.5))
            .line_height(px(16.7))
            .text_color(p.muted);
        for (i, treat) in self.state["treats"].as_array().into_iter().flatten().enumerate() {
            let count = treat["count"].as_u64().unwrap_or_default();
            if i > 0 && count == 0 {
                continue;
            }
            let key = treat["key"].as_str().unwrap_or_default().to_owned();
            let name = treat["name"].as_str().unwrap_or_default();
            let symbol = treat["icon"].as_str().unwrap_or_default();
            let tip = format!("喂{name}，剩余 {count} 份");
            let food = div()
                .id(SharedString::from(format!("home.treat.{key}")))
                .role(gpui::Role::Button)
                .aria_label(tip.clone())
                .when(count > 0, |d| {
                    d.focusable()
                        .tab_stop(true)
                        .focus_visible(move |s| s.bg(p.selection))
                })
                .flex_none()
                .rounded(px(5.))
                .child(format!("{symbol} {count}"))
                .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx));
            let food =
                if count == 0 {
                    food.opacity(0.55)
                } else {
                    food.cursor_pointer()
                        .hover(move |s| s.bg(p.selection).text_color(p.link))
                        .on_click(cx.listener(move |this, _, _, _| {
                            this.send("care", json!({"id":"feed","treat": key}))
                        }))
                };
            stash = stash.child(food);
        }
        row()
            .w_full()
            .flex_wrap()
            .gap(px(12.))
            .text_color(p.muted)
            .text_size(px(11.5))
            .line_height(px(16.7))
            .child(stash)
            .child(format!("已学会 {moves} 个新动作"))
            .when(!compact, |s| s.child("陪它玩或完成专注会掉落零食"))
    }

    fn pet_actions(&self, compact: bool, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let gap = px(if compact { 5. } else { 7. });
        let mut links = row().gap(gap).flex_none();
        for (page, caption, glyph) in [
            ("chat", "和它聊天", "chat"),
            ("persona", "编辑设定", "edit"),
            ("studio", "创建宠物", "wand"),
        ] {
            let id = format!("home.open.{page}");
            let (button, tint) = if page == "chat" {
                (primary(p, id, caption), p.button_pair().1)
            } else {
                (btn(p, id, caption), p.ink)
            };
            links = links.child(
                button
                    .flex_row_reverse()
                    .gap(px(5.))
                    .px(px(9.))
                    .when(!compact, |b| b.child(icon(glyph, 14., tint)))
                    .on_click(cx.listener(move |this, _, _, cx| this.go(page, cx))),
            );
        }
        let mut actions = row().gap(gap).flex_none();
        let sleep_label = if self.state["sleeping"] == true {
            "叫醒"
        } else {
            "休息"
        };
        for (id, caption) in [
            ("feed", "喂零食"),
            ("pat", "摸头"),
            ("poke", "戳一下"),
            ("sleep", sleep_label),
        ] {
            if self.page == "gallery" && id != "sleep" {
                continue;
            }
            actions = actions.child(
                quiet(p, format!("home.care.{id}"), caption)
                    .px(px(6.))
                    .py(px(3.))
                    .min_h(px(25.))
                    .text_color(p.ink)
                    .on_click(cx.listener(move |this, _, _, _| this.send("care", json!({"id":id})))),
            );
        }
        actions = actions.child(
            quiet(p, "home.reset", "回到主屏")
                .px(px(6.))
                .py(px(3.))
                .min_h(px(25.))
                .text_color(p.ink)
                .on_click(cx.listener(|this, _, _, _| this.send("reset", json!({})))),
        );
        row()
            .w_full()
            .justify_between()
            .flex_wrap()
            .gap(gap)
            .child(links)
            .child(actions)
    }
}
