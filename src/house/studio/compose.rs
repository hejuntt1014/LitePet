//! Draft selector, source, portrait options and optional personality details.
use super::*;

fn quantity_icon(n: usize, color: Hsla) -> impl IntoElement {
    gpui::canvas(
        |_, _, _| (),
        move |bounds, _, w, _| {
            let size = f32::from(bounds.size.width) / 24.;
            let pt = |x: f32, y: f32| bounds.origin + point(px(x * size), px(y * size));
            let mut path = gpui::PathBuilder::stroke(px(1.75 * size));
            let rect = |path: &mut gpui::PathBuilder, x: f32, y: f32, a: f32, b: f32, r: f32| {
                path.move_to(pt(x + r, y));
                path.line_to(pt(x + a - r, y));
                path.curve_to(pt(x + a, y + r), pt(x + a, y));
                path.line_to(pt(x + a, y + b - r));
                path.curve_to(pt(x + a - r, y + b), pt(x + a, y + b));
                path.line_to(pt(x + r, y + b));
                path.curve_to(pt(x, y + b - r), pt(x, y + b));
                path.line_to(pt(x, y + r));
                path.curve_to(pt(x + r, y), pt(x, y));
                path.close();
            };
            match n {
                1 => {
                    rect(&mut path, 5., 3.5, 14., 17., 2.5);
                    path.move_to(pt(9.6, 11.));
                    path.arc_to(
                        point(px(2.4 * size), px(2.4 * size)),
                        px(0.),
                        false,
                        true,
                        pt(14.4, 11.),
                    );
                    path.arc_to(
                        point(px(2.4 * size), px(2.4 * size)),
                        px(0.),
                        false,
                        true,
                        pt(9.6, 11.),
                    );
                    path.close();
                    path.move_to(pt(8.5, 17.));
                    path.curve_to(pt(15.5, 17.), pt(12., 13.));
                }
                2 => {
                    rect(&mut path, 7.5, 5., 13., 16., 2.5);
                    path.move_to(pt(5., 17.));
                    path.curve_to(pt(3., 14.5), pt(3., 17.));
                    path.line_to(pt(3., 4.5));
                    path.curve_to(pt(6., 2.), pt(3., 2.));
                    path.line_to(pt(15., 2.));
                }
                3 => {
                    rect(&mut path, 9.5, 6., 11., 15., 2.);
                    path.move_to(pt(7., 18.));
                    path.line_to(pt(5.5, 6.));
                    path.curve_to(pt(8., 3.), pt(5., 3.));
                    path.line_to(pt(14., 2.5));
                    path.move_to(pt(3.5, 16.));
                    path.line_to(pt(1.8, 6.));
                }
                _ => {
                    for y in [2.8, 13.7] {
                        for x in [2.8, 13.7] {
                            rect(&mut path, x, y, 7.5, 7.5, 1.6)
                        }
                    }
                }
            }
            if let Ok(shape) = path.build() {
                w.paint_path(shape, color);
            }
        },
    )
    .size(px(16.))
    .flex_shrink_0()
}

