use super::*;

fn progress(p: Palette, n: u64, total: u64) -> Div {
    let portion = (n as f32 / total.max(1) as f32).clamp(0., 1.);
    div()
        .w_full()
        .h(px(7.))
        .rounded_full()
        .overflow_hidden()
        .bg(p.line)
        .child(div().h_full().w(relative(portion)).rounded_full().bg(p.accent))
}

impl House {
    pub(super) fn hh_batch(
        &mut self,
        page: &View,
        m: &Member,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.theme;
        let b = &m.batch;
        let (caption, detail) = if let Some(ref lesson) = b.lesson {
            ("学新本领", lesson.as_str())
        } else {
            match m.stage.as_str() {
                "sketching" => ("两张小像", "画好后可以从两种模样中选一只。"),
                "growing" => ("长大后的模样", "成年形象、日常动作和学过的本领。"),
                "preparing" => ("准备初次见面", "站立、走动、吃东西、休息。"),
                _ => ("补画动作", "重新绘制缺失的动作。"),
            }
        };
        let state = page.progress_status(m);
        let dots = if b.busy {
            "·".repeat(self.frame(380, 3, window) + 1)
        } else {
            String::new()
        };
        let wait = if b.queued > 0 {
            format!("{detail} 另有 {} 个本领在排队。", b.queued)
        } else {
            detail.to_owned()
        };
        let mut group = card(p)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .flex_wrap()
                    .child(heading(caption))
                    .child(hint(p, format!("{state}{dots}   {} / {}", b.done, b.total)).text_color(p.link)),
            )
            .child(progress(p, b.done, b.total))
            .child(note(p, wait));
        if let Some(ref error) = b.error {
            group = group.child(note(p, error.clone()).text_color(p.warning));
        }
        if let Some(ref src) = b.preview {
            let image = self.picture(src, 458., 120.);
            group = group.child(
                row()
                    .w_full()
                    .justify_center()
                    .bg(p.surface.blend(p.chrome.opacity(0.35)))
                    .rounded(px(13.))
                    .p_2()
                    .child(image),
            );
        }
        let mut actions = row().flex_wrap();
        if b.interrupted {
            actions = actions.child(control(p, "recover", "检查本机图片", Tone::Primary, cx));
        } else if m.outside || !m.living {
            if b.preview.is_some() {
                actions = actions.child(control(p, "approve", "采用透明预览", Tone::Primary, cx));
            }
            if !b.busy && !b.manual {
                if !page.image_ready {
                    actions = actions.child(control(p, "config", "配置生图模型", Tone::Primary, cx));
                } else if m.images_due() > 0 {
                    let op = if b.error.is_some() { "重试" } else { "绘制" };
                    let tone = if b.preview.is_some() {
                        Tone::Plain
                    } else {
                        Tone::Primary
                    };
                    actions = actions.child(control(
                        p,
                        "start",
                        format!("{op} · {} 张", m.images_due()),
                        tone,
                        cx,
                    ));
                }
            }
            if !b.paused && (b.busy || b.manual || page.auto()) && b.error.is_none() {
                let caption = if b.busy { "画完本张后暂停" } else { "暂停" };
                actions = actions.child(control(p, "stop", caption, Tone::Plain, cx));
            }
            if b.paused && page.auto() {
                actions = actions.child(control(p, "resume", "恢复自动绘图", Tone::Plain, cx));
            }
            if m.stage == "sketching" && !b.busy {
                actions = actions.child(control(p, "defer", "先不养", Tone::Quiet, cx));
            }
            if b.lesson.is_some() && !b.busy {
                actions = actions.child(control(p, "cancel_lesson", "取消学习", Tone::Quiet, cx));
            }
        } else {
            return group;
        }
        group.child(actions)
    }

    pub(super) fn hh_care(&self, page: &View, m: &Member, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let s = &m.stats;
        let young = m.stage == "young";
        let mut interactions = row().w_full().flex_wrap();
        for (verb, caption) in [
            ("feed", "喂它"),
            ("share", "分零食"),
            ("pat", "摸一摸"),
            ("play", "玩球"),
            ("nuzzle", "蹭蹭"),
            ("hug", "抱一抱"),
            ("rest", "一起休息"),
        ] {
            let style = if m.outside { Tone::Plain } else { Tone::Disabled };
            interactions = interactions.child(control(p, verb, caption, style, cx));
        }
        let mut stats = row().w_full().gap_0().py(px(13.)).rounded(px(14.)).bg(p.bg);
        for (caption, n, target) in [
            ("吃饭", s.meals, 2u64),
            ("玩耍", s.games, 1),
            ("休息", s.rests, 1),
        ] {
            let count = row()
                .gap_1()
                .child(heading(n.to_string()).text_size(px(19.)).line_height(px(28.5)))
                .when(young, |r| {
                    r.child(hint(p, format!("/ {target}")).text_size(px(12.)))
                });
            stats = stats.child(
                col()
                    .flex_1()
                    .items_center()
                    .when(caption != "吃饭", |d| d.border_l_1().border_color(p.line))
                    .child(count)
                    .child(note(p, caption)),
            );
        }
        let mut group = card(p)
            .child(heading(format!("和{}互动", m.name())).truncate())
            .child(interactions)
            .child(stats);
        if young {
            group = group
                .child(hint(
                    p,
                    "一起出场满 3 小时，吃过 2 顿饭、玩过 1 次、休息过 1 次就能长大。",
                ))
                .child(
                    row()
                        .w_full()
                        .gap_3()
                        .child(div().flex_1().child(progress(p, m.elapsed, s.growth)))
                        .child(
                            hint(p, format!("{} / {}", duration(m.elapsed), duration(s.growth)))
                                .flex_shrink_0(),
                        ),
                );
        } else {
            group = group.child(note(
                p,
                format!("和{}一起生活了 {}", page.name, duration(m.active)),
            ));
        }
        if s.can_grow {
            group = group.child(row().child(control(
                p,
                "grow",
                format!("绘制成年形象 · {} 张", m.growth_images()),
                Tone::Primary,
                cx,
            )));
        }
        if page.household.members.iter().filter(|m| m.living).count() > 1 {
            let can_play = if page.outside() > 1 {
                Tone::Quiet
            } else {
                Tone::Disabled
            };
            group = group.child(sep(p)).child(
                row()
                    .w_full()
                    .flex_wrap()
                    .child(control(p, "all", "都叫出来", Tone::Plain, cx))
                    .child(control(p, "only", "只叫它出来", Tone::Plain, cx))
                    .child(control(p, "none", "都回窝", Tone::Plain, cx))
                    .child(control(p, "play_all", "大家一起玩球", can_play, cx)),
            );
        }
        if s.damaged && m.batch.total == 0 {
            group = group.child(
                row()
                    .w_full()
                    .justify_between()
                    .child(hint(p, "部分动作暂时无法显示。").text_color(p.warning))
                    .child(control(p, "check", "检查本机图片", Tone::Plain, cx)),
            );
        }
        group
    }

    pub(super) fn hh_tricks(&self, page: &View, m: &Member, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let tone = if m.can_teach() {
            Tone::Quiet
        } else {
            Tone::Disabled
        };
        let mut group = card(p).child(
            row()
                .w_full()
                .justify_between()
                .child(heading("小本领"))
                .child(control(p, "teach", "＋ 教新本领", tone, cx)),
        );
        if m.tricks.is_empty() {
            group = group.child(note(p, "可以教它抬爪、转圈，或者为它设计专属动作。"));
        } else {
            let mut actions = row().w_full().flex_wrap();
            for t in &m.tricks {
                let trick = t.trick.clone();
                let item = btn(p, format!("household.trick.{trick}"), t.drawing.clone())
                    .max_w(px(250.))
                    .truncate();
                actions = if m.outside {
                    actions.child(item.on_click(cx.listener(move |this, _, _, cx| {
                        this.hh_request("trick", json!({"trick":trick}), cx)
                    })))
                } else {
                    actions.child(item.tab_stop(false).opacity(0.45))
                };
            }
            group = group.child(actions);
        }
        let mut pair = row().w_full().flex_wrap();
        let mut any = false;
        for r in page
            .routines
            .iter()
            .filter(|r| r.enabled && r.needs_companion && !(r.bundled && r.id.starts_with("family.")))
        {
            any = true;
            let id = r.id.clone();
            let item = btn(p, format!("household.routine.{id}"), r.label.clone())
                .max_w(px(240.))
                .truncate();
            pair = if m.outside && (r.id != "family.play_all" || page.outside() > 1) {
                pair.child(item.on_click(
                    cx.listener(move |this, _, _, cx| this.hh_request("routine", json!({"id":id}), cx)),
                ))
            } else {
                pair.child(item.tab_stop(false).opacity(0.45))
            };
        }
        if any {
            group = group.child(sep(p)).child(heading("搭档玩法")).child(pair);
        }
        group
    }
}
