//! Playback uses the registered rows sent for adoption. The two look rows
//! are one clockwise sweep for viewing, and independent jobs for repairs.
use super::*;

pub(super) struct Playback {
    track: String,
    speed: usize,
    playing: bool,
    position: usize,
    offset: usize,
    resync: bool,
    tint: usize,
}
impl Default for Playback {
    fn default() -> Self {
        Self {
            track: String::new(),
            speed: 7,
            playing: true,
            position: 0,
            offset: 0,
            resync: true,
            tint: 0,
        }
    }
}
impl Playback {
    pub(super) fn select(&mut self, key: String, first: usize) {
        if self.track != key {
            self.track = key;
            self.position = first;
            self.playing = true;
            self.resync = true;
        }
    }
    pub(super) fn tick(&mut self, tick: usize, count: usize) -> usize {
        if self.playing {
            if self.resync {
                self.offset = (self.position + count - tick % count) % count;
                self.resync = false;
            }
            self.position = (tick + self.offset) % count;
        }
        self.position
    }
    pub(super) fn seek(&mut self, index: usize) {
        self.playing = false;
        self.position = index;
        self.resync = true;
    }
    pub(super) fn toggle(&mut self) {
        self.playing = !self.playing;
        self.resync = true;
    }
}

struct ClipView<'a> {
    key: &'a str,
    name: &'a str,
    parts: Vec<&'a str>,
    width: usize,
}

impl<'a> ClipView<'a> {
    fn read(d: &'a Value, focus: &'a Value) -> Option<Self> {
        let key = text(&focus["key"]);
        let source = text(&d["strip"]);
        let width = focus["frames"].as_u64()? as usize;
        if focus["result"]["ready"] != true || source.is_empty() || !(1..=8).contains(&width) {
            return None;
        }
        let other = text(&d["otherLook"]);
        let parts = match key {
            "look_a" if !other.is_empty() => vec![source, other],
            "look_b" if !other.is_empty() => vec![other, source],
            _ => vec![source],
        };
        Some(Self {
            key,
            name: text(&focus["label"]),
            parts,
            width,
        })
    }
    fn count(&self) -> usize {
        self.parts.len() * self.width
    }
    fn start(&self) -> usize {
        if self.parts.len() == 2 && self.key == "look_b" {
            self.width
        } else {
            0
        }
    }
    fn caption(&self, index: usize) -> String {
        let name = if self.key.starts_with("look_") {
            let offset = if self.parts.len() == 1 && self.key == "look_b" {
                8
            } else {
                0
            };
            format!("环顾 {}°", (index + offset) as f32 * 22.5)
        } else {
            self.name.to_string()
        };
        format!("{name} · {}/{}", index + 1, self.count())
    }
}

pub(super) fn transparency_grid(window: &Window, radius: f32) -> Div {
    div()
        .absolute()
        .inset_0()
        .size_full()
        .rounded(px(radius))
        .bg(gpui::checkerboard(rgb(0xedeaf2), 9. * window.scale_factor()))
}