impl House {
    pub(super) fn studio_header(&mut self, d: &Value, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let heading = if d["outfit"] == true {
            format!("给{}换装", short(text(&d["owner"]), 12))
        } else {
            "创建宠物".into()
        };
        let width = self.content_width(window);
        let mut head = row().w_full().gap(px(7.)).child(
            title(heading)
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(px(22.))
                .flex_1()
                .truncate(),
        );
        if !self.studio.locked() {
            let history = list(&d["drafts"]);
            if !history.is_empty() {
                let active = d["id"].as_i64().unwrap_or(0);
                let mut choices = vec![("0".to_owned(), format!("我的草稿 · {}", history.len()))];
                for entry in history {
                    let Some(id) = entry["id"].as_i64() else { continue };
                    let owner = text(&entry["owner"]);
                    let name = if id == active {
                        self.studio.form.title(d)
                    } else if owner.is_empty() {
                        text(&entry["name"]).to_owned()
                    } else {
                        format!("{owner} · {}", text(&entry["name"]))
                    };
                    choices.push((id.to_string(), short(&name, 21)));
                }
                let picker = self.select(
                    "studio.history",
                    &active.to_string(),
                    choices,
                    window,
                    cx,
                    move |this, value, _, cx| {
                        if let Ok(target) = value.parse::<i64>()
                            && target != active
                        {
                            this.studio_submit("studio.open", json!({"target":target}), cx);
                        }
                    },
                );
                head = head.child(div().w(px((width * 0.32).min(236.))).child(picker));
            }
            if !self.studio.form.fresh(d) {
                head = head.child(
                    btn(p, "studio-new", "")
                        .gap_0()
                        .aria_label("新建")
                        .child(row().gap(px(5.)).child(icon("plus", 14., p.ink)).child("新建"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.studio_shortcut(window, cx);
                        })),
                );
            }
            if d["id"] != 0 {
                head = head.child(
                    icon_btn(p, "studio-delete", "trash")
                        .aria_label("删除草稿")
                        .on_click(cx.listener(|this, _, _, cx| {
                            let rev = this.studio.revision();
                            let name = this.studio.form.title(&this.studio.draft);
                            this.confirm(
                                format!("删除草稿「{name}」和其中的所有外观、动作吗？已领养的宠物不受影响。"),
                                cx,
                                move |this, _, cx| {
                                    if this.studio.revision() == rev {
                                        this.studio_submit("studio.delete", json!({"confirm":true}), cx)
                                    }
                                },
                            );
                        })),
                );
            }
        }
        let step = if has_rows(d) {
            2
        } else if has_looks(d) {
            1
        } else {
            0
        };
        let mut route = row().w_full().gap_0().min_h(px(25.)).when(p.scene, |s| {
            s.px(px(12.))
                .py(px(8.))
                .rounded(px(9.))
                .border_1()
                .border_color(p.soft_line())
                .bg(p.surface.opacity(0.87))
        });
        for (i, name) in ["构思外观", "挑选立绘", "孵化动作"].iter().enumerate() {
            let active = i == step;
            if i > 0 {
                route = route.child(div().w(px((width * 0.03).clamp(10., 25.))).flex_shrink_0());
                if width > 620. {
                    route = route.child(
                        div()
                            .w(px((width * 0.045).clamp(12., 38.)))
                            .h(px(1.))
                            .mr(px(width * 0.015 + 7.))
                            .bg(p.line)
                            .flex_shrink_0(),
                    );
                }
            }
            let badge = div()
                .size(px(23.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(px(17.))
                .bg(if active {
                    p.link
                } else if i < step {
                    p.surface.blend(p.selection.opacity(0.66))
                } else {
                    p.surface
                })
                .text_color(if active { p.on_link() } else { p.muted })
                .when(i > step, |s| s.border_1().border_color(p.line))
                .when_else(
                    i < step,
                    |n| n.child(icon("check", 14., p.link)),
                    |n| n.child((i + 1).to_string()),
                );
            route = route.child(
                row().gap(px(7.)).flex_shrink_0().child(badge).child(
                    label(*name)
                        .text_color(if active { p.link } else { p.muted })
                        .when(active, |s| s.font_weight(FontWeight::SEMIBOLD)),
                ),
            );
        }
        let model = text(&self.state["prefs"]["image"]["model"]);
        let service = if self.state["imageReady"] != true {
            "配置生图服务".into()
        } else if model.is_empty() {
            "生图设置".into()
        } else {
            model.to_owned()
        };
        route = route.child(div().flex_1()).child(
            quiet(p, "studio-settings", "")
                .aria_label("生图设置")
                .gap_0()
                .min_h(px(25.))
                .p(px(2.))
                .child(
                    row()
                        .gap(px(5.))
                        .child(icon("settings", 17., p.link))
                        .child(label(service).max_w(px((width * 0.30).min(260.))).truncate()),
                )
                .on_click(cx.listener(|this, _, _, cx| this.studio_settings(cx))),
        );
        col().gap(px(16.)).child(head).child(route)
    }

    fn studio_source_file(
        &mut self,
        file: Option<std::path::PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.studio.locked() || self.studio.draft["outfit"] == true {
            return;
        }
        let origin = self.studio.revision();
        let accept = move |this: &mut House, data: String, _: &mut Window, cx: &mut Context<House>| {
            if this.page == "studio" && !data.is_empty() && this.studio.revision() == origin {
                this.studio_submit("studio.source", json!({"data":data}), cx);
            }
        };
        if let Some(path) = file {
            self.pick_path(path, "image", window, cx, accept)
        } else {
            self.pick_file("image", window, cx, accept)
        }
    }

    fn studio_reference(&self, d: &Value, width: f32, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let src = text(&d["source"]);
        let outfit = d["outfit"] == true;
        let editable = !outfit && !self.studio.locked();
        let content = if src.is_empty() {
            col()
                .items_center()
                .gap(px(5.))
                .child(div().mb(px(6.)).child(icon("image", 35., p.accent)))
                .child(
                    label("添加参考图")
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.accent),
                )
                .child(studio_note(p, "PNG · JPG · WebP"))
        } else {
            let caption = if outfit {
                short(text(&d["owner"]), 14)
            } else {
                "更换参考图".into()
            };
            col()
                .items_center()
                .gap(px(5.))
                .child(self.picture(src, width - 22., 112.))
                .child(
                    label(caption)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.accent),
                )
        };
        let tile = div()
            .id("studio-photo")
            .flex()
            .flex_1()
            .size_full()
            .items_center()
            .justify_center()
            .rounded(px(16.))
            .bg(studio_soft(p))
            .border_1()
            .border_color(if outfit {
                Hsla::transparent_black()
            } else {
                p.accent.opacity(0.52)
            })
            .when(!outfit, |s| s.border_dashed())
            .when(editable, |s| {
                s.cursor_pointer()
                    .focusable()
                    .tab_stop(true)
                    .aria_label("选择参考图")
                    .hover(|h| h.bg(p.selection).border_color(p.link))
                    .drag_over::<gpui::ExternalPaths>(move |s, _, _, _| {
                        s.bg(p.selection).border_color(p.link)
                    })
                    .on_click(cx.listener(|this, _, window, cx| this.studio_source_file(None, window, cx)))
                    .on_drop::<gpui::ExternalPaths>(cx.listener(
                        |this, paths: &gpui::ExternalPaths, window, cx| {
                            if let [path] = paths.paths() {
                                this.studio_source_file(Some(path.clone()), window, cx);
                            } else {
                                this.toast("请一次拖入一张参考图", cx)
                            }
                            cx.stop_propagation();
                        },
                    ))
            })
            .child(content);
        div()
            .relative()
            .flex()
            .w(px(width))
            .min_h(px(166.))
            .flex_shrink_0()
            .child(tile)
            .when(editable && !src.is_empty(), |s| {
                s.child(
                    div().absolute().top(px(8.)).right(px(8.)).child(
                        icon_btn(p, "studio-remove-source", "x")
                            .rounded_full()
                            .aria_label("移除参考图")
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.studio_submit("studio.clear", json!({}), cx);
                            })),
                    ),
                )
            })
    }

    pub(super) fn studio_text(
        &mut self,
        key: &str,
        current: &str,
        placeholder: &str,
        rows: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if !self.studio.can_edit() {
            let value = if current.is_empty() {
                "—".into()
            } else {
                short(current, if rows > 1 { 124 } else { 40 })
            };
            return div()
                .w_full()
                .min_h(px(30.))
                .rounded(px(6.))
                .px_2()
                .py_1()
                .bg(self.theme.field)
                .child(hint(self.theme, value))
                .into_any_element();
        }
        if rows > 1 {
            self.area(key, current, placeholder, rows, window, cx)
        } else {
            self.field(key, current, placeholder, window, cx)
        }
    }

    pub(super) fn studio_profile(&mut self, d: &Value, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let outfit = d["outfit"] == true;
        let persona = self.studio.form.persona.clone();
        let (name, placeholder) = if outfit {
            ("造型名称", "如，雨天散步")
        } else {
            ("名字", "给它起个名字")
        };
        let field_name = |name| label(name).font_weight(FontWeight::SEMIBOLD).line_height(px(20.));
        let mut fields = row().w_full().items_start().gap(px(12.)).child(
            col()
                .gap(px(6.))
                .flex_1()
                .child(field_name(name))
                .child(self.studio_text("studio.name", text(&persona["name"]), placeholder, 1, window, cx)),
        );
        if outfit {
            return fields;
        }
        let mood = text(&persona["personality"]);
        let mood_picker = if self.studio.can_edit() {
            self.select(
                "studio.personality",
                mood,
                MOODS.map(|(a, b)| (a.into(), b.into())).to_vec(),
                window,
                cx,
                |this, value, _, cx| {
                    if this.studio.can_edit() && this.studio.form.persona["personality"] != value {
                        this.studio.form.persona["personality"] = value.into();
                        this.studio_changed(cx);
                    }
                },
            )
        } else {
            let name = MOODS.iter().find(|(k, _)| *k == mood).map_or("元气", |v| v.1);
            div().h(px(30.)).p_1().child(hint(p, name)).into_any_element()
        };
        fields = fields.child(
            col()
                .gap(px(6.))
                .w(relative(0.365))
                .child(field_name("性格"))
                .child(mood_picker),
        );
        let more = self.studio.more;
        let mut panel = col().gap(px(10.)).child(fields).child(
            row().child(
                quiet(p, "studio-more", "")
                    .gap_0()
                    .min_h(px(20.))
                    .p_0()
                    .border_0()
                    .aria_label("称呼、口头禅和其他设定")
                    .child(
                        row()
                            .gap(px(5.))
                            .text_color(p.muted)
                            .line_height(px(20.))
                            .child(if more { "▾" } else { "▸" })
                            .child("称呼、口头禅和其他设定"),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.studio.more = !this.studio.more;
                        cx.notify();
                    })),
            ),
        );
        if more {
            let mut extra = row().w_full().items_start().gap(px(12.));
            for (id, name, placeholder) in [
                ("call_user", "怎么称呼你", "主人"),
                ("catchphrase", "口头禅", "可选"),
            ] {
                extra = extra.child(
                    col()
                        .when_else(id == "call_user", |s| s.flex_1(), |s| s.w(relative(0.365)))
                        .gap(px(6.))
                        .child(field_name(name))
                        .child(self.studio_text(
                            &format!("studio.{id}"),
                            text(&persona[id]),
                            placeholder,
                            1,
                            window,
                            cx,
                        )),
                );
            }
            panel = panel
                .child(extra)
                .child(
                    col()
                        .gap(px(6.))
                        .child(field_name("喜好和故事"))
                        .child(self.studio_text(
                            "studio.notes",
                            text(&persona["notes"]),
                            "喜欢什么、有哪些小习惯…",
                            2,
                            window,
                            cx,
                        )),
                );
        }
        panel
    }

    pub(super) fn studio_save_button(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.studio.pending.as_ref().is_some_and(|r| r.manual) {
            return hint(self.theme, "正在保存…").into_any_element();
        }
        btn(self.theme, "studio-save", "保存草稿")
            .on_click(
                cx.listener(|this, _, _, cx| this.studio_submit("studio.save", json!({"manual":true}), cx)),
            )
            .into_any_element()
    }

    pub(super) fn studio_composer(&mut self, d: &Value, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let outfit = d["outfit"] == true;
        let (topic, sample) = if outfit {
            ("想让它穿什么？", "浅黄色雨衣，红色的小雨靴，帽子上有两片小叶子")
        } else {
            (
                "想养一只什么样的宠物？",
                "一只戴着橙色耳机的小水獭，圆圆的眼睛，抱着一颗橡果…",
            )
        };
        let prompt = self.studio.form.prompt.clone();
        let width = self.content_width(window);
        let input = self.studio_text("studio.prompt", &prompt, sample, 5, window, cx);
        let mut panel = studio_card(p).child(
            row()
                .w_full()
                .items_stretch()
                .gap(px(14.))
                .child(
                    col()
                        .flex_1()
                        .gap(px(10.))
                        .child(studio_strong(topic))
                        .child(input),
                )
                .child(self.studio_reference(d, ((width - 32.) * 0.27).max(155.), cx)),
        );
        if !outfit {
            panel = panel.child(self.studio_styles(window, cx));
        }
        panel = panel.child(self.studio_profile(d, window, cx));
        let mut buttons = row()
            .gap(px(2.))
            .p(px(3.))
            .border_1()
            .border_color(p.soft_line())
            .rounded(px(8.))
            .bg(p.surface.blend(p.chrome.opacity(0.35)));
        buttons = self.liquid_tabs(
            buttons,
            "variations",
            self.studio.form.count.saturating_sub(1),
            cx,
        );
        let narrow = width <= 620.;
        for n in 1..=4 {
            let selected = self.studio.form.count == n;
            let color = if selected { p.link } else { p.muted };
            buttons = buttons.child(
                control(p, format!("studio-count-{n}"))
                    .role(gpui::Role::Tab)
                    .aria_selected(selected)
                    .p_0()
                    .gap_0()
                    .rounded(px(5.))
                    .w(px(if narrow {
                        62.
                    } else if width <= 710. {
                        58.
                    } else {
                        66.
                    }))
                    .h(px(29.))
                    .aria_label(format!("{n} 张"))
                    .child(
                        row()
                            .gap(px(if width <= 710. { 4. } else { 6. }))
                            .text_size(px(12.))
                            .line_height(px(17.))
                            .text_color(color)
                            .child(quantity_icon(n, color))
                            .child(format!("{n} 张")),
                    )
                    .when_else(
                        selected,
                        |b| b.font_weight(FontWeight::SEMIBOLD),
                        |b| b.hover(|s| s.bg(p.selection)).active(|s| s.bg(p.selection)),
                    )
                    .when(self.studio.can_edit(), |b| {
                        b.on_click(cx.listener(move |this, _, _, cx| {
                            if this.studio.form.count != n && this.studio.can_edit() {
                                this.studio.form.count = n;
                                this.studio_changed(cx);
                            }
                        }))
                    }),
            );
        }
        let count = row()
            .gap(px(11.))
            .when(narrow, |s| s.w_full().justify_between())
            .child(label("外观数量").font_weight(FontWeight::SEMIBOLD))
            .child(buttons);
        let mut actions = row()
            .w_full()
            .flex_wrap()
            .justify_between()
            .gap(px(10.))
            .border_t_1()
            .border_color(p.line)
            .pt(px(16.))
            .child(count);
        if !self.studio.locked() {
            let generate = if self.state["imageReady"] == true {
                format!("生成外观 · {} 次", self.studio.form.count)
            } else {
                "配置生图服务".to_owned()
            };
            actions = actions.child(
                row()
                    .gap(px(12.))
                    .when(narrow, |s| s.w_full().justify_end())
                    .child(self.studio_save_button(cx))
                    .child(
                        studio_cta(p, "studio-generate", "wand", generate)
                            .font_weight(FontWeight::SEMIBOLD)
                            .on_click(cx.listener(|this, _, _, cx| this.studio_generate(cx))),
                    ),
            );
        } else if self.studio.pending.as_ref().is_some_and(|r| r.manual) {
            actions = actions.child(self.studio_save_button(cx));
        }
        panel = panel.child(actions);
        if !outfit && !text(&d["source"]).is_empty() && !self.studio.locked() {
            panel = panel.child(
                row().child(
                    quiet(p, "studio-direct", "")
                        .aria_label("直接使用透明立绘，无需生成外观")
                        .gap_0()
                        .min_h(px(25.))
                        .p(px(2.))
                        .text_size(px(13.))
                        .child(
                            row()
                                .gap(px(5.))
                                .child(icon("arrow", 17., p.link))
                                .child("直接使用透明立绘，无需生成外观"),
                        )
                        .on_click(
                            cx.listener(|this, _, _, cx| this.studio_submit("studio.direct", json!({}), cx)),
                        ),
                ),
            );
        }
        panel.child(
            studio_note(
                p,
                if outfit {
                    "造型描述和原立绘会发送给生图服务。每个外观调用一次，服务商可能收费。"
                } else {
                    "描述和所选参考图会发送给生图服务。每个外观调用一次，服务商可能收费。"
                },
            )
            .mt(px(-7.)),
        )
    }
}
