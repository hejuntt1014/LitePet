//! The library stays in the house. Only the separate player exchanges
//! messages with game pages, including individual question permissions.
use super::*;
use chrono::{DateTime, Local};

const IDEA: &str = "games.idea";
const MAX_IDEA: usize = 2000;

#[derive(Default)]
pub(super) struct State {
    draft: Option<Draft>,
    focus_editor: bool,
    submitting: Option<Submission>,
}

#[derive(Clone, PartialEq, Eq)]
struct Draft {
    id: String,
    seed: String,
}

// The backend emits page-specific state. A fast model may finish while the
// owner is on another page, so the first visible update can be the new game.
#[derive(PartialEq, Eq)]
struct Submission {
    count: usize,
    version: Option<u64>,
}

impl Submission {
    fn capture(state: &Value, id: &str) -> Self {
        Self {
            count: state["games"]["items"].as_array().map_or(0, Vec::len),
            version: find(state, id).and_then(|item| item["version"].as_u64()),
        }
    }
    fn acknowledged(&self, state: &Value, id: &str) -> bool {
        let games = &state["games"];
        if games["build"].is_object() {
            return games["build"]["auto"] != true && games["build"]["source"] == id;
        }
        games["retry"].is_object() || *self != Self::capture(state, id)
    }
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

fn find<'a>(state: &'a Value, id: &str) -> Option<&'a Value> {
    state["games"]["items"]
        .as_array()?
        .iter()
        .find(|item| item["id"] == id)
}

fn active(state: &Value, id: &str) -> bool {
    state["floating"] == true && state["floatingId"] == id
}

#[derive(PartialEq, Eq)]
struct Approval {
    owner: String,
    service: String,
    model: String,
    game: String,
    version: u64,
    builtin: bool,
}

impl Approval {
    fn capture(state: &Value, id: &str) -> Option<Self> {
        let source = if id.is_empty() {
            &Value::Null
        } else {
            find(state, id)?
        };
        let chat = &state["prefs"]["chat"];
        Some(Self {
            owner: text(state, "id").to_owned(),
            service: text(chat, "base").to_owned(),
            model: text(chat, "model").to_owned(),
            game: id.to_owned(),
            version: source["version"].as_u64().unwrap_or_default(),
            builtin: source["builtin"] == true,
        })
    }

    fn current(&self, state: &Value) -> bool {
        Self::capture(state, &self.game).as_ref() == Some(self)
    }

    fn question(&self) -> String {
        let extra = if self.game.is_empty() {
            ""
        } else if self.builtin {
            "和玩法说明"
        } else {
            "、自制游戏源码和运行错误"
        };
        let model = if self.model.is_empty() {
            "对话模型"
        } else {
            &self.model
        };
        format!("将游戏需求、宠物性格{extra}发送给 {model}。服务商可能收费，开始制作吗？")
    }
}

