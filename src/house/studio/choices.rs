//! Select an appearance, retry a single image, or hatch just the missing rows.
use super::*;

impl House {
    pub(super) fn studio_choices(
        &mut self,
        d: &Value,
        chosen: bool,
        motion: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.theme;
        let style = if d["outfit"] == true {
            "保留原画风"
        } else {
            STYLES
                .iter()
                .find(|s| s.0 == self.studio.form.style)
                .map_or("随描述", |s| s.1)
        };
        let variant = selected(d);
        let candidates = list(&d["candidates"]);
        let mut section = col().gap(px(10.));
        if motion {
            let caption = match self.studio.form.name() {
                "" if d["outfit"] == true => "为造型命名",
                "" => "给它起个名字",
                name => name,
            };
            section = section.child(
                row()
                    .w_full()
                    .gap(px(11.))
                    .child(self.picture(text(&d["candidates"][variant]["image"]), 42., 45.))
                    .child(studio_strong(short(caption, 16)).truncate())
                    .child(studio_note(p, format!("外观 {} · {style}", variant + 1)).flex_shrink_0())
                    .child(div().flex_1())
                    .child(
                        quiet(
                            p,
                            "studio-expand",
                            if self.studio.expanded {
                                "收起外观"
                            } else {
                                "编辑外观与名字"
                            },
                        )
                        .gap(px(3.))
                        .p_0()
                        .text_color(p.accent)
                        .text_size(px(13.))
                        .child(icon(
                            if self.studio.expanded { "down" } else { "chevron" },
                            17.,
                            p.accent,
                        ))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.studio.expanded = !this.studio.expanded;
                            cx.notify()
                        })),
                    ),
            );
            if !self.studio.expanded {
                return section;
            }
        }
        let prompt = if text(&d["prompt"]).is_empty() {
            "来自参考图"
        } else {
            text(&d["prompt"])
        };
        let mut box_view =
            studio_card(p).child(
                row()
                    .w_full()
                    .gap(px(11.))
                    .child(studio_strong(style).flex_shrink_0())
                    .child(label(prompt.to_owned()).text_color(p.muted).flex_1().truncate())
                    .when(!self.studio.locked(), |r| {
                        r.child(
                            quiet(p, "studio-fork", "")
                                .aria_label("另起一稿")
                                .gap_0()
                                .min_h(px(25.))
                                .p(px(2.))
                                .text_size(px(13.))
                                .child(
                                    row()
                                        .gap(px(5.))
                                        .child(icon("edit", 17., p.link))
                                        .child("另起一稿"),
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.studio_submit("studio.fork", json!({}), cx)
                                })),
                        )
                    }),
            );
        let width = self.content_width(window);
        let inner = width - 32.;
        let narrow = width <= 620.;
        let count = candidates.len().clamp(1, 4);
        let cols = if narrow && (count == 4 || (motion && count > 1)) {
            2
        } else {
            count
        };
        let single = count == 1 && chosen && !motion;
        let gallery_width = if single { (inner * 0.33).max(190.) } else { inner };
        let image_width = if motion {
            62.
        } else {
            (gallery_width - 12. * (cols - 1) as f32) / cols as f32 - 12.
        };
        let image_height = if motion {
            62.
        } else {
            (width * 0.24).clamp(128., 195.)
        };
        let mut gallery = div().grid().grid_cols(cols as u16).w_full().gap(px(12.));
        for (i, c) in candidates.iter().enumerate() {
            let active = chosen && i == variant;
            let ready = c["ready"] == true;
            let src = if ready {
                text(&c["image"])
            } else {
                text(&c["rejected"])
            };
            let drawing = d["job"]["key"] == "portrait" && d["job"]["variant"].as_u64() == Some(i as u64);
            let caption = format!("外观 {}", i + 1);
            let image = div()
                .relative()
                .flex()
                .w_full()
                .when(motion, |s| s.w(px(62.)).flex_shrink_0())
                .h(px(image_height))
                .items_center()
                .justify_center()
                .rounded(px(10.))
                .overflow_hidden()
                .bg(rgb(0xfaf9fc))
                .child(review::transparency_grid(window, 10.))
                .when_else(
                    !src.is_empty(),
                    |box_| box_.child(self.picture(src, image_width, image_height)),
                    |box_| {
                        box_.child(
                            label(if drawing {
                                "绘制中"
                            } else if c.is_object() {
                                "未完成"
                            } else {
                                "待生成"
                            })
                            .text_color(rgb(0x6b6579)),
                        )
                    },
                );
            let pick = col()
                .id(SharedString::from(format!("studio-pick-{i}")))
                .role(gpui::Role::RadioButton)
                .aria_label(caption.clone())
                .aria_toggled(active.into())
                .rounded(px(15.))
                .border_1()
                .border_color(if active { p.accent } else { p.line })
                .bg(if active { studio_soft(p) } else { p.surface })
                .p(px(5.))
                .gap_0()
                .when(active, |s| s.shadow(selection_ring(p.accent)))
                .when(motion, |s| s.flex_row().items_center().gap(px(6.)))
                .when(ready && !self.studio.locked(), |s| {
                    s.cursor_pointer()
                        .focusable()
                        .tab_stop(true)
                        .hover(|s| s.border_color(p.accent))
                        .focus_visible(|s| s.border_color(p.link))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if i != selected(&this.studio.draft) {
                                this.studio_submit("studio.select", json!({"variant":i}), cx);
                            }
                        }))
                })
                .child(image)
                .child(
                    row()
                        .w_full()
                        .gap(px(6.))
                        .px(px(6.))
                        .pt(px(9.))
                        .pb(px(4.))
                        .when(motion, |s| s.flex_1().flex_wrap().p(px(6.)))
                        .justify_between()
                        .child(
                            label(caption)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if active { p.accent } else { p.ink }),
                        )
                        .when(active, |r| r.child(icon("check", 17., p.accent))),
                );
            let mut tile = col().gap(px(8.)).child(pick);
            if !text(&c["error"]).is_empty() {
                tile = tile.child(studio_note(p, text(&c["error"]).to_owned()).text_color(p.warning));
                if !self.studio.locked() {
                    tile = tile.child(self.studio_repairs("portrait", "外观", i, c, cx));
                }
            }
            gallery = gallery.child(tile);
        }
        if single {
            let mut profile = col()
                .gap(px(12.))
                .flex_1()
                .child(self.studio_profile(d, window, cx));
            if self.studio.can_edit() {
                profile = profile.child(row().justify_end().child(self.studio_save_button(cx)));
            }
            box_view = box_view.child(
                row()
                    .w_full()
                    .gap(px(22.))
                    .child(div().w(px(gallery_width)).flex_shrink_0().child(gallery))
                    .child(profile),
            );
        } else {
            box_view = box_view.child(gallery);
            if chosen {
                let mut profile = row()
                    .w_full()
                    .items_start()
                    .gap(px(12.))
                    .border_t_1()
                    .border_color(p.line)
                    .pt(px(16.))
                    .child(self.studio_profile(d, window, cx).flex_1());
                if self.studio.can_edit() {
                    profile = profile.child(div().mt(px(26.)).child(self.studio_save_button(cx)));
                }
                box_view = box_view.child(profile);
            }
        }
        let remaining = self.studio.form.preview_calls(d);
        if remaining > 0 && !self.studio.locked() && (remaining > 1 || candidates.iter().any(Value::is_null))
        {
            let caption = format!("继续生成外观 · {remaining} 次");
            box_view = box_view.child(
                btn(p, "studio-resume", "")
                    .aria_label(caption.clone())
                    .gap_0()
                    .child(
                        row()
                            .gap(px(5.))
                            .child(icon("refresh", 14., p.ink))
                            .child(caption),
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.studio_generate(cx))),
            );
        }
        section.child(box_view)
    }

    pub(super) fn studio_gaze(&self, d: &Value, cx: &mut Context<Self>) -> Div {
        let look = d["look"] == true;
        row()
            .gap(px(9.))
            .child(
                toggle(self.theme, "studio-look", look)
                    .aria_label("16 方向环顾")
                    .when(!self.studio.locked(), |s| {
                        s.on_click(cx.listener(move |this, _, _, cx| {
                            this.studio_submit("studio.save", json!({"look":!look}), cx)
                        }))
                    }),
            )
            .child(label("16 方向环顾"))
    }

    pub(super) fn studio_hatch(&self, d: &Value, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let total = list(&d["rows"]).len();
        let missing = missing_rows(d);
        let action = if total == missing {
            "开始孵化"
        } else {
            "继续孵化"
        };
        let button = if self.state["imageReady"] == true {
            format!("{action} · {missing} 次")
        } else {
            "配置生图服务".into()
        };
        let partial = if total == missing {
            "只用立绘"
        } else {
            "只用已完成的动作"
        };
        let install = if d["outfit"] == true {
            "保存造型"
        } else {
            "领养"
        };
        let look = d["look"] == true;
        studio_card(p)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .child(
                        col()
                            .flex_1()
                            .child(
                                studio_strong(if look {
                                    "11 组动作 · 73 帧"
                                } else {
                                    "9 组动作 · 57 帧"
                                })
                                .mb(px(4.)),
                            )
                            .child(studio_note(
                                p,
                                "待机、左右跑、打招呼、跳跃、失落、等待、思考和检查",
                            )),
                    )
                    .child(self.studio_gaze(d, cx)),
            )
            .child(
                row()
                    .w_full()
                    .border_t_1()
                    .border_color(p.line)
                    .pt(px(16.))
                    .justify_between()
                    .child(
                        quiet(p, "studio-partial", format!("{partial}{install}"))
                            .text_size(px(13.))
                            .p(px(2.))
                            .on_click(cx.listener(|this, _, w, cx| this.studio_adopt(true, w, cx))),
                    )
                    .child(
                        studio_cta(p, "studio-hatch", "sparkles", button).on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.studio_submit("studio.hatch", json!({"look":look,"calls":missing}), cx)
                            },
                        )),
                    ),
            )
            .child(
                studio_note(
                    p,
                    "每组动作会把所选立绘发给生图服务一次，可能产生费用。失败时自动暂停。",
                )
                .mt(px(-7.)),
            )
    }

    pub(super) fn studio_repairs(
        &self,
        key: &str,
        name: &str,
        index: usize,
        status: &Value,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut group = row().flex_wrap().gap(px(7.));
        for (action, caption) in [("studio.alpha", "去背景 · 1 次"), ("studio.retry", "重画 · 1 次")]
        {
            if action == "studio.alpha" && status["opaque"] != true {
                continue;
            }
            let key = key.to_owned();
            let name = name.to_owned();
            let replace = status["ready"] == true;
            let revision = self.studio.revision();
            group = group.child(
                btn(self.theme, format!("{action}-{key}-{index}"), "")
                    .aria_label(caption)
                    .gap_0()
                    .child(
                        row()
                            .gap(px(5.))
                            .when(action == "studio.retry", |s| {
                                s.child(icon("refresh", 14., self.theme.ink))
                            })
                            .child(caption),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.studio.locked() || this.studio.revision() != revision {
                            return;
                        }
                        if this.state["imageReady"] != true {
                            return this.studio_settings(cx);
                        }
                        let correction = this.studio.form.fixes.get(&key).cloned().unwrap_or_default();
                        let values = json!({"key":key,"variant":index,"correction":correction,"calls":1});
                        if replace {
                            this.confirm(
                                format!(
                                    "重新绘制「{name}」会调用一次生图服务。成功后将替换现有动作，继续吗？"
                                ),
                                cx,
                                move |this, _, cx| {
                                    if this.studio.revision() == revision {
                                        this.studio_submit(action, values.clone(), cx)
                                    }
                                },
                            );
                        } else {
                            this.studio_submit(action, values, cx)
                        }
                    })),
            );
        }
        group
    }
}
