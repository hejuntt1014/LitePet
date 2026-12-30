use super::*;
use gpui::{DispatchPhase, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent};
use litepet_desktop::widgets::{Layout, TYPES};

#[derive(Clone, Copy)]
pub(super) struct Drag {
    index: usize,
    start: [f32; 2],
    pos: [f32; 2],
    travel: [f32; 2],
}
impl House {
    pub(super) fn wp_widgets(&mut self, o: &Value, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let index = self.wallpaper.component;
        let widgets = &o["widgets"];
        let active = |i: usize| {
            if i == 0 {
                weather::widget(&o["weather"])
            } else {
                enabled(&widgets["items"][i], "show")
            }
        };
        let on = active(index);
        let mut page = col().h(px(BODY)).justify_between().gap(px(3.));
        for j in 0..2 {
            let mut line = row().w_full().gap(px(5.));
            for i in j * 4..j * 4 + 4 {
                let (id, name) = TYPES[i];
                let chosen = i == index;
                let active = active(i);
                line = line.child(
                    tab(p, format!("widget-{id}"), name, chosen)
                        .min_w_0()
                        .flex_1()
                        .justify_center()
                        .px_0()
                        .h(px(31.))
                        .text_size(px(11.5))
                        .when(chosen, |t| t.bg(p.selection).text_color(p.link))
                        .when(active, |t| {
                            t.child(div().size(px(5.)).ml(px(3.)).rounded_full().bg(p.positive))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.wallpaper.component = i;
                            this.wallpaper.widget_drag = None;
                            cx.notify();
                        })),
                );
            }
            page = page.child(line);
        }
        page = page.child(
            self.wp_toggle("component", TYPES[index].1, on, cx, move |this, value, cx| {
                if index == 0 {
                    this.wp_weather_change(cx, |w| {
                        w["widget"] = json!(value);
                        w["badge"] = json!(value)
                    });
                } else {
                    this.wp_edit(false, cx, |o| o["widgets"]["items"][index]["show"] = json!(value));
                }
            })
            .border_t_1()
            .border_color(rule(p)),
        );
        let middle = if index == 6 {
            self.field(
                "wallpaper.note",
                text_at(widgets, "note", ""),
                "写一条便笺，最多 42 字",
                window,
                cx,
            )
            .into_any_element()
        } else if index == 0 {
            let title = if !on && o["weather"]["place"].is_null() {
                "开启后按 IP 估算城市"
            } else {
                "天气与四季"
            };
            quiet(p, "widgets-weather", title)
                .px_0()
                .text_color(p.link)
                .on_click(cx.listener(|this, _, _, cx| this.wp_switch(Pane::Weather, cx)))
                .into_any_element()
        } else {
            hint(
                p,
                match index {
                    3 => "同步「专注与提醒」的计时",
                    4 => "CPU、内存与电量",
                    5 => "显示正在播放的曲目和歌手",
                    7 => "同步当前宠物的饱腹、心情和精力",
                    _ => "跟随系统日期与时间",
                },
            )
            .into_any_element()
        };
        page = page.child(row().h(px(34.)).child(middle));
        for (key, name, min, max) in [("scale", "大小", 60., 180.), ("opacity", "不透明度", 30., 100.)]
        {
            let value = widgets["items"][index][key].as_f64().unwrap_or(100.) as f32;
            let slider = self.slider(
                &format!("wallpaper.widget.{index}.{key}"),
                value,
                min,
                max,
                1.,
                window,
                cx,
                move |this, v, _, cx| {
                    this.wp_edit(true, cx, |o| {
                        o["widgets"]["items"][index][key] = json!(v.round() as u16)
                    })
                },
            );
            page = page.child(
                row()
                    .w_full()
                    .h(px(27.))
                    .child(hint(p, name).w(px(55.)))
                    .child(div().flex_1().min_w_0().child(slider))
                    .child(hint(p, format!("{value}%")).w(px(42.)).text_right()),
            );
        }
        page.child(
            row()
                .justify_between()
                .h(px(30.))
                .child(hint(p, "在预览里拖动组件"))
                .child(
                    quiet(p, "widget-reset", "自动排列").on_click(cx.listener(move |this, _, _, cx| {
                        this.wp_edit(false, cx, |o| {
                            o["widgets"]["items"][index]["position"] = Value::Null
                        });
                    })),
                ),
        )
        .child(
            self.wp_toggle(
                "widget-keep",
                "关闭壁纸时保留组件和收纳",
                enabled(widgets, "keep"),
                cx,
                |this, v, cx| {
                    this.wp_edit(false, cx, |o| o["widgets"]["keep"] = json!(v));
                },
            )
            .border_t_1()
            .border_color(rule(p)),
        )
        .child(self.wp_toggle(
            "compatibility",
            "兼容模式",
            enabled(o, "compatibility"),
            cx,
            |this, v, cx| this.wp_edit(false, cx, |o| o["compatibility"] = json!(v)),
        ))
    }
    fn wp_move_widget(&mut self, at: gpui::Point<gpui::Pixels>, cx: &mut Context<Self>) {
        let Some(d) = self.wallpaper.widget_drag else {
            return;
        };
        let x = (d.pos[0] + (f32::from(at.x) - d.start[0]) / d.travel[0]).clamp(0., 1.);
        let y = (d.pos[1] + (f32::from(at.y) - d.start[1]) / d.travel[1]).clamp(0., 1.);
        self.wp_edit(true, cx, |o| {
            o["widgets"]["items"][d.index]["position"] = json!([x, y])
        });
    }
    pub(super) fn wp_widget_preview(&self, o: &Value, view: [f32; 2], cx: &Context<Self>) -> Div {
        let layout: Layout = serde_json::from_value(o["widgets"].clone()).unwrap_or_default();
        let mut screen = div().absolute().inset_0();
        let scale = (view[0] / 1250.).clamp(0.29, 1.6);
        let now = chrono::Local::now();
        let selected = self.wallpaper.component;
        let mut display = layout.clone();
        display.items[selected].show = true;
        let weather = weather::widget(&o["weather"]);
        let theme = super::selected(&self.state["prefs"], o);
        let side = if theme.contains("train") { 130. * scale } else { 0. };
        for (i, [x, y, w, h]) in display.placements(
            [0., 0., view[0], view[1]],
            scale,
            weather || selected == 0,
            &[[view[0] - side, 0., side, side]],
        ) {
            let live = if i == 0 { weather } else { layout.items[i].show };
            let caption = match i {
                0 => self.state["weather"]["current"]["temperature"]
                    .as_f64()
                    .map(|t| format!("{t:.0}°  {}", text_at(&self.state["weather"], "place", "")))
                    .unwrap_or_else(|| "☀  天气".to_owned()),
                1 => now.format("%H:%M").to_string(),
                2 => now.format("%m 月 %d 日").to_string(),
                6 if !layout.note.is_empty() => layout.note.clone(),
                _ => TYPES[i].1.to_owned(),
            };
            let travel = [(view[0] - w).max(1.), (view[1] - h).max(1.)];
            let box_view = div()
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(w))
                .h(px(h))
                .rounded(px(4.))
                .cursor(gpui::CursorStyle::OpenHand)
                .flex()
                .justify_center()
                .items_center()
                .bg(rgba(if selected == i { 0x182d5366 } else { 0x182d5325 }))
                .when(i == selected, |d| d.border_1().border_color(rgba(0xffffffcc)))
                .child(
                    label(caption)
                        .text_size(px((h * 0.39).clamp(8., 41.)))
                        .truncate()
                        .text_color(Hsla::white())
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .opacity(if live {
                    layout.items[i].opacity as f32 / 100.
                } else {
                    0.64
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                        this.wallpaper.component = i;
                        this.wallpaper.widget_drag = Some(Drag {
                            index: i,
                            start: [e.position.x.into(), e.position.y.into()],
                            pos: [x / travel[0], y / travel[1]],
                            travel,
                        });
                        cx.stop_propagation();
                        cx.notify()
                    }),
                );
            screen = screen.child(box_view);
        }
        if self.wallpaper.widget_drag.is_some() {
            let weak = cx.weak_entity();
            screen = screen.child(
                gpui::canvas(
                    |_, _, _| (),
                    move |_, _, window, _| {
                        let moving = weak.clone();
                        window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture {
                                let _ = moving.update(cx, |this, cx| {
                                    if e.dragging() {
                                        this.wp_move_widget(e.position, cx)
                                    } else {
                                        this.wallpaper.widget_drag = None;
                                        cx.notify()
                                    }
                                });
                            }
                        });
                        window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture && e.button == MouseButton::Left {
                                let _ = weak.update(cx, |this, cx| {
                                    this.wp_move_widget(e.position, cx);
                                    this.wallpaper.widget_drag = None;
                                    this.wp_flush();
                                    cx.notify()
                                });
                            }
                        });
                    },
                )
                .absolute()
                .inset_0(),
            )
        }
        screen
    }
}