fn elapsed(started: i64, now: i64) -> String {
    let seconds = now.saturating_sub(started).max(0);
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn auto_hint(games: &Value, now: i64) -> String {
    let mut message = "每七天最多制作或修改一次游戏。调用对话模型时，服务商可能收费。".to_owned();
    if games["auto"] == true
        && let Some(next) = games["autoNext"].as_i64().filter(|time| *time > now)
        && let Some(time) = DateTime::from_timestamp(next, 0)
    {
        message.push_str(&format!(
            "下次可制作时间为 {}。",
            time.with_timezone(&Local).format("%m月%d日 %H:%M")
        ));
    }
    message
}

impl House {
    pub(super) fn receive_games(
        &mut self,
        event: &str,
        payload: &Value,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event == "error" {
            self.games.submitting = None;
        }
        if self.page != "games" {
            return;
        }
        match event {
            "state" => {
                if let (Some(job), Some(draft)) = (&self.games.submitting, &self.games.draft)
                    && job.acknowledged(&self.state, &draft.id)
                {
                    self.end_game_draft();
                }
            }
            "submit" if payload == IDEA => self.confirm_game_build(cx),
            "input" if payload == IDEA => cx.notify(),
            _ => {}
        }
    }

    fn end_game_draft(&mut self) {
        self.games = State::default();
        self.clear_fields(IDEA);
    }

    fn edit_game(&mut self, id: &str, seed: &str, cx: &mut Context<Self>) {
        if self.state["games"]["build"].is_object() {
            return;
        }
        if !id.is_empty() && find(&self.state, id).is_none() {
            self.toast("找不到这个游戏", cx);
            return;
        }
        self.clear_fields(IDEA);
        self.games = State {
            draft: Some(Draft {
                id: id.to_owned(),
                seed: seed.to_owned(),
            }),
            focus_editor: true,
            submitting: None,
        };
        self.go("games", cx);
    }

    fn confirm_game_build(&mut self, cx: &mut Context<Self>) {
        if self.games.submitting.is_some() || self.state["games"]["build"].is_object() {
            return;
        }
        let Some(draft) = self.games.draft.clone() else {
            return;
        };
        if self.state["chatReady"] != true {
            self.go("settings", cx);
            return;
        }
        let idea = self.value(IDEA, cx);
        if idea.chars().count() > MAX_IDEA {
            self.toast("游戏需求最多 2000 字，请缩短后再试。", cx);
            return;
        }
        let Some(scope) = Approval::capture(&self.state, &draft.id) else {
            self.toast("找不到要修改的游戏", cx);
            return;
        };
        self.confirm(scope.question(), cx, move |this, _, cx| {
            if this.page != "games"
                || this.games.submitting.is_some()
                || this.games.draft.as_ref() != Some(&draft)
                || this.state["games"]["build"].is_object()
            {
                return;
            }
            if !scope.current(&this.state) || this.state["chatReady"] != true || this.value(IDEA, cx) != idea
            {
                this.toast("游戏或模型设置已变化，请重新确认。", cx);
                return;
            }
            this.games.submitting = Some(Submission::capture(&this.state, &draft.id));
            this.send("game.build", json!({"id":draft.id,"idea":idea}));
            cx.notify();
        });
    }

    fn manage_game(&mut self, id: &str, restore: bool, cx: &mut Context<Self>) {
        let Some(game) = find(&self.state, id) else { return };
        if game["builtin"] == true || active(&self.state, id) || (restore && game["previous"] != true) {
            return;
        }
        let pet = text(&self.state, "id").to_owned();
        let version = game["version"].clone();
        let name = text(game, "name");
        let question = if restore {
            format!("切换「{name}」的版本？当前版本会保留，两个版本共用存档。")
        } else {
            format!("删除「{name}」、保留的版本和全部战绩存档？此操作无法撤销。")
        };
        let id = id.to_owned();
        self.confirm(question, cx, move |this, _, cx| {
            if this.page != "games" || this.state["id"] != pet {
                return;
            }
            let current = find(&this.state, &id);
            if active(&this.state, &id)
                || this.state["games"]["build"].is_object()
                || !current.is_some_and(|game| {
                    game["builtin"] != true
                        && game["version"] == version
                        && (!restore || game["previous"] == true)
                })
            {
                this.toast("游戏状态已变化，请重新选择。", cx);
                return;
            }
            this.send(
                if restore { "game.restore" } else { "game.remove" },
                json!({"id":id}),
            );
        });
    }

    fn game_details(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(game) = find(&self.state, id) else { return };
        let name = text(game, "name").to_owned();
        let id = id.to_owned();
        self.modal(name, cx, move |this, _, cx| {
            let p = this.theme;
            let Some(game) = find(&this.state, &id) else {
                return hint(p, "找不到这个游戏");
            };
            let help = match text(game, "help") {
                "" => text(game, "about"),
                rules => rules,
            };
            let mut body = col()
                .gap_2()
                .child(label("怎么玩").font_weight(FontWeight::SEMIBOLD))
                .child(label(help.to_owned()).line_height(px(21.)))
                .child(hint(p, text(game, "stats").to_owned()));
            if let Some(problem) = game["error"].as_str().filter(|s| !s.is_empty()) {
                body = body
                    .child(sep(p))
                    .child(label("上次游玩遇到问题").text_color(p.warning))
                    .child(hint(p, problem.to_owned()));
            }
            col()
                .gap_3()
                .child(
                    div()
                        .id("games.rules.scroll")
                        .max_h(px(275.))
                        .overflow_y_scroll()
                        .child(body),
                )
                .child(
                    row().justify_end().child(
                        primary(p, "games.rules.done", "知道了")
                            .on_click(cx.listener(|this, _, _, cx| this.close_modal(cx))),
                    ),
                )
        });
    }

    fn switch_game_creation(&mut self, cx: &mut Context<Self>) {
        if self.state["games"]["auto"] == true {
            self.send("game.options", json!({"auto":false}));
            return;
        }
        let Some(scope) = Approval::capture(&self.state, "") else {
            return;
        };
        let prompt = concat!(
            "允许宠物每七天最多自主制作或修改一次游戏？",
            "对话模型将收到游戏需求和宠物性格，修改自制游戏时还会收到源码和运行错误。",
            "服务商可能收费。"
        );
        self.confirm(prompt, cx, move |this, _, cx| {
            if this.page != "games" || this.state["games"]["auto"] == true {
                return;
            }
            if !scope.current(&this.state) {
                this.toast("模型设置已变化，请重新确认。", cx);
                return;
            }
            this.send("game.options", json!({"auto":true}));
        });
    }

    fn game_preferences(&self, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let g = &self.state["games"];
        let invitations = g["invitations"] == true;
        let auto = g["auto"] == true;
        let invite_switch = toggle(p, "games.invites", invitations)
            .aria_label("邀请我玩小游戏")
            .flex_none()
            .on_click(cx.listener(move |this, _, _, _| {
                this.send("game.options", json!({"invitations":!invitations}));
            }));
        let auto_switch = toggle(p, "games.auto", auto)
            .aria_label("允许宠物自主创作小游戏")
            .flex_none()
            .on_click(cx.listener(|this, _, _, cx| this.switch_game_creation(cx)));
        col()
            .gap(px(9.))
            .child(
                row()
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(label(format!("让{}邀请我玩", text(&self.state, "name"))))
                            .child(hint(p, "收到邀请后，点「好呀」开始游戏。")),
                    )
                    .child(invite_switch),
            )
            .child(sep(p))
            .child(
                row()
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(label("允许自主创作"))
                            .child(hint(p, auto_hint(g, Local::now().timestamp()))),
                    )
                    .child(auto_switch),
            )
    }

    fn game_invitation(&mut self, cx: &mut Context<Self>) -> Option<Div> {
        let p = self.theme;
        let invitation = &self.state["games"]["invite"];
        let id = invitation["id"].as_str()?.to_owned();
        if self.state["floating"] == true || find(&self.state, &id).is_none() {
            return None;
        }
        let line = text(invitation, "text").to_owned();
        let src = text(&self.state, "portrait").to_owned();
        let mut offer = row().w_full().gap_2();
        if !src.is_empty() {
            offer = offer.child(self.picture(&src, 36., 39.));
        }
        let decline_id = id.clone();
        Some(
            card(Palette {
                paper: p.selection,
                ..p
            })
            .py(px(9.))
            .child(
                offer
                    .child(label(line).flex_1().min_w_0().font_weight(FontWeight::SEMIBOLD))
                    .child(
                        btn(p, "games.decline", "下次吧")
                            .flex_none()
                            .on_click(cx.listener(move |this, _, _, _| {
                                if this.state["games"]["invite"]["id"] == decline_id {
                                    this.send("game.decline", json!({}));
                                }
                            })),
                    )
                    .child(
                        primary(p, "games.accept", "好呀")
                            .flex_none()
                            .on_click(cx.listener(move |this, _, _, _| {
                                if this.state["games"]["invite"]["id"] == id && this.state["floating"] != true
                                {
                                    this.send("game.open", json!({"id":id}));
                                }
                            })),
                    ),
            ),
        )
    }

    fn game_editor(&mut self, draft: &Draft, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let (heading, question, summary) = match find(&self.state, &draft.id) {
            Some(g) if g["builtin"] == true => (
                format!("改编「{}」", text(g, "name")),
                "描述想调整的玩法、关卡或画面",
                "改编后会另存为新游戏。",
            ),
            Some(g) => (
                format!("修改「{}」", text(g, "name")),
                "描述想调整的玩法、关卡或画面",
                "保留当前版本和存档。",
            ),
            None => (
                "想玩什么？".to_owned(),
                "例如，和我轮流翻牌，配对成功就收集一朵小花",
                "留空让宠物自由创作。",
            ),
        };
        let area = self.area(IDEA, &draft.seed, question, 3, window, cx);
        if std::mem::take(&mut self.games.focus_editor) {
            self.focus_field(IDEA, window, cx);
        }
        let count = self.value(IDEA, cx).chars().count();
        let ready = self.state["chatReady"] == true;
        let model = text(&self.state["prefs"]["chat"], "model");
        let cost = if ready {
            let model = if model.is_empty() { "对话模型" } else { model };
            format!("{summary}使用 {model}，服务商可能收费。")
        } else {
            format!("{summary}请先在设置中启用对话模型。")
        };
        let mut controls = row().child(hint(p, cost).min_w_0().flex_1());
        if self.games.submitting.is_some() {
            controls = controls.child(hint(p, "正在提交…"));
        } else {
            controls =
                controls
                    .child(btn(p, "games.cancel", "取消").flex_none().on_click(cx.listener(
                        |this, _, _, cx| {
                            this.end_game_draft();
                            cx.notify();
                        },
                    )))
                    .child(
                        primary(p, "games.build", if ready { "开始制作" } else { "去设置" })
                            .flex_none()
                            .on_click(cx.listener(|this, _, _, cx| this.confirm_game_build(cx))),
                    );
        }
        card(p)
            .child(
                row()
                    .justify_between()
                    .child(
                        label(heading)
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex_1()
                            .min_w_0()
                            .truncate(),
                    )
                    .child(
                        hint(p, format!("{count} / {MAX_IDEA}"))
                            .when(count > MAX_IDEA, |d| d.text_color(p.red)),
                    ),
            )
            .child(area)
            .child(controls)
    }

    fn game_progress(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let phase = self.frame(1000, 3, window);
        let animate = self.state["prefs"]["effects"] != false;
        let job = &self.state["games"]["build"];
        let started = job["started"].as_i64().unwrap_or_default();
        let since = elapsed(started, Local::now().timestamp());
        let idea = match text(job, "idea") {
            "" => "自由创作",
            s => s,
        };
        let id = text(job, "id").to_owned();
        let dots = row().gap(px(3.)).children((0..3).map(|i| {
            div()
                .size(px(5.))
                .rounded_full()
                .bg(if !animate || i == phase { p.accent } else { p.line })
        }));
        card(p)
            .child(
                row()
                    .child(dots)
                    .child(
                        label(text(job, "title").to_owned())
                            .font_weight(FontWeight::SEMIBOLD)
                            .min_w_0()
                            .flex_1()
                            .truncate(),
                    )
                    .child(hint(p, since))
                    .child(
                        danger(p, "games.stop", "停止制作")
                            .flex_none()
                            .on_click(cx.listener(move |this, _, _, _| {
                                let running = &this.state["games"]["build"];
                                if running["id"] == id && running["started"] == started {
                                    this.send("game.stop", json!({}));
                                }
                            })),
                    ),
            )
            .child(hint(p, idea.to_owned()).line_clamp(3))
            .child(hint(p, "制作期间可以继续玩游戏。"))
    }

    fn game_retry(&self, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let retry = &self.state["games"]["retry"];
        let id = text(retry, "id").to_owned();
        let idea = text(retry, "idea").to_owned();
        card(p).child(
            row()
                .child(
                    label(text(retry, "message").to_owned())
                        .text_color(p.warning)
                        .min_w_0()
                        .flex_1(),
                )
                .child(
                    quiet(p, "games.dismiss", "收起")
                        .flex_none()
                        .on_click(cx.listener(|this, _, _, _| this.send("game.dismiss", json!({})))),
                )
                .child(
                    btn(p, "games.retry", "查看需求")
                        .flex_none()
                        .on_click(cx.listener(move |this, _, _, cx| this.edit_game(&id, &idea, cx))),
                ),
        )
    }

    fn game_tile(&self, g: &Value, editing: bool, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let id = text(g, "id");
        let builtin = g["builtin"] == true;
        let playing = active(&self.state, id);
        let error = g["error"].as_str().is_some_and(|s| !s.is_empty());
        let info_id = id.to_owned();
        let mut header = row()
            .gap_1()
            .child(
                label(text(g, "icon").to_owned())
                    .font_family("Segoe UI Emoji")
                    .text_size(px(20.))
                    .flex_none(),
            )
            .child(
                label(text(g, "name").to_owned())
                    .font_weight(FontWeight::SEMIBOLD)
                    .min_w_0()
                    .flex_1()
                    .truncate(),
            );
        if !builtin {
            let version = g["version"].as_u64().unwrap_or(1);
            header = header.child(
                hint(p, format!("自制 · v{version}"))
                    .bg(p.message)
                    .text_color(p.link)
                    .text_size(px(11.))
                    .px_1()
                    .rounded(px(4.))
                    .flex_none(),
            );
        }
        header = header.child(
            quiet(
                p,
                format!("games.info.{id}"),
                if error { "查看问题" } else { "玩法" },
            )
            .when(error, |el| el.text_color(p.warning))
            .flex_none()
            .on_click(cx.listener(move |this, _, _, cx| this.game_details(&info_id, cx))),
        );
        let mut controls = row().w_full().gap_1().flex_wrap().justify_end();
        if !editing {
            let edit = id.to_owned();
            controls = controls.child(
                quiet(
                    p,
                    format!("games.edit.{id}"),
                    if builtin { "改编" } else { "修改" },
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let seed = if error {
                        "修复上次游玩中出现的问题。"
                    } else {
                        ""
                    };
                    this.edit_game(&edit, seed, cx);
                })),
            );
            if !builtin && !playing {
                if g["previous"] == true {
                    let restore = id.to_owned();
                    controls =
                        controls.child(quiet(p, format!("games.restore.{id}"), "切换版本").on_click(
                            cx.listener(move |this, _, _, cx| this.manage_game(&restore, true, cx)),
                        ));
                }
                let remove = id.to_owned();
                controls = controls.child(
                    danger(p, format!("games.remove.{id}"), "删除")
                        .on_click(cx.listener(move |this, _, _, cx| this.manage_game(&remove, false, cx))),
                );
            }
        }
        let open = id.to_owned();
        controls = if playing {
            controls.child(
                primary(p, format!("games.focus.{id}"), "在玩")
                    .on_click(cx.listener(|this, _, _, _| this.send("player.focus", json!({})))),
            )
        } else if self.state["floating"] == true {
            controls.child(
                btn(p, format!("games.busy.{id}"), "开始")
                    .aria_label("请先结束当前游戏")
                    .tab_stop(false)
                    .opacity(0.48)
                    .cursor_default(),
            )
        } else {
            controls.child(
                primary(p, format!("games.open.{id}"), "开始")
                    .min_w(px(56.))
                    .on_click(cx.listener(move |this, _, _, _| {
                        if this.state["floating"] != true && find(&this.state, &open).is_some() {
                            this.send("game.open", json!({"id":open}));
                        }
                    })),
            )
        };
        col()
            .rounded(px(10.))
            .border_1()
            .border_color(p.line)
            .px(px(12.))
            .pt(px(10.))
            .pb(px(12.))
            .gap(px(3.))
            .min_w_0()
            .when(playing, |tile| tile.border_color(p.accent))
            .child(header)
            .child(
                hint(
                    p,
                    [text(g, "about"), text(g, "stats")]
                        .into_iter()
                        .filter(|t| !t.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · "),
                )
                .w_full()
                .truncate(),
            )
            .child(controls.mt_1())
    }

    pub(super) fn render_games(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let draft = self.games.draft.clone();
        let building = self.state["games"]["build"].is_object();
        let editing = building || draft.is_some();
        let mut heading = row().w_full().child(
            col()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(title("小游戏").text_size(px(14.)))
                .child(hint(
                    p,
                    format!("和{}一起玩，也可以请它为你做游戏。", text(&self.state, "name")),
                )),
        );
        if self.state["floating"] == true {
            heading = heading.child(
                btn(p, "games.focus", "回到游戏")
                    .on_click(cx.listener(|this, _, _, _| this.send("player.focus", json!({})))),
            );
        }
        let mut page = card(p)
            .pt(px(12.))
            .px(px(16.))
            .pb(px(15.))
            .gap(px(8.))
            .min_w_0()
            .child(heading)
            .child(self.game_preferences(cx))
            .child(sep(p));
        if !editing {
            let text = format!("＋ 让{}做一个新游戏", text(&self.state, "name"));
            page = page.child(
                row().child(
                    quiet(p, "games.new", text)
                        .on_click(cx.listener(|this, _, _, cx| this.edit_game("", "", cx))),
                ),
            );
        }
        if let Some(invite) = self.game_invitation(cx) {
            page = page.child(invite);
        }
        if building {
            page = page.child(self.game_progress(window, cx));
        } else if let Some(draft) = draft {
            page = page.child(self.game_editor(&draft, window, cx));
        } else if self.state["games"]["retry"].is_object() {
            page = page.child(self.game_retry(cx));
        }
        let items = self.state["games"]["items"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        let columns =
            (((self.content_width(window) - 26.) / 318.).floor() as u16).clamp(1, items.len().max(1) as u16);
        let grid = div()
            .grid()
            .flex_shrink_0()
            .w_full()
            .min_w_0()
            .gap_2()
            .grid_cols(columns)
            .children(items.iter().map(|game| self.game_tile(game, editing, cx)));
        page.child(grid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_consent_tracks_the_selected_pet_game_version_and_chat_destination() {
        let mut state = json!({
            "id":"pet-1",
            "prefs":{"chat":{"base":"https://one.invalid","model":"sample"}},
            "games":{"items":[
                {"id":"a3","builtin":true,"version":1},
                {"id":"local","builtin":false,"version":2}
            ]}
        });
        assert!(Approval::capture(&state, "missing").is_none());
        let new = Approval::capture(&state, "").unwrap();
        let builtin = Approval::capture(&state, "a3").unwrap();
        let custom = Approval::capture(&state, "local").unwrap();
        assert!(!new.question().contains("源码"));
        assert!(builtin.question().contains("玩法说明"));
        assert!(!builtin.question().contains("源码"));
        assert!(custom.question().contains("源码"));
        assert!(custom.current(&state));
        state["games"]["items"][1]["version"] = 3.into();
        assert!(!custom.current(&state));
        assert!(builtin.current(&state));
        state["prefs"]["chat"]["base"] = "https://two.invalid".into();
        assert!(!builtin.current(&state));
        state["prefs"]["chat"]["base"] = "https://one.invalid".into();
        state["id"] = "pet-2".into();
        assert!(!new.current(&state));
    }

    #[test]
    fn a_completed_build_can_be_acknowledged_after_a_page_switch() {
        let mut state = json!({"games":{"items":[{"id":"g-7","version":2}]}});
        let new = Submission::capture(&state, "");
        let edit = Submission::capture(&state, "g-7");
        state["games"]["items"][0]["played"] = 4.into();
        assert!(!edit.acknowledged(&state, "g-7"));
        state["games"]["build"] = json!({"auto":true,"source":"g-7"});
        assert!(!edit.acknowledged(&state, "g-7"));
        state["games"]["build"] = Value::Null;
        state["games"]["items"][0]["version"] = 3.into();
        assert!(edit.acknowledged(&state, "g-7"));
        assert!(!new.acknowledged(&state, ""));
        state["games"]["items"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"g-8","version":1}));
        assert!(new.acknowledged(&state, ""));
    }

    #[test]
    fn build_timer_and_weekly_cooldown_respect_clock_changes() {
        assert_eq!(elapsed(90, 83), "0:00");
        assert_eq!(elapsed(90, 241), "2:31");
        let g = json!({"auto":true,"autoNext":1800});
        assert!(auto_hint(&g, 1500).contains("下次"));
        assert!(!auto_hint(&g, 1800).contains("下次"));
        assert!(!auto_hint(&json!({"auto":false,"autoNext":5000}), 100).contains("下次"));
    }
}
