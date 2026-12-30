use super::geometry::{Drag, MAX_SIZE, MIN_HEIGHT, MIN_WIDTH};
use super::*;
use gpui::{linear_color_stop, linear_gradient};
use gpui_component::color_picker::{ColorPicker, ColorPickerEvent, ColorPickerState};

const WIDTH: &str = "wallpaper.box.width";
const HEIGHT: &str = "wallpaper.box.height";
const PALETTE: [(&str, &str); 8] = [
    ("auto", "跟随场景"),
    ("#ffffff", "珍珠白"),
    ("#bde8ff", "海蓝"),
    ("#c5f3db", "薄荷"),
    ("#ffe6b9", "奶杏"),
    ("#ffd6e1", "樱粉"),
    ("#dcd4ff", "藤紫"),
    ("#253551", "墨蓝"),
];

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum GroupPage {
    #[default]
    Appearance,
    Labels,
    Actions,
}

#[derive(Default)]
pub(super) struct GroupState {
    pub zoom: bool,
    pub typed: Option<[u16; 2]>,
    pub focus: Option<gpui::FocusHandle>,
    pub drag: Option<Drag>,
    pub origin: Option<[f32; 2]>,
    page: GroupPage,
    picker: Option<(Entity<ColorPickerState>, gpui::Subscription)>,
}

pub(super) fn dimensions(groups: &Value) -> [u16; 2] {
    let value = |key: &str, default: u64, min: u16| {
        groups[key]
            .as_u64()
            .unwrap_or(default)
            .clamp(min.into(), MAX_SIZE.into()) as u16
    };
    [value("width", 286, MIN_WIDTH), value("height", 236, MIN_HEIGHT)]
}

pub(super) fn parse_color(tint: &str) -> Option<u32> {
    let hex = tint.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(hex, 16).ok()
}

fn rgb_text(color: Hsla) -> String {
    let c = gpui::Rgba::from(color);
    let byte = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
    format!("#{:02x}{:02x}{:02x}", byte(c.r), byte(c.g), byte(c.b))
}

fn picker_color(style: &Value) -> Hsla {
    let mut tone: Hsla = rgb(parse_color(text_at(style, "tint", "auto")).unwrap_or(0xffffff)).into();
    if style["material"] != "solid" {
        tone.a = 1. - style["transparency"].as_f64().unwrap_or(100.) as f32 / 100.;
    }
    tone
}

fn custom_tint(style: &mut Value, color: Option<Hsla>) {
    let Some(color) = color else {
        style["tint"] = json!("auto");
        return;
    };
    let next = rgb_text(color);
    // Opaque palette swatches change hue only. Moving the separate alpha
    // slider to 100% on the same hue must still clear transparency.
    if style["material"] != "solid" && (color.a < 1. || next == rgb_text(picker_color(style))) {
        style["transparency"] = json!(((1. - color.a) * 100.).round() as u8);
    }
    style["tint"] = json!(next);
}

fn change_material(style: &mut Value, next: &str) {
    let previous = text_at(style, "material", "liquid");
    let blur = style["blur"].as_f64().unwrap_or(0.);
    if next == "frost" && previous != "frost" && blur == 0. {
        style["blur"] = json!(14.);
    } else if next == "liquid" && previous == "frost" && blur == 14. {
        style["blur"] = json!(0.);
    }
    style["material"] = json!(next);
}

struct Range {
    key: &'static str,
    label: &'static str,
    unit: &'static str,
    low: u8,
    high: u8,
}
const RANGES: [Range; 6] = [
    Range {
        key: "transparency",
        label: "透明度",
        low: 0,
        high: 100,
        unit: "%",
    },
    Range {
        key: "bend",
        label: "折射强度",
        low: 0,
        high: 100,
        unit: "",
    },
    Range {
        key: "blur",
        label: "模糊",
        low: 0,
        high: 24,
        unit: " px",
    },
    Range {
        key: "radius",
        label: "圆角",
        low: 0,
        high: 40,
        unit: " px",
    },
    Range {
        key: "icon",
        label: "图标大小",
        low: 28,
        high: 72,
        unit: " px",
    },
    Range {
        key: "text",
        label: "文字大小",
        low: 10,
        high: 18,
        unit: " px",
    },
];