impl House {
    fn studio_tracks(&self, d: &Value, narrow: bool, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let mut grid = div().min_w_0().grid().gap(px(7.)).when_else(
            narrow,
            |s| s.w_full().grid_cols(3),
            |s| s.flex_1().grid_cols(2),
        );
        let rows = list(&d["rows"]);
        for (i, item) in rows.iter().enumerate() {
            let key = text(&item["key"]).to_owned();
            let active = d["focus"] == key;
            let status = &item["result"];
            let (glyph, ink, bg) = if d["job"]["key"] == key {
                ("clock", p.link, p.selection)
            } else if !text(&status["error"]).is_empty() {
                ("info", rgb(0x8c5621).into(), rgb(0xfff0d9).into())
            } else if status["ready"] == true {
                ("check", rgb(0x287251).into(), rgb(0xdff4eb).into())
            } else {
                ("", p.muted, p.line)
            };
            let caption = text(&item["label"]).to_owned();
            let track = row()
                .id(SharedString::from(format!("studio-row-{key}")))
                .when(!narrow && i + 1 == rows.len() && i.is_multiple_of(2), |s| {
                    s.col_span_full()
                })
                .role(gpui::Role::Button)
                .aria_label(caption.clone())
                .gap(px(6.))
                .p(px(7.))
                .min_h(px(38.))
                .rounded(px(10.))
                .border_1()
                .border_color(if active { p.accent } else { p.line })
                .bg(if active { studio_soft(p) } else { p.surface })
                .child(
                    div()
                        .size(px(15.))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(bg)
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(!glyph.is_empty(), |s| s.child(icon(glyph, 12., ink))),
                )
                .child(label(caption).truncate().flex_1())
                .child(
                    hint(p, format!("{} 帧", item["frames"]))
                        .text_size(px(11.))
                        .flex_shrink_0(),
                )
                .when_else(
                    status.is_object(),
                    |s| {
                        s.cursor_pointer()
                            .focusable()
                            .tab_stop(true)
                            .hover(|style| style.border_color(p.accent).bg(studio_soft(p)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.studio_submit("studio.view", json!({"key":key}), cx);
                            }))
                    },
                    |s| s.opacity(0.65),
                );
            grid = grid.child(track);
        }
        grid
    }

    fn studio_stage(
        &mut self,
        figure: AnyElement,
        clip: Option<&ClipView<'_>>,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.theme;
        let tint = self.studio.player.tint;
        let width = self.content_width(window);
        let paper = match tint {
            1 => gpui::solid_background(rgb(0xfaf9fc)),
            2 => gpui::solid_background(rgb(0x2b243c)),
            _ => gpui::linear_gradient(
                155.,
                gpui::linear_color_stop(rgb(0xf1e7ff), 0.),
                gpui::linear_color_stop(rgb(0xfef0eb), 1.),
            ),
        };
        let surface = div()
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .w_full()
            .h(px(225.))
            .rounded(px(16.))
            .overflow_hidden()
            .bg(paper)
            .when(tint == 1, |s| s.child(transparency_grid(window, 16.)))
            .child(div().relative().flex().w(px(192.)).h(px(208.)).child(figure))
            .child(
                div().absolute().top(px(8.)).right(px(8.)).child(
                    icon_btn(p, "studio-tint", "eye")
                        .rounded_full()
                        .bg(p.surface)
                        .border_color(p.line)
                        .aria_label("切换预览背景")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.studio.player.tint = (this.studio.player.tint + 1) % 3;
                            cx.notify()
                        })),
                ),
            );
        let mut stage = col()
            .when(width > 620., |s| s.w(relative(0.39)).min_w(px(214.)))
            .flex_shrink_0()
            .justify_center()
            .gap(px(8.))
            .child(surface);
        let Some(track) = clip else {
            return stage.child(studio_note(p, "所选立绘").text_center());
        };
        let rate = self.studio.player.speed.to_string();
        let speed = self.select(
            "studio.fps",
            &rate,
            [3, 5, 7, 10]
                .into_iter()
                .map(|n| (n.to_string(), format!("{n} 帧/秒")))
                .collect(),
            window,
            cx,
            |this, value, _, cx| {
                if let Ok(n) = value.parse::<usize>()
                    && [3, 5, 7, 10].contains(&n)
                {
                    this.studio.player.speed = n;
                    this.studio.player.resync = true;
                    cx.notify();
                }
            },
        );
        let (symbol, name) = if self.studio.player.playing {
            ("pause", "暂停动画")
        } else {
            ("play", "播放动画")
        };
        stage = stage.child(
            row()
                .w_full()
                .justify_between()
                .gap(px(6.))
                .px(px(3.))
                .child(
                    icon_btn(p, "studio-play", symbol)
                        .bg(studio_soft(p))
                        .rounded_full()
                        .aria_label(name)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.studio.player.toggle();
                            cx.notify()
                        })),
                )
                .child(studio_note(p, track.caption(index)).flex_1().text_center())
                .child(div().w(px(85.)).child(speed)),
        );
        stage
    }

    fn studio_ribbons(
        &self,
        clip: &ClipView<'_>,
        index: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.theme;
        let width = (self.content_width(window) - 32.).min(640.);
        let side = width / clip.width as f32;
        let height = side * 208. / 192.;
        let mut stack = col().gap_1().items_center();
        for (part, source) in clip.parts.iter().enumerate() {
            // Draw the registered strip once, with transparent buttons
            // exactly over the cells. A border should never tint the art.
            let mut strip = row().absolute().inset_0().gap_0();
            for cell in 0..clip.width {
                let i = cell + part * clip.width;
                let active = i == index;
                let tile = div()
                    .id(SharedString::from(format!("studio-seek-{i}")))
                    .role(gpui::Role::Button)
                    .aria_label(clip.caption(i))
                    .focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .w(px(side))
                    .h(px(height))
                    .rounded(px(8.))
                    .border_1()
                    .when(active, |s| s.border_2())
                    .border_color(if active { p.accent } else { p.line })
                    .hover(|s| s.border_color(p.accent))
                    .focus_visible(|s| s.border_color(p.link))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.studio.player.seek(i);
                        cx.notify()
                    }));
                strip = strip.child(tile);
            }
            stack = stack.child(
                div()
                    .relative()
                    .w(px(width))
                    .h(px(height))
                    .rounded(px(10.))
                    .bg(p.bg)
                    .child(self.picture(source, width, height))
                    .child(strip),
            );
        }
        stack
    }

    fn studio_repair_line(
        &mut self,
        d: &Value,
        item: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.theme;
        let status = &item["result"];
        let name = text(&item["label"]);
        let key = text(&item["key"]);
        let mut line = col().gap(px(9.)).border_t_1().border_color(p.line).pt(px(16.));
        let problem = text(&status["error"]);
        if !problem.is_empty() {
            let suffix = if status["ready"] == true {
                " 已保留可用的动作。"
            } else {
                ""
            };
            line = line.child(studio_note(p, format!("{name} · {problem}{suffix}")).text_color(p.warning));
        }
        if !text(&status["rejected"]).is_empty() {
            let track = key.to_owned();
            line = line.child(row().child(
                quiet(p, format!("studio-reject-{key}"), "查看未采用的图").on_click(cx.listener(
                    move |this, _, _, cx| {
                        let Some(row) = list(&this.studio.draft["rows"])
                            .iter()
                            .find(|r| r["key"] == *track)
                        else {
                            return;
                        };
                        let src = text(&row["result"]["rejected"]).to_owned();
                        this.modal("未采用的动作图", cx, move |this, _, _| {
                            col().items_center().child(this.picture(&src, 398., 225.))
                        });
                    },
                )),
            ));
        }
        if !self.studio.busy() {
            let index = selected(d);
            let value = self.studio.form.fixes.get(key).cloned().unwrap_or_default();
            let input = self.studio_text(
                &format!("studio.repair.{index}.{key}"),
                &value,
                "重画要求（可选）",
                1,
                window,
                cx,
            );
            let fields = row()
                .w_full()
                .flex_wrap()
                .child(label(name.to_owned()))
                .child(div().min_w(px(132.)).flex_1().child(input))
                .when(!self.studio.locked(), |r| {
                    r.child(self.studio_repairs(key, name, index, status, cx))
                });
            line = line.child(fields);
        }
        line
    }

    pub(super) fn studio_review(&mut self, d: &Value, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let rows = list(&d["rows"]);
        let total = rows.len();
        let done = total - missing_rows(d);
        let mut header = row()
            .w_full()
            .flex_wrap()
            .gap(px(12.))
            .child(studio_strong("动作预览"))
            .child(studio_note(p, format!("{done} / {total} 组")))
            .child(div().flex_1());
        if done == total && !self.studio.locked() {
            let adopt = if d["outfit"] == true {
                "加入衣橱"
            } else {
                "确认领养"
            };
            header = header.child(self.studio_gaze(d, cx)).child(
                studio_cta(p, "studio-adopt", "heart", adopt)
                    .on_click(cx.listener(|this, _, w, cx| this.studio_adopt(false, w, cx))),
            );
        }
        let focus = rows.iter().find(|r| r["key"] == d["focus"]);
        let clip = focus.and_then(|item| ClipView::read(d, item));
        let mut index = 0;
        let figure = if let Some(track) = clip.as_ref() {
            self.studio.player.select(
                format!("{}/{}/{}/{}", d["id"], selected(d), track.key, track.count()),
                track.start(),
            );
            let tick = if self.studio.player.playing {
                self.frame(1000 / self.studio.player.speed as u64, track.count(), window)
            } else {
                0
            };
            index = self.studio.player.tick(tick, track.count());
            self.sprite(
                track.parts[index / track.width],
                track.width,
                index % track.width,
                192.,
                208.,
            )
        } else {
            self.picture(text(&d["candidates"][selected(d)]["image"]), 192., 208.)
        };
        let stage = self.studio_stage(figure, clip.as_ref(), index, window, cx);
        let narrow = self.content_width(window) <= 620.;
        let mut panel = studio_card(p)
            .child(header)
            .child(
                div()
                    .w_full()
                    .h(px(5.))
                    .mt(px(-7.))
                    .bg(p.line)
                    .rounded_full()
                    .overflow_hidden()
                    .child(
                        div()
                            .h_full()
                            .w(relative(done as f32 / total.max(1) as f32))
                            .bg(p.accent),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .items_stretch()
                    .gap(px(16.))
                    .when(narrow, |s| s.flex_col())
                    .child(stage)
                    .child(self.studio_tracks(d, narrow, cx)),
            );
        if let Some(track) = &clip {
            panel = panel.child(self.studio_ribbons(track, index, window, cx));
        }
        if clip.as_ref().is_some_and(|c| c.parts.len() == 2) {
            for item in rows.iter().filter(|item| text(&item["key"]).starts_with("look_")) {
                panel = panel.child(self.studio_repair_line(d, item, window, cx));
            }
        } else if let Some(item) = focus
            && item["result"].is_object()
        {
            panel = panel.child(self.studio_repair_line(d, item, window, cx));
        }
        panel
    }
}
