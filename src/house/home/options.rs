use super::*;

const MIN_SIZE: u32 = 64;
const MAX_SIZE: u32 = 480;
const STEP: u32 = 2;
const PLAY: [(&str, &str); 8] = [
    ("windows", "站上窗口"),
    ("climb", "爬墙"),
    ("peek", "偷看"),
    ("taskbar", "任务栏探头"),
    ("chase", "找鼠标"),
    ("look", "注视鼠标"),
    ("push", "推拉窗口"),
    ("prank", "搬动鼠标"),
];

fn enabled(state: &Value, key: &str) -> bool {
    match key {
        "classic_art" => state["classicArt"] == true,
        "show" | "bubble" | "hd" => state["prefs"][key] == true,
        _ => state["prefs"]["play"][key] == true,
    }
}

fn hd_status(state: &Value) -> String {
    if let Some(message) = state["hdError"].as_str().filter(|s| !s.is_empty()) {
        return message.to_owned();
    }
    if !enabled(state, "hd") {
        return if state["id"] == "xiaoke" {
            "内置动作会自动适配屏幕。开启后也会在本机处理新学的动作和造型。".to_owned()
        } else {
            "用本机的小模型把宠物重画得更清楚。".to_owned()
        };
    }
    let progress = state["hdProgress"].as_f64().unwrap_or_default().clamp(0., 1.);
    if progress >= 1. {
        "已启用本机高清缓存。".to_owned()
    } else {
        format!("正在处理高清动作 {}%", (100. * progress).floor() as u32)
    }
}

fn setting(
    p: Palette,
    name: &'static str,
    detail: impl Into<SharedString>,
    control: impl IntoElement,
) -> Div {
    row()
        .w_full()
        .min_h(px(52.))
        .gap(px(12.))
        .py(px(8.))
        .child(
            col()
                .flex_1()
                .min_w_0()
                .gap(px(2.))
                .child(label(name).line_height(px(18.85)))
                .child(hint(p, detail).text_size(px(11.5)).line_height(px(16.7))),
        )
        .child(control)
}

fn section(p: Palette, caption: &'static str) -> Div {
    card(p).gap_0().pt(px(8.)).pb(px(5.)).child(
        label(caption)
            .text_size(px(12.5))
            .line_height(px(18.))
            .font_weight(FontWeight::SEMIBOLD)
            .pt(px(7.))
            .pb(px(5.)),
    )
}

fn note(p: Palette, text: &'static str) -> Div {
    hint(p, text)
        .pt(px(10.))
        .pb(px(8.))
        .text_size(px(11.5))
        .line_height(px(16.7))
}

impl House {
    fn pet_switch(&self, key: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let on = enabled(&self.state, key);
        let caption = match key {
            "show" => "在本机显示宠物",
            "classic_art" => "经典画风",
            "hd" => "高清显示",
            "roam" => "自由活动",
            "bubble" => "气泡提醒",
            "quiet" => "全屏时隐身",
            _ => PLAY
                .iter()
                .find(|(id, _)| *id == key)
                .map_or(key, |(_, label)| *label),
        };
        let control = toggle(self.theme, format!("home.option.{key}"), on)
            .aria_label(caption)
            .flex_none();
        if key == "classic_art" && (self.state["drawing"] == true || self.state["working"] == true) {
            return control
                .opacity(0.5)
                .tooltip(|w, cx| Tooltip::new("绘图完成后可以切换画风").build(w, cx))
                .into_any_element();
        }
        control
            .on_click(cx.listener(move |this, _, _, _| {
                this.send("pet.option", json!({"key":key,"value":!on}));
            }))
            .into_any_element()
    }

    fn pet_scale(&self) -> u32 {
        self.home.pending_size.unwrap_or_else(|| {
            self.state["prefs"]["size"]
                .as_u64()
                .unwrap_or(178)
                .clamp(MIN_SIZE.into(), MAX_SIZE.into()) as u32
        })
    }