impl House {
    pub(super) fn wp_group_field(
        &mut self,
        key: &str,
        submit: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (name, minimum) = match key {
            WIDTH => ("width", MIN_WIDTH),
            HEIGHT => ("height", MIN_HEIGHT),
            _ => return,
        };
        let value = self.value(key, cx);
        let old = self.wp_options()["groups"][name]
            .as_u64()
            .unwrap_or(minimum.into()) as u16;
        let parsed = value.trim().parse::<i32>().ok();
        if !submit {
            let mut size = dimensions(&self.wp_options()["groups"]);
            self.wallpaper.groups.typed = parsed
                .filter(|v| *v != i32::from(old) && (i32::from(minimum)..=i32::from(MAX_SIZE)).contains(v))
                .map(|n| {
                    size[usize::from(key == HEIGHT)] = n as u16;
                    size
                });
            cx.notify();
            return;
        }
        self.wallpaper.groups.typed = None;
        let size = parsed.map_or(old, |v| v.clamp(minimum.into(), MAX_SIZE.into()) as u16);
        if size.to_string() != value {
            self.set_value(key, size.to_string(), window, cx);
        }
        self.wp_edit(false, cx, |o| o["groups"][name] = json!(size));
    }

    pub(super) fn wp_resized(&mut self, dimensions: [u16; 2], window: &mut Window, cx: &mut Context<Self>) {
        self.wallpaper.groups.typed = None;
        for (key, dimension) in [WIDTH, HEIGHT].into_iter().zip(dimensions) {
            if self.has_field(key) {
                self.set_value(key, dimension.to_string(), window, cx);
            }
        }
        self.wp_edit(false, cx, |o| {
            o["groups"]["width"] = json!(dimensions[0]);
            o["groups"]["height"] = json!(dimensions[1]);
        });
    }

    fn wp_dimensions(&mut self, groups: &Value, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let mut fields = row().w_full().child(label("新格子").flex_none());
        let labels = [(WIDTH, "宽", MIN_WIDTH), (HEIGHT, "高", MIN_HEIGHT)];
        for ((key, label, min), v) in labels.into_iter().zip(dimensions(groups)) {
            let field = self.field(key, &v.to_string(), label, window, cx);
            let invalid = !self
                .value(key, cx)
                .trim()
                .parse::<u16>()
                .is_ok_and(|n| (min..=MAX_SIZE).contains(&n));
            fields = fields
                .child(hint(p, label).flex_none().when(invalid, |d| d.text_color(p.red)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .id(SharedString::from(format!("{key}-hint")))
                        .tooltip(move |window, cx| {
                            gpui_component::tooltip::Tooltip::new(format!("{label} {min}–{MAX_SIZE} px"))
                                .build(window, cx)
                        })
                        .child(field)
                        .on_mouse_down_out(cx.listener(move |this, _, window, cx| {
                            if this.value(key, cx) != v.to_string() {
                                this.wp_group_field(key, true, window, cx);
                            }
                        }))
                        .capture_key_down(cx.listener(move |this, e: &gpui::KeyDownEvent, window, cx| {
                            if e.keystroke.key == "escape" {
                                this.wallpaper.groups.typed = None;
                                this.set_value(key, v.to_string(), window, cx);
                                cx.stop_propagation();
                                cx.notify();
                            } else if e.keystroke.key == "tab" {
                                this.wp_group_field(key, true, window, cx);
                            }
                        })),
                );
        }
        col().child(fields.child(hint(p, "px").flex_none()))
    }

    fn wp_colors(&mut self, style: &Value, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let selected = text_at(style, "tint", "auto");
        let color = picker_color(style);
        let (picker, _) = self.wallpaper.groups.picker.get_or_insert_with(|| {
            let picker = cx.new(|cx| ColorPickerState::new(window, cx).default_value(color));
            let subscription = cx.subscribe(&picker, |house, _, event: &ColorPickerEvent, cx| {
                let ColorPickerEvent::Change(color) = event;
                house.wp_edit(true, cx, |o| custom_tint(&mut o["groups"]["style"], *color));
            });
            (picker, subscription)
        });
        if !picker.read(cx).is_open() && picker.read(cx).value() != Some(color) {
            picker.update(cx, |picker, cx| picker.set_value(color, window, cx));
        }
        let picker = ColorPicker::new(picker)
            .icon(
                gpui_component::Icon::default()
                    .path("litepet/plus.svg")
                    .size(px(20.))
                    .text_color(Hsla::white()),
            )
            .anchor(gpui::Anchor::TopRight)
            .accessibility_label("自选格子颜色");
        let picked = !PALETTE.iter().any(|(v, _)| v.eq_ignore_ascii_case(selected));
        let colors = div()
            .size(px(20.))
            .rounded_full()
            .relative()
            .when_else(
                picked,
                |d| d.bg(rgb(parse_color(selected).unwrap_or_default())),
                |d| {
                    d.bg(linear_gradient(
                        135.,
                        linear_color_stop(rgb(0xffdf59), 0.15),
                        linear_color_stop(rgb(0x5eddaa), 0.7),
                    ))
                    .child(div().absolute().inset_0().rounded_full().bg(linear_gradient(
                        180.,
                        linear_color_stop(rgba(0x70afff00), 0.25),
                        linear_color_stop(rgb(0x6bb5ff), 0.85),
                    )))
                    .child(div().absolute().inset_0().rounded_full().bg(linear_gradient(
                        72.,
                        linear_color_stop(rgb(0xf77f9b), 0.05),
                        linear_color_stop(rgba(0xa794ff00), 0.75),
                    )))
                },
            )
            .child(picker);
        let custom = div()
            .size(px(26.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .border_2()
            .border_color(if picked { p.link } else { Hsla::transparent_black() })
            .child(colors);
        let swatches = PALETTE.into_iter().map(|(value, caption)| {
            let checked = selected.eq_ignore_ascii_case(value);
            let tint = parse_color(value);
            let mut chip = div()
                .relative()
                .size(px(20.))
                .rounded_full()
                .border_1()
                .border_color(rgba(0x17365722));
            if let Some(tint) = tint {
                chip = chip.bg(rgb(tint));
            } else {
                chip = chip
                    .bg(linear_gradient(
                        135.,
                        linear_color_stop(rgb(0x9dd2ff), 0.24),
                        linear_color_stop(rgb(0xffe0b6), 0.54),
                    ))
                    .child(div().absolute().inset_0().rounded_full().bg(linear_gradient(
                        135.,
                        linear_color_stop(rgba(0xffe0b600), 0.54),
                        linear_color_stop(rgb(0x44599b), 0.78),
                    )));
            }
            div()
                .id(SharedString::from(format!("wall-swatch-{value}")))
                .aria_label(caption)
                .role(gpui::Role::Button)
                .focusable()
                .tab_stop(true)
                .focus_visible(move |s| s.border_color(p.link))
                .tooltip(move |window, cx| gpui_component::tooltip::Tooltip::new(caption).build(window, cx))
                .size(px(26.))
                .rounded_full()
                .border_2()
                .border_color(if checked {
                    p.link
                } else {
                    Hsla::transparent_black()
                })
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(move |s| s.border_color(p.accent))
                .child(chip)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.wp_edit(false, cx, |o| o["groups"]["style"]["tint"] = json!(value))
                }))
        });
        row()
            .w_full()
            .gap(px(1.))
            .h(px(34.))
            .justify_between()
            .children(swatches)
            .child(custom)
    }

