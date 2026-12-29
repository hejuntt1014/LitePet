use super::*;

impl House {
    pub(super) fn ev_library(&self, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let items = list(&self.state["evolution"]["items"]);
        let count = items.iter().filter(|it| it["kind"] == "ready").count();
        let mut library = card(p)
            .child(
                row()
                    .justify_between()
                    .child(
                        row()
                            .child(heading("主宠动作"))
                            .child(hint(p, format!("{count} 个动作"))),
                    )
                    .child(btn(p, "evolution.custom", "自定义动作").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.ev_open_edit(Edit::Draw, "", cx);
                        },
                    ))),
            )
            .child(hint(p, "点击表演，按住 Shift 点击可逐帧预览。右键重画。"));
        let mut lessons = card(p).child(heading("教它新动作"));
        let mut teachable = false;
        for entry in items.iter().filter(|it| it["kind"] == "idea") {
            teachable = true;
            lessons = lessons.child(self.ev_suggestion(entry, cx));
        }
        for (kind, paired, name) in [
            ("ready", false, ""),
            ("ready", true, "和小伙伴一起"),
            ("missing", false, "这套造型还缺的动作"),
            ("missing", true, "待补画的互动动作"),
            ("lesson", false, ""),
            ("lesson", true, "和小伙伴一起"),
        ] {
            let matches = items
                .iter()
                .filter(|it| it["kind"] == kind && (it["pose"]["needs_companion"] == true) == paired)
                .collect::<Vec<_>>();
            if matches.is_empty() {
                continue;
            }
            let mut group = col().gap_2();
            if !name.is_empty() {
                group = group.child(hint(p, name).font_weight(FontWeight::SEMIBOLD));
            }
            let mut chips = row().flex_wrap().gap_2();
            for value in matches {
                chips = if kind == "ready" {
                    chips.child(self.ev_chip(value, cx))
                } else {
                    chips.child(self.ev_lesson(value, cx))
                };
            }
            group = group.child(chips);
            if paired && kind == "ready" && self.state["members"].as_u64().unwrap_or_default() == 0 {
                group = group.child(
                    row().child(hint(p, "互动动作需要小伙伴出场。")).child(
                        quiet(p, "evolution.companions", "选择小伙伴")
                            .on_click(cx.listener(|this, _, _, cx| this.go("household", cx))),
                    ),
                );
            }
            if kind == "lesson" {
                teachable = true;
                lessons = lessons.child(group);
            } else {
                if !name.is_empty() {
                    library = library.child(sep(p));
                }
                library = library.child(group);
            }
        }
        col().gap_3().child(library).when(teachable, |c| c.child(lessons))
    }

    fn ev_chip(&self, item: &Value, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let id = word(&item["pose"]["id"]).to_owned();
        let name = word(&item["pose"]["label"]).to_owned();
        let progress = item["running"] == true;
        let retry = item["retry"] == true;
        let play_id = id.clone();
        let preview_id = id.clone();
        let icon_name = if progress {
            "brush"
        } else if retry {
            "refresh"
        } else {
            "eye"
        };
        let play = quiet(p, format!("evolution.play.{id}"), name.clone())
            .aria_label(format!("表演「{name}」"))
            .max_w(px(174.))
            .truncate()
            .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                if event.modifiers().shift {
                    this.ev_preview(&play_id, cx)
                } else {
                    this.ev_send("evo.play", json!({"id":play_id}))
                }
            }));
        let inspect = icon_btn(p, format!("evolution.view.{id}"), icon_name)
            .aria_label(format!("预览和编辑「{name}」"))
            .on_click(cx.listener(move |this, _, _, cx| this.ev_preview(&preview_id, cx)));
        let mut chip = row()
            .gap_0()
            .rounded_md()
            .border_1()
            .border_color(if retry { p.warning } else { p.line })
            .bg(if progress { p.selection } else { p.surface })
            .child(play)
            .child(inspect);
        if !progress && id != "look" {
            chip = chip.on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.ev_open_edit(Edit::Draw, &id, cx);
                }),
            );
        }
        chip
    }

    fn ev_lesson(&self, item: &Value, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let id = word(&item["pose"]["id"]).to_owned();
        let name = word(&item["pose"]["label"]);
        if item["running"] == true {
            return row()
                .child(icon("brush", 14., p.accent))
                .child(hint(p, format!("{name} · 绘制中")));
        }
        let text = if item["retry"] == true {
            format!("{name} · 重试")
        } else if item["kind"] == "missing" {
            format!("{name} · 补画")
        } else {
            format!("＋ {name}")
        };
        row().child(
            btn(p, format!("evolution.lesson.{id}"), text)
                .max_w(px(250.))
                .truncate()
                .on_click(cx.listener(move |this, _, _, cx| this.ev_open_edit(Edit::Draw, &id, cx))),
        )
    }

    fn ev_suggestion(&self, item: &Value, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let id = word(&item["pose"]["id"]).to_owned();
        let reason = match word(&item["reason"]) {
            "level" => "好感升级",
            "brain" => "新想法",
            "routine" => "组合动作",
            "manual" => "上次未完成",
            _ => "新动作",
        };
        let mut caption = row()
            .flex_wrap()
            .child(hint(p, reason).text_color(p.accent))
            .child(label(word(&item["pose"]["label"]).to_owned()).font_weight(FontWeight::SEMIBOLD));
        if item["pose"]["needs_companion"] == true {
            caption = caption.child(hint(p, "需要小伙伴"));
        }
        let mut idea = row().rounded_lg().bg(p.selection).p_3().child(
            col()
                .flex_1()
                .min_w(px(0.))
                .gap_1()
                .child(caption)
                .child(label(word(&item["pose"]["prompt"]).to_owned()).line_clamp(3)),
        );
        if item["running"] == true {
            idea = idea.child(hint(p, "绘制中…"));
        } else {
            let learn = id.clone();
            idea = idea
                .child(
                    btn(
                        p,
                        format!("evolution.accept.{id}"),
                        if item["retry"] == true {
                            "重试"
                        } else {
                            "去学习"
                        },
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.ev_open_edit(Edit::Draw, &learn, cx))),
                )
                .child(icon_btn(p, format!("evolution.dismiss.{id}"), "x").on_click(
                    cx.listener(move |this, _, _, _| this.ev_send("evo.dismiss", json!({"id":id}))),
                ));
        }
        idea
    }
}
