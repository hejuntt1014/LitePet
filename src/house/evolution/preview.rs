use super::*;

pub(super) struct Track {
    id: String,
    src: Arc<str>,
    frames: usize,
    index: usize,
    fps: usize,
    playing: bool,
    last_tick: Option<usize>,
}

impl Track {
    fn new(id: &str) -> Self {
        Self {
            id: id.into(),
            src: Arc::from(""),
            frames: 0,
            index: 0,
            fps: 7,
            playing: false,
            last_tick: None,
        }
    }
    pub(super) fn load(&mut self, message: &Value) -> bool {
        let count = message["frames"].as_u64().unwrap_or_default();
        let picture = word(&message["src"]);
        if message["id"] != self.id
            || !(1..=16).contains(&count)
            || !(picture.starts_with("data:image/png;base64,")
                || picture.starts_with("data:image/webp;base64,"))
        {
            return false;
        }
        self.frames = count as usize;
        self.src = Arc::from(picture);
        self.index = 0;
        self.playing = count > 1;
        self.last_tick = None;
        true
    }
    fn advance(&mut self, tick: usize) {
        if let Some(previous) = self.last_tick.replace(tick) {
            self.index = (self.index + self.frames + tick - previous) % self.frames;
        }
    }
    fn seek(&mut self, index: usize) {
        self.index = index.min(self.frames.saturating_sub(1));
        self.playing = false;
        self.last_tick = None;
    }
    fn step(&mut self, direction: usize) {
        if self.frames > 0 {
            self.seek((self.index + direction) % self.frames)
        }
    }
}

impl House {
    pub(super) fn ev_preview(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(pose) = self.ev_item(id) else { return };
        let name = word(&pose["pose"]["label"]).to_owned();
        self.evolution.editor = None;
        self.evolution.preview = Some(Track::new(id));
        self.modal(name, cx, |this, window, cx| this.ev_render_preview(window, cx));
        self.send("preview", json!({"id":id}));
    }