    fn wp_group_slider(
        &mut self,
        style: &Value,
        range: &Range,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.theme;
        let key = range.key;
        let decimal = key == "blur";
        let material = text_at(style, "material", "liquid");
        let value = style[key].as_f64().unwrap_or_default() as f32;
        let disabled = match key {
            "bend" => material != "liquid",
            "transparency" | "blur" => material == "solid",
            _ => false,
        };
        let left = hint(p, range.label)
            .w(px(51.))
            .flex_none()
            .text_color(if disabled { p.muted } else { p.ink });
        let mut line = row().w_full().min_h(px(28.)).child(left);
        if disabled {
            return line
                .child(div().flex_1().rounded_full().h(px(3.)).bg(p.line))
                .child(hint(p, "—").w(px(44.)).text_right());
        }
        let slider = self.slider(
            &format!("wallpaper.box.{key}"),
            value,
            range.low.into(),
            range.high.into(),
            if decimal { 0.1 } else { 1. },
            window,
            cx,
            move |this, n, _, cx| {
                this.wp_edit(true, cx, |o| {
                    o["groups"]["style"][key] = if decimal {
                        json!(f64::from((n * 10.).round()) / 10.)
                    } else {
                        json!(n.round() as u8)
                    };
                })
            },
        );
        line = line.child(div().min_w_0().flex_1().child(slider));
        line.child(
            hint(p, format!("{value}{}", range.unit))
                .w(px(44.))
                .flex_none()
                .text_right(),
        )
    }

