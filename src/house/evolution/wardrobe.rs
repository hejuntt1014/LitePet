use super::*;

impl House {
    pub(super) fn ev_wardrobe(&self, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let e = &self.state["evolution"];
        let active = word(&e["active"]).to_owned();
        let name = word(&e["name"]).to_owned();
        let looks = list(&e["looks"]);
        let idea = &e["idea"];
        let mut actions = row().flex_wrap();
        if !active.is_empty() {
            let original = name.clone();
            actions = actions
                .child(
                    quiet(p, "evolution.rename", "改名").on_click(cx.listener(|this, _, _, cx| {
                        this.ev_open_edit(Edit::Rename, "", cx);
                    })),
                )
                .child(
                    quiet(p, "evolution.redesign", "重画").on_click(cx.listener(move |this, _, _, cx| {
                        this.ev_confirm(
                            format!("去画室重画「{original}」？同名造型完成后会替换当前造型和专属动作图。"),
                            "evo.outfit",
                            json!({"redraw":true}),
                            false,
                            cx,
                        );
                    })),
                )
                .child(
                    danger(p, "evolution.remove", "移除").on_click(cx.listener(move |this, _, _, cx| {
                        let e = &this.state["evolution"];
                        this.ev_confirm(
                            format!("移除「{}」和专属动作图？宠物会换回默认造型。", word(&e["name"])),
                            "evo.remove",
                            json!({"id":e["active"]}),
                            false,
                            cx,
                        );
                    })),
                );
        }
        let new = primary(p, "evolution.outfit", "新造型").on_click(cx.listener(|this, _, _, _| {
            this.ev_send("evo.outfit", json!({}));
        }));
        let mut body = card(p).child(
            row()
                .justify_between()
                .child(heading("衣柜"))
                .child(actions.child(new)),
        );
        let mut rail = row().flex_wrap().gap_3();
        for look in looks {
            let id = word(&look["id"]).to_owned();
            let name = word(&look["label"]).to_owned();
            let current = id == active;
            let source = if current && !word(&self.state["portrait"]).is_empty() {
                word(&self.state["portrait"])
            } else {
                word(&look["thumb"])
            };
            let portrait = self.picture(source, 62., 67.);
            let wear = id.clone();
            let tile = div()
                .id(SharedString::from(format!("evolution.wear.{id}")))
                .role(gpui::Role::Button)
                .focusable()
                .tab_stop(true)
                .aria_label(if current {
                    format!("正在穿「{name}」")
                } else {
                    format!("换上「{name}」")
                })
                .focus_visible(move |s| s.border_color(p.link))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_1()
                .w(px(108.))
                .p_2()
                .rounded_lg()
                .border_1()
                .border_color(if current { p.accent } else { p.line })
                .bg(if current { p.selection } else { p.field })
                .cursor_pointer()
                .hover(move |s| s.border_color(p.accent))
                .child(portrait)
                .child(
                    row()
                        .gap_1()
                        .max_w(px(90.))
                        .when(current, |r| r.child(icon("check", 13., p.accent)))
                        .child(
                            label(name.clone())
                                .truncate()
                                .min_w(px(0.))
                                .text_color(if current { p.accent } else { p.ink }),
                        ),
                )
                .on_click(cx.listener(move |this, _, _, _| {
                    if !current {
                        this.ev_send("evo.wear", json!({"id":wear}));
                    }
                }));
            let mut entry = row().gap_1().items_start().child(tile);
            if !current && !id.is_empty() {
                entry = entry.child(
                    icon_btn(p, format!("evolution.drop.{id}"), "x")
                        .aria_label(format!("移除造型「{name}」"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.ev_confirm(
                                format!("移除「{name}」和这套造型专属的动作图？"),
                                "evo.remove",
                                json!({"id":id}),
                                false,
                                cx,
                            );
                        })),
                );
            }
            rail = rail.child(entry);
        }
        if looks.len() == 1 {
            rail = rail.child(
                col()
                    .flex_1()
                    .min_w(px(175.))
                    .gap_1()
                    .child(
                        label(format!("给{}挑一套新衣服", word(&self.state["name"])))
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(hint(
                        p,
                        "在画室描述衣服和配饰。换装后，性格、好感和学过的动作都会保留。",
                    )),
            );
        }
        body = body.child(rail);
        if idea.is_object() {
            body = body.child(
                row()
                    .rounded_lg()
                    .p_3()
                    .bg(p.selection)
                    .child(
                        col()
                            .flex_1()
                            .min_w(px(0.))
                            .gap_1()
                            .child(
                                label(format!(
                                    "{}想试试「{}」",
                                    word(&self.state["name"]),
                                    word(&idea["label"])
                                ))
                                .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(hint(p, word(&idea["prompt"]).to_owned())),
                    )
                    .child(btn(p, "evolution.outfit.idea", "去画室").on_click(cx.listener(
                        |this, _, _, _| {
                            this.ev_send("evo.outfit", json!({"idea":true}));
                        },
                    )))
                    .child(icon_btn(p, "evolution.outfit.dismiss", "x").on_click(cx.listener(
                        |this, _, _, _| {
                            this.ev_send("evo.dismissOutfit", json!({}));
                        },
                    ))),
            );
        }
        body
    }

    pub(super) fn ev_status(&self, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let e = &self.state["evolution"];
        let auto = self.state["autoDraw"] == true;
        let usable = self.state["imageReady"] == true;
        let budget = self.state["remaining"].as_u64().map_or_else(
            || "不设次数上限".to_owned(),
            |n| format!("近 30 天还可自动进化 {n} 次"),
        );
        let text = if !usable {
            "配置生图服务后，就能教它新动作。".to_owned()
        } else if auto {
            format!("好感升级时学新动作，也会为其他造型补画。{budget}。")
        } else {
            "好感升级时会提出新动作，确认后再画。".to_owned()
        };
        let mut body = card(p).child(
            row()
                .justify_between()
                .child(
                    col()
                        .flex_1()
                        .min_w(px(0.))
                        .gap_1()
                        .child(row().child(heading("自我进化")).child(
                            hint(p, if auto { "自动绘制" } else { "手动确认" }).text_color(if auto {
                                p.positive
                            } else {
                                p.muted
                            }),
                        ))
                        .child(hint(p, text)),
                )
                .child(
                    quiet(
                        p,
                        "evolution.preferences",
                        if usable { "进化设置" } else { "配置生图" },
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.go(if usable { "brain" } else { "settings" }, cx)
                    })),
                ),
        );
        let running = &e["running"];
        if running.is_object() {
            body = body.child(
                row().child(icon("brush", 15., p.accent)).child(
                    label(format!(
                        "正在为「{}」绘制「{}」",
                        word(&running["look"]),
                        word(&running["label"])
                    ))
                    .text_color(p.accent),
                ),
            );
        }
        if !word(&e["notice"]).is_empty() {
            body = body.child(hint(p, word(&e["notice"]).to_owned()).text_color(p.warning));
        }
        if !word(&e["error"]).is_empty() && e["opaque"].is_null() {
            body = body.child(hint(p, word(&e["error"]).to_owned()).text_color(p.red));
        }
        if e["opaque"].is_object() {
            let opaque = &e["opaque"];
            let name = word(&opaque["label"]).to_owned();
            let id = word(&opaque["id"]).to_owned();
            let mut actions = row();
            if self.ev_busy() {
                actions = actions.child(hint(p, "等待绘图完成"));
            } else {
                actions = actions
                    .child(
                        btn(p, "evolution.alpha", if usable { "抠图" } else { "配置生图" }).on_click(
                            cx.listener(move |this, _, _, cx| {
                                if !usable {
                                    this.go("settings", cx);
                                    return;
                                }
                                this.ev_confirm(
                                    format!("将「{name}」原图发送给生图服务抠图？调用一次，服务商可能收费。"),
                                    "evo.alpha",
                                    json!({"id":id}),
                                    false,
                                    cx,
                                );
                            }),
                        ),
                    )
                    .child(
                        quiet(p, "evolution.alpha.discard", "放弃原图").on_click(cx.listener(
                            |this, _, _, cx| {
                                this.ev_confirm(
                                    "放弃这张待抠图的原图？".to_owned(),
                                    "evo.discardAlpha",
                                    json!({}),
                                    false,
                                    cx,
                                );
                            },
                        )),
                    );
            }
            body = body.child(
                row()
                    .child(self.picture(word(&opaque["thumb"]), 116., 60.))
                    .child(
                        col()
                            .flex_1()
                            .min_w(px(0.))
                            .gap_1()
                            .child(label(format!(
                                "{} · {}",
                                word(&opaque["look"]),
                                word(&opaque["label"])
                            )))
                            .child(hint(p, "动作图缺少透明背景。").text_color(p.warning)),
                    )
                    .child(actions),
            );
        }
        body
    }
}