    fn apply_pet_scale(&mut self, size: u32, cx: &mut Context<Self>) {
        let value = size.clamp(MIN_SIZE, MAX_SIZE);
        if self.pet_scale() != value {
            self.home.pending_size = Some(value);
            self.send("pet.option", json!({"key":"size","value":value}));
            cx.notify();
        }
    }

    fn pet_size_step(&self, increase: bool, cx: &mut Context<Self>) -> AnyElement {
        let p = self.theme;
        let (id, caption, help, limit) = if increase {
            ("home.size-up", "+", "放大宠物", MAX_SIZE)
        } else {
            ("home.size-down", "−", "缩小宠物", MIN_SIZE)
        };
        let button = quiet(p, id, caption)
            .aria_label(help)
            .w(px(13.))
            .h(px(23.))
            .min_h(px(23.))
            .line_height(px(21.))
            .text_size(px(13.))
            .text_color(p.ink)
            .px_0()
            .py_0()
            .tooltip(move |w, cx| Tooltip::new(help).build(w, cx));
        if self.pet_scale() == limit {
            return button.opacity(0.45).into_any_element();
        }
        button
            .on_click(cx.listener(move |this, _, _, cx| {
                let size = this.pet_scale();
                this.apply_pet_scale(if increase { size + STEP } else { size - STEP }, cx);
            }))
            .into_any_element()
    }

    fn pet_size_control(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let control_width = if f32::from(window.viewport_size().width) <= 910. {
            194.
        } else {
            231.
        };
        let size = self.pet_scale();
        let percentage = (size as f32 * 100. / art::W as f32).round() as u32;
        let slider = self.slider(
            "home.scale",
            size as f32,
            MIN_SIZE as f32,
            MAX_SIZE as f32,
            STEP as f32,
            window,
            cx,
            |this, v, _, cx| this.apply_pet_scale(v.round() as u32, cx),
        );
        row()
            .flex_none()
            .w(px(control_width))
            .gap(px(10.))
            .child(div().flex_1().min_w_0().child(slider))
            .child(
                row()
                    .gap_0()
                    .rounded(px(6.))
                    .bg(p.field)
                    .border_1()
                    .border_color(p.surface.blend(p.line.opacity(0.52)))
                    .child(self.pet_size_step(false, cx))
                    .child(
                        label(format!("{percentage}%"))
                            .text_size(px(12.))
                            .font_family("Segoe UI")
                            .w(px(32.))
                            .text_center(),
                    )
                    .child(self.pet_size_step(true, cx)),
            )
    }

    fn pet_demo(&self, id: &'static str, name: &'static str, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let mut item = row()
            .flex_1()
            .min_w_0()
            .gap(px(7.))
            .px(px(9.))
            .py(px(10.))
            .rounded(px(9.))
            .border_1()
            .border_color(p.surface.blend(p.line.opacity(0.52)))
            .bg(p
                .surface
                .blend(p.chrome.opacity(0.14))
                .opacity(0.14 + 0.86 * p.paper.a))
            .child(label(name).text_size(px(12.)).line_height(px(17.4)).flex_1());
        if id != "look" {
            let button = quiet(p, format!("home.demo.{id}"), "▶")
                .aria_label(format!("试试{name}"))
                .size(px(18.))
                .min_h(px(18.))
                .line_height(px(14.))
                .text_size(px(11.))
                .bg(p.surface)
                .p_0()
                .rounded_full()
                .flex_none();
            // These two demos control other desktop surfaces. Respect the
            // same opt-in that gates manual requests in the playground.
            let button = if matches!(id, "push" | "prank") && !enabled(&self.state, id) {
                button
                    .opacity(0.42)
                    .tooltip(move |w, cx| Tooltip::new(format!("请先开启「{name}」")).build(w, cx))
            } else {
                button
                    .tooltip(move |w, cx| Tooltip::new(format!("试试{name}")).build(w, cx))
                    .on_click(cx.listener(move |this, _, _, _| this.send("desktop", json!({"id":id}))))
            };
            item = item.child(button);
        }
        item.child(self.pet_switch(id, cx))
    }