    fn independent_boxes(&self) -> impl Iterator<Item = (u64, &str)> {
        self.state["independentBoxes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|row| Some((row[0].as_u64()?, row[1].as_str()?)))
    }

    fn manage_independent_boxes(&mut self, cx: &mut Context<Self>) {
        self.modal("独立外观", cx, |this, _, cx| {
            let p = this.theme;
            let mut list = col().gap(px(8.));
            let mut ids = Vec::new();
            for (id, name) in this.independent_boxes() {
                ids.push(id);
                list = list.child(
                    row()
                        .w_full()
                        .h(px(38.))
                        .child(icon("gallery", 15., p.muted))
                        .child(label(name.to_owned()).min_w_0().flex_1().truncate())
                        .child(
                            btn(p, format!("inherit-box-{id}"), "跟随默认").on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.send("wallpaper.followDefaults", json!({"ids":[id]}));
                                    if this.independent_boxes().count() <= 1 {
                                        this.close_modal(cx);
                                    }
                                },
                            )),
                        ),
                );
            }
            if ids.len() > 1 {
                list = list.child(sep(p)).child(row().w_full().justify_end().child(
                    primary(p, "inherit-boxes", "全部跟随默认").on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.send("wallpaper.followDefaults", json!({"ids":ids}));
                            this.close_modal(cx);
                        },
                    )),
                ));
            } else if ids.is_empty() {
                list = list.child(hint(p, "全部格子已跟随默认外观"));
            }
            list
        });
    }

    pub(super) fn wp_groups(&mut self, o: &Value, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let groups = &o["groups"];
        let style = &groups["style"];
        let on = enabled(o, "organizer");
        let status = match (
            on,
            enabled(o, "enabled") || enabled(&o["widgets"], "keep"),
            o["target"] == "span",
        ) {
            (true, false, true) => "应用后每屏独立显示",
            (true, _, true) => "整理期间每屏独立显示",
            (true, false, _) => "应用壁纸后生效",
            _ => "",
        };
        let independent = self.independent_boxes().count();
        let master = row()
            .w_full()
            .h(px(30.))
            .gap(px(5.))
            .child(label("收纳主屏图标").flex_none())
            .child(hint(p, status).text_size(px(11.)).flex_1().truncate())
            .when(independent > 0 && on, |r| {
                r.child(
                    quiet(p, "custom-looks", format!("{independent} 个未跟随"))
                        .text_size(px(11.))
                        .rounded_full()
                        .child(icon("chevron", 11., p.link))
                        .on_click(cx.listener(|this, _, _, cx| this.manage_independent_boxes(cx))),
                )
            })
            .child(
                toggle(p, "wall-organizer", on)
                    .aria_label("收纳主屏图标")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.wp_edit(false, cx, |o| o["organizer"] = json!(!on))
                    })),
            );
        let align = row()
            .w_full()
            .h(px(32.))
            .gap(px(12.))
            .border_t_1()
            .border_color(rule(p))
            .children(
                [
                    ("snap", "边缘吸附", "格子边缘吸附"),
                    ("align_icons", "对齐网格", "图标对齐网格"),
                    ("fill", "自动补位", "图标移走后，后面的自动补上"),
                ]
                .into_iter()
                .map(|(key, caption, detail)| {
                    let checked = enabled(groups, key);
                    row()
                        .flex_1()
                        .justify_between()
                        .gap(px(3.))
                        .child(label(caption).text_size(px(12.)))
                        .child(
                            toggle(p, format!("wall-{key}"), checked)
                                .aria_label(detail)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.wp_edit(false, cx, |o| o["groups"][key] = json!(!checked))
                                })),
                        )
                }),
            );
        let active = self.wallpaper.groups.page;
        let choices = [
            (GroupPage::Appearance, "默认外观", "wall-group-look"),
            (GroupPage::Labels, "图标和文字", "wall-group-labels"),
            (GroupPage::Actions, "快捷操作", "wall-group-guide"),
        ];
        let selected = choices.iter().position(|e| e.0 == active).unwrap_or_default();
        let tabs = self
            .liquid_tabs(segmented(p), "box-options", selected, cx)
            .flex_1()
            .h(px(32.))
            .children(choices.into_iter().map(|(page, caption, id)| {
                segment(p, id.into(), caption, page == active)
                    .flex_1()
                    .min_w_0()
                    .justify_center()
                    .text_size(px(11.5))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.wp_flush();
                        this.wallpaper.groups.page = page;
                        cx.notify();
                    }))
            }));
        let reset = quiet(p, "wall-group-reset", "")
            .size(px(28.))
            .p_0()
            .aria_label("恢复默认外观")
            .tooltip(|w, cx| gpui_component::tooltip::Tooltip::new("恢复默认外观").build(w, cx))
            .child(icon("refresh", 15., p.link))
            .on_click(cx.listener(|this, _, _, cx| {
                this.wp_edit(false, cx, |o| {
                    o["groups"]["style"] = json!(crate::desk::style::Style::default())
                })
            }));
        let view = col()
            .h(px(BODY))
            .gap_0()
            .flex_none()
            .child(master)
            .child(align)
            .child(
                self.wp_dimensions(groups, window, cx)
                    .h(px(40.))
                    .justify_center()
                    .border_t_1()
                    .border_color(rule(p)),
            )
            .child(row().w_full().h(px(34.)).gap(px(5.)).child(tabs).child(reset));
        let mut body = col().h(px(BODY - 136.)).justify_between().flex_none();
        if active == GroupPage::Labels {
            for range in &RANGES[4..] {
                body = body.child(self.wp_group_slider(style, range, window, cx).h(px(43.)));
            }
            for (key, name) in [("playful", "手写标题"), ("count", "显示数量")] {
                body = body.child(
                    self.wp_toggle(key, name, enabled(style, key), cx, move |this, value, cx| {
                        this.wp_edit(false, cx, |o| o["groups"]["style"][key] = json!(value));
                    })
                    .h(px(42.))
                    .border_t_1()
                    .border_color(rule(p)),
                );
            }
            return view.child(body);
        }
        if active == GroupPage::Actions {
            for (name, shortcut) in [
                ("新建格子", "右键桌面"),
                ("移动格子", "拖动标题或空白处"),
                ("调整尺寸", "拖动边框或四角"),
                ("暂时关闭吸附", "Alt + 拖动"),
                ("搜索 / 重命名", "Ctrl + F  /  F2"),
                ("取消拖动", "Esc"),
            ] {
                body = body.child(
                    row()
                        .w_full()
                        .h(px(29.))
                        .justify_between()
                        .child(label(name).text_size(px(12.)))
                        .child(
                            hint(p, shortcut)
                                .bg(p.field)
                                .px(px(6.))
                                .py(px(2.))
                                .rounded(px(5.)),
                        ),
                );
            }
            return view.child(body);
        }
        let materials = self
            .liquid_tabs(
                segmented(p),
                "box-material",
                match text_at(style, "material", "liquid") {
                    "frost" => 1,
                    "solid" => 2,
                    _ => 0,
                },
                cx,
            )
            .w_full()
            .h(px(35.))
            .rounded(px(10.))
            .bg(p.muted.opacity(0.09))
            .children(
                [("liquid", "水滴玻璃"), ("frost", "磨砂"), ("solid", "纯色")]
                    .into_iter()
                    .map(|(key, label)| {
                        segment(p, format!("wall-mat-{key}"), label, style["material"] == key)
                            .rounded(px(7.))
                            .when(style["material"] == key, |d| d.text_color(p.link))
                            .flex_1()
                            .justify_center()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.wp_edit(false, cx, |o| change_material(&mut o["groups"]["style"], key));
                            }))
                    }),
            );
        body = body.child(materials).child(self.wp_colors(style, window, cx));
        for range in &RANGES[..4] {
            body = body.child(self.wp_group_slider(style, range, window, cx));
        }
        view.child(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn switching_material_respects_custom_blur() {
        let mut style = json!(crate::desk::style::Style::default());
        change_material(&mut style, "frost");
        assert_eq!(style["blur"], 14.);
        change_material(&mut style, "liquid");
        assert_eq!(style["blur"], 0.);
        style["blur"] = json!(6.8);
        change_material(&mut style, "frost");
        assert_eq!(style["blur"], 6.8);
    }
    #[test]
    fn alpha_preserves_tint_and_can_return_to_opaque() {
        let mut style = json!(crate::desk::style::Style::default());
        let blue: Hsla = rgb(0xbde8ff).into();
        custom_tint(&mut style, Some(blue));
        assert_eq!(style["transparency"], 100);
        custom_tint(&mut style, Some(blue.opacity(0.15)));
        assert_eq!(style["transparency"], 85);
        assert_eq!(style["tint"], "#bde8ff");
        custom_tint(&mut style, Some(blue));
        assert_eq!(style["transparency"], 0);
    }
    #[test]
    fn rgb_roundtrip_emits_literal_hex_only() {
        for (chip, _) in &PALETTE[1..] {
            let hs = rgb(parse_color(chip).unwrap()).into();
            assert_eq!(rgb_text(hs), *chip);
        }
        assert!(parse_color("#+abcde").is_none());
        assert!(parse_color("#12345678").is_none());
    }
}