    fn ev_render_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let Some(track) = &self.evolution.preview else {
            return col();
        };
        if track.frames == 0 {
            return col().child(hint(p, "正在读取动作帧…"));
        }
        let id = track.id.clone();
        let Some(item) = self.ev_item(&id).cloned() else {
            return col().child(hint(p, "当前造型还没有这个动作。"));
        };
        let count = track.frames;
        let fps = track.fps;
        let playing = track.playing;
        let src = track.src.clone();
        if playing {
            let tick = self.frame(1000 / fps as u64, count, window);
            if let Some(t) = self.evolution.preview.as_mut() {
                t.advance(tick);
            }
        }
        let index = self.evolution.preview.as_ref().map_or(0, |t| t.index);
        let canvas = div()
            .w_full()
            .flex()
            .justify_center()
            .p_2()
            .rounded_lg()
            .bg(p.field)
            .child(self.sprite(&src, count, index, 156., 169.));
        let mut content = col().gap_3().child(canvas);
        if count > 1 {
            let scrub = self.slider(
                "evolution.scrub",
                index as f32,
                0.,
                (count - 1) as f32,
                1.,
                window,
                cx,
                |this, value, _, cx| {
                    if let Some(t) = this.evolution.preview.as_mut() {
                        t.seek(value.round() as usize);
                        cx.notify();
                    }
                },
            );
            let rates = [3, 5, 7, 10, 15]
                .into_iter()
                .map(|fps| (fps.to_string(), format!("{fps} 帧/秒")))
                .collect();
            let speed = self.select(
                "evolution.rate",
                &fps.to_string(),
                rates,
                window,
                cx,
                |this, value, _, cx| {
                    if let Some(t) = this.evolution.preview.as_mut()
                        && let Ok(rate) = value.parse::<usize>()
                        && rate > 0
                    {
                        t.fps = rate;
                        t.last_tick = None;
                        cx.notify();
                    }
                },
            );
            let controls = row()
                .justify_center()
                .flex_wrap()
                .child(
                    icon_btn(p, "evolution.prev", "arrowLeft")
                        .aria_label("上一帧")
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(t) = this.evolution.preview.as_mut() {
                                t.step(t.frames.saturating_sub(1));
                                cx.notify();
                            }
                        })),
                )
                .child(
                    icon_btn(p, "evolution.animate", if playing { "pause" } else { "play" })
                        .aria_label(if playing { "暂停预览" } else { "播放预览" })
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(t) = this.evolution.preview.as_mut() {
                                t.playing = !t.playing;
                                t.last_tick = None;
                                cx.notify();
                            }
                        })),
                )
                .child(
                    icon_btn(p, "evolution.next", "arrow")
                        .aria_label("下一帧")
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(t) = this.evolution.preview.as_mut() {
                                t.step(1);
                                cx.notify();
                            }
                        })),
                )
                .child(hint(p, format!("{} / {count}", index + 1)).w(px(57.)))
                .child(div().w(px(126.)).child(speed));
            content = content.child(scrub).child(controls);
        } else {
            content = content.child(hint(p, "单帧立绘"));
        }
        content.child(sep(p)).child(self.ev_clip_actions(item, cx))
    }

    fn ev_clip_actions(&self, item: Value, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let id = word(&item["pose"]["id"]).to_owned();
        let name = word(&item["pose"]["label"]).to_owned();
        let play = id.clone();
        let mut actions =
            row()
                .flex_wrap()
                .child(primary(p, "evolution.preview.play", "桌面表演").on_click(
                    cx.listener(move |this, _, _, _| this.ev_send("evo.play", json!({"id":play}))),
                ));
        if !item["running"].as_bool().unwrap_or(false) {
            if id != "look" {
                let draw = id.clone();
                actions = actions.child(
                    btn(
                        p,
                        "evolution.preview.draw",
                        if item["retry"] == true { "重试" } else { "重画" },
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.ev_open_edit(Edit::Draw, &draw, cx))),
                );
            }
            if item["retry"] == true {
                let dismiss = id.clone();
                actions = actions.child(quiet(p, "evolution.preview.dismiss", "忽略重试").on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.ev_send("evo.dismiss", json!({"id":dismiss}));
                        this.ev_close(cx);
                    }),
                ));
            }
            if item["standard"] != true {
                let edit = id.clone();
                actions = actions.child(btn(p, "evolution.preview.edit", "编辑").on_click(
                    cx.listener(move |this, _, _, cx| this.ev_open_edit(Edit::Properties, &edit, cx)),
                ));
            }
            if item["override"] == true && item["native"] == true {
                let reset = id.clone();
                let action = name.clone();
                actions = actions.child(quiet(p, "evolution.preview.reset", "恢复原画").on_click(
                    cx.listener(move |this, _, _, cx| {
                        let look = word(&this.state["evolution"]["name"]);
                        this.ev_confirm(
                            format!("恢复「{look}」原本的「{action}」动作？"),
                            "evo.reset",
                            json!({"id":reset}),
                            true,
                            cx,
                        );
                    }),
                ));
            }
            if item["learned"] == true && item["standard"] != true {
                let remove = id.clone();
                actions = actions.child(
                    danger(p, "evolution.preview.forget", "移除").on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.ev_confirm(
                                format!("移除所有造型学过的「{name}」和动作设置？造型自带的动作仍会保留。"),
                                "evo.forget",
                                json!({"id":remove}),
                                true,
                                cx,
                            );
                        },
                    )),
                );
            }
        }
        let ready = list(&self.state["evolution"]["items"])
            .iter()
            .filter(|it| it["kind"] == "ready")
            .collect::<Vec<_>>();
        let mut rest = row()
            .justify_between()
            .flex_wrap()
            .child(hint(p, format!("动作代号  {id}")));
        if let Some(pos) = ready.iter().position(|it| it["pose"]["id"] == id) {
            let mut order = row().gap_1();
            for (key, text, delta) in [("earlier", "往前排", -1), ("later", "往后排", 1)] {
                if (delta < 0 && pos == 0) || (delta > 0 && pos + 1 == ready.len()) {
                    continue;
                }
                let move_id = id.clone();
                order = order.child(quiet(p, format!("evolution.{key}"), text).on_click(cx.listener(
                    move |this, _, _, _| this.ev_send("evo.shift", json!({"id":move_id,"delta":delta})),
                )));
            }
            rest = rest.child(order)
        }
        col().gap_2().child(actions).child(rest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_filters_stray_replies_and_pauses_after_manual_seek() {
        let mut track = Track::new("wave");
        let mut reply = json!({"id":"other","src":"data:image/webp;base64,AA==","frames":4});
        assert!(!track.load(&reply));
        reply["id"] = "wave".into();
        assert!(track.load(&reply));
        track.advance(3);
        track.advance(0);
        assert_eq!(track.index, 1);
        track.seek(0);
        track.step(3);
        assert_eq!(track.index, 3);
        assert!(!track.playing);
        track.step(1);
        assert_eq!(track.index, 0);
    }
}