    fn pet_play_options(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let width = f32::from(window.viewport_size().width);
        let columns = if width <= 770. {
            2
        } else if width <= 910. || (p.scene && width <= 1150.) {
            3
        } else {
            4
        };
        let mut grid = col().gap(px(7.)).pt(px(7.)).pb(px(10.));
        for line in PLAY.chunks(columns) {
            let mut strip = row().w_full().gap(px(7.));
            for &(id, name) in line {
                strip = strip.child(self.pet_demo(id, name, cx));
            }
            for _ in line.len()..columns {
                strip = strip.child(div().flex_1());
            }
            grid = grid.child(strip);
        }
        card(p)
            .gap_0()
            .pt(px(8.))
            .pb(px(5.))
            .child(
                row()
                    .gap(px(9.))
                    .pt(px(7.))
                    .pb(px(5.))
                    .child(
                        label("桌面玩法")
                            .text_size(px(12.5))
                            .line_height(px(18.))
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(
                        hint(p, "点击播放按钮试试看")
                            .text_size(px(11.))
                            .line_height(px(16.)),
                    ),
            )
            .child(grid)
            .child(sep(p))
            .child(note(
                p,
                "推拉窗口和搬动鼠标会短暂移动窗口或鼠标指针。注视鼠标需要环顾动作。",
            ))
    }

    pub(super) fn render_pet_options(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let mut display = section(p, "显示")
            .child(setting(
                p,
                "在本机显示宠物",
                "关闭后暂停桌面活动，保留当前宠物。",
                self.pet_switch("show", cx),
            ))
            .child(sep(p))
            .child(setting(
                p,
                "宠物大小",
                "也可以按住 Ctrl 在宠物上滚动滚轮调整。",
                self.pet_size_control(window, cx),
            ));
        if self.state["id"] == "xiaoke" {
            display = display.child(sep(p)).child(setting(
                p,
                "经典画风",
                "仅影响默认造型，保留换装与已学动作。",
                self.pet_switch("classic_art", cx),
            ));
        }
        display = display.child(sep(p)).child(setting(
            p,
            "高清显示",
            hd_status(&self.state),
            self.pet_switch("hd", cx),
        ));
        let behavior=section(p,"行为")
            .child(setting(p,"自由活动","空闲时散步、跳上窗口、爬墙、偷看。关闭后会待在原地。",self.pet_switch("roam",cx)))
            .child(sep(p))
            .child(setting(p,"气泡提醒","有话想说时，在宠物头顶显示气泡。",self.pet_switch("bubble",cx)))
            .child(sep(p))
            .child(setting(p,"全屏时隐身","进入全屏应用后，暂时隐藏宠物和小伙伴。",self.pet_switch("quiet",cx)))
            .child(sep(p))
            .child(note(p,"在头上来回蹭是摸头，单击身体戳一下，拖动后松开可以抛出去。悬停喂食，双击提问，右键打开菜单。"));
        col()
            .gap(px(12.))
            .child(display)
            .child(behavior)
            .child(self.pet_play_options(window, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controls_read_their_own_source_and_track_local_hd_jobs() {
        let mut state =
            json!({"id":"xiaoke","classicArt":true,"prefs":{"show":true,"play":{"push":true},"hd":false}});
        assert!(enabled(&state, "classic_art") && enabled(&state, "push") && enabled(&state, "show"));
        assert!(!enabled(&state, "prank"));
        assert!(hd_status(&state).contains("内置动作"));
        state["prefs"]["hd"] = json!(true);
        state["hdProgress"] = json!(0.25);
        assert!(hd_status(&state).contains("25%"));
        state["hdError"] = json!("无法加载高清模型");
        assert_eq!(hd_status(&state), "无法加载高清模型");
    }
}
