use super::*;
use gpui_component::tooltip::Tooltip;

pub(super) const CITY: &str = "wallpaper.city";
const KINDS: [(&str, &str); 6] = [
    ("clear", "晴"),
    ("cloud", "多云"),
    ("rain", "雨"),
    ("storm", "雷雨"),
    ("snow", "雪"),
    ("fog", "雾"),
];
const SEASONS: [(&str, &str); 5] = [
    ("auto", "跟随日历"),
    ("spring", "春天"),
    ("summer", "夏天"),
    ("autumn", "秋天"),
    ("winter", "冬天"),
];
const TIMES: [(&str, &str); 6] = [
    ("scene", "跟随主题"),
    ("clock", "跟随时钟"),
    ("dawn", "清晨"),
    ("day", "白天"),
    ("sunset", "日落"),
    ("night", "夜晚"),
];

fn choice_ink(kind: &str, p: Palette) -> Hsla {
    let tint = |base, ink: Hsla, weight| Hsla::from(rgb(base)).blend(ink.opacity(weight));
    match kind {
        "clear" => rgb(0xee9618).into(),
        "cloud" | "fog" => tint(0x8f9ab7, p.ink, 0.3),
        "storm" => tint(0xa37ae6, p.ink, 0.3),
        "snow" => tint(0x55acfb, p.link, 0.25),
        _ => p.link,
    }
}

pub(super) fn glyph(kind: &str, size: f32, ink: Hsla) -> gpui::Svg {
    macro_rules! path{
        ($shapes:literal)=>{concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round">"#,
            $shapes,"</svg>").as_bytes()};
    }
    let bytes = match kind {
        "clear" => path!(
            r#"<circle cx="12" cy="12" r="4.5" fill="currentColor" fill-opacity=".3"/><path d="M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5"/>"#
        ),
        "snow" => path!(
            r#"<path d="M12 2v20M3.4 7l17.2 10M3.4 17 20.6 7M9 4l3 3 3-3m-6 16 3-3 3 3M4 10l4-1-1-4m10 14-1-4 4-1M4 14l4 1-1 4M17 5l-1 4 4 1"/>"#
        ),
        "fog" => path!(r#"<path d="M4 6h12M8 10h13M3 14h12M8 18h12M4 10h.3M19 14h.5"/>"#),
        "rain" => path!(
            r#"<path d="M7.3 17h10.3a4 4 0 0 0 .2-8A6 6 0 0 0 6.5 8.4 4.4 4.4 0 0 0 7.3 17Z" fill="currentColor" fill-opacity=".2"/><path d="m8 19-1 2m5-2-1 2m5-2-1 2"/>"#
        ),
        "storm" => path!(
            r#"<path d="M7.3 17h10.3a4 4 0 0 0 .2-8A6 6 0 0 0 6.5 8.4 4.4 4.4 0 0 0 7.3 17Z" fill="currentColor" fill-opacity=".2"/><path d="m13.5 11-5 6.5h4L11 22l6-7h-4.5Z" fill="currentColor"/>"#
        ),
        _ => path!(
            r#"<path d="M7.3 17h10.3a4 4 0 0 0 .2-8A6 6 0 0 0 6.5 8.4 4.4 4.4 0 0 0 7.3 17Z" fill="currentColor" fill-opacity=".2"/>"#
        ),
    };
    svg().data(bytes).size(px(size)).text_color(ink).flex_none()
}

#[derive(Default)]
pub(super) struct WeatherState {
    remembered: Option<String>,
    query: Option<String>,
    highlight: Option<usize>,
    scroll: ScrollHandle,
}

impl WeatherState {
    pub(super) fn dismiss(&mut self) {
        self.query = None;
        self.highlight = None;
        self.scroll = ScrollHandle::new();
    }
}

pub(super) fn widget(weather: &Value) -> bool {
    enabled(weather, "badge") && (enabled(weather, "widget") || weather["mode"] == "live")
}
fn active(weather: &Value) -> bool {
    weather["mode"] == "live" || widget(weather)
}
fn change(weather: &mut Value, edit: impl FnOnce(&mut Value)) {
    let before = active(weather);
    edit(weather);
    if !before && active(weather) && weather["place"].is_null() {
        weather["auto_locate"] = json!(true);
    }
}

fn place(weather: &mut Value, value: Value) {
    if !value.is_null() && weather["mode"] == "live" && enabled(weather, "badge") {
        weather["widget"] = json!(true);
    }
    weather["place"] = value;
    weather["auto_locate"] = json!(false);
}

fn query(value: &str) -> String {
    value.trim().replace('，', ",")
}

fn next_match(previous: Option<usize>, key: &str, count: usize) -> usize {
    match key {
        "home" => 0,
        "end" => count - 1,
        "up" => previous.map_or(count - 1, |i| (i + count - 1) % count),
        _ => previous.map_or(0, |i| (i + 1) % count),
    }
}

enum Destination {
    Coords(Value),
    Search(String),
}
fn parse(value: &str) -> Result<Destination, &'static str> {
    let clean = query(value);
    if let Some((lat, lon)) = clean.split_once(',')
        && let (Ok(lat), Ok(lon)) = (lat.trim().parse::<f64>(), lon.trim().parse::<f64>())
    {
        if !(-90.0..=90.).contains(&lat) || !(-180.0..=180.).contains(&lon) {
            return Err("纬度范围为 ±90°，经度范围为 ±180°");
        }
        return Ok(Destination::Coords(
            json!({"name":"自定义地点","lat":lat,"lon":lon}),
        ));
    }
    if !(2..=80).contains(&clean.chars().count()) || clean.chars().any(char::is_control) {
        return Err("请输入 2 到 80 个字的城市名或邮政编码");
    }
    Ok(Destination::Search(clean))
}

fn reading(status: &Value, using: bool, has_name: bool) -> String {
    if !using {
        return if has_name {
            "手动选择"
        } else {
            "实况和小工具按 IP 定位 · ipwho.is / Open-Meteo"
        }
        .into();
    }
    let error = text_at(status, "error", "");
    if !error.is_empty() {
        return error.to_owned();
    }
    if enabled(status, "locating") {
        return "正在按 IP 定位…".into();
    }
    if enabled(status, "busy") {
        return "正在获取天气…".into();
    }
    let current = &status["current"];
    let Some(deg) = current["temperature"].as_f64() else {
        return if has_name {
            "点刷新获取天气"
        } else {
            "查找城市或使用 IP 定位"
        }
        .into();
    };
    let mut parts = vec![format!("{:.0}°C {}", deg, text_at(current, "label", ""))];
    if let (Some(a), Some(b)) = (current["min"].as_f64(), current["max"].as_f64()) {
        parts.push(format!("{a:.0}° – {b:.0}°"));
    }
    if let Some(at) = status["updatedAt"]
        .as_i64()
        .and_then(|v| chrono::DateTime::from_timestamp(v, 0))
    {
        parts.push(at.with_timezone(&chrono::Local).format("%H:%M").to_string());
    }
    if enabled(status, "stale") {
        parts.push("缓存".into());
    }
    parts.join(" · ")
}

impl House {
    pub(super) fn wp_weather_state(&mut self) {
        let mode = text_at(&self.state["prefs"]["wallpaper"]["weather"], "mode", "theme");
        if KINDS.iter().any(|(k, _)| *k == mode) {
            self.wallpaper.weather.remembered = Some(mode.to_owned());
        }
    }

    pub(super) fn wp_weather_change(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut Value)) {
        self.wp_edit(false, cx, |o| change(&mut o["weather"], edit));
    }

    fn wp_place(&mut self, value: Value, window: &mut Window, cx: &mut Context<Self>) {
        self.wallpaper.weather.dismiss();
        if self.has_field(CITY) {
            self.set_value(CITY, "", window, cx);
        }
        self.wp_weather_change(cx, |w| place(w, value));
    }

    fn wp_locate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.wallpaper.weather.dismiss();
        if self.has_field(CITY) {
            self.set_value(CITY, "", window, cx);
        }
        let weather = &self.wp_options()["weather"];
        if active(weather) && enabled(weather, "auto_locate") && weather["place"].is_null() {
            self.send("weather.locate", json!({}));
            cx.notify();
        } else {
            self.wp_weather_change(cx, |w| {
                if !active(w) {
                    w["badge"] = json!(true);
                    w["widget"] = json!(true);
                }
                w["place"] = Value::Null;
                w["auto_locate"] = json!(true);
            });
        }
    }

    #[cfg(debug_assertions)]
    pub(in crate::house) fn sample_results(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_value(CITY, "海风", window, cx);
        self.focus_field(CITY, window, cx);
        cx.defer_in(window, |this, _, cx| {
            let cities: Vec<_> = (1..=7)
                .map(|i| json!({"name":format!("海风站 {i} · 海岸"), "lat":21.0+i as f64,"lon":110.0}))
                .collect();
            this.wallpaper.weather.query = Some("海风".into());
            this.state["weather"]["query"] = json!("海风");
            this.state["weather"]["results"] = json!(cities);
            cx.notify();
        });
    }
    fn wp_search_results(&self, cx: &App) -> &[Value] {
        let weather = &self.state["weather"];
        if !self.has_field(CITY) || weather["searching"] == true {
            return &[];
        }
        let typed = query(&self.value(CITY, cx));
        if self.wallpaper.weather.query.as_deref() != Some(typed.as_str()) || weather["query"] != typed {
            return &[];
        }
        weather["results"].as_array().map_or(&[], Vec::as_slice)
    }

    pub(super) fn wp_city_event(&mut self, event: &str, window: &mut Window, cx: &mut Context<Self>) {
        if event == "input" {
            self.wallpaper.weather.dismiss();
            cx.notify();
            return;
        }
        if let Some(index) = self.wallpaper.weather.highlight
            && let Some(city) = self.wp_search_results(cx).get(index).cloned()
        {
            self.wp_place(city, window, cx);
            return;
        }
        match parse(&self.value(CITY, cx)) {
            Ok(Destination::Coords(coords)) => self.wp_place(coords, window, cx),
            Ok(Destination::Search(text)) => {
                self.wallpaper.weather.dismiss();
                self.wallpaper.weather.query = Some(text.clone());
                self.send("weather.search", json!({"query":text}));
                cx.notify();
            }
            Err(note) => self.toast(note, cx),
        }
    }

    fn wp_city_popup(
        &self,
        status: &Value,
        width: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let p = self.theme;
        let q = query(&self.value(CITY, cx));
        if self.wallpaper.weather.query.as_deref() != Some(q.as_str())
            || status["query"] != q
            || enabled(status, "searching")
        {
            return None;
        }
        let results = self.wp_search_results(cx);
        let error = text_at(status, "searchError", "");
        let notice = if !error.is_empty() {
            Some(error)
        } else if results.is_empty() {
            Some("没有找到匹配城市，请换个名称或输入坐标。")
        } else {
            None
        };
        let limit = px(170.).min(window.viewport_size().height * 0.34);
        let mut menu = col()
            .id("wall-lookup-list")
            .w(px(width))
            .max_h(limit)
            .overflow_y_scroll()
            .track_scroll(&self.wallpaper.weather.scroll)
            .occlude()
            .bg(p.surface)
            .border_1()
            .border_color(p.soft_line())
            .rounded(px(8.))
            .shadow_md()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.wallpaper.weather.dismiss();
                cx.notify();
            }));
        if let Some(msg) = notice {
            menu = menu.child(
                hint(p, msg.to_owned())
                    .flex_none()
                    .p(px(8.))
                    .text_color(if error.is_empty() { p.link } else { p.red }),
            );
        } else {
            for (i, place) in results.iter().enumerate() {
                let data = place.clone();
                let name = text_at(place, "name", "").to_owned();
                let coords = format!(
                    "{:.2}, {:.2}",
                    data["lat"].as_f64().unwrap_or_default(),
                    data["lon"].as_f64().unwrap_or_default()
                );
                menu = menu.child(
                    row()
                        .id(SharedString::from(format!("wall-result-{i}")))
                        .role(gpui::Role::Button)
                        .aria_label(SharedString::from(name.clone()))
                        .w_full()
                        .h(px(31.))
                        .flex_none()
                        .px(px(8.))
                        .gap(px(7.))
                        .cursor_pointer()
                        .when(i > 0, |d| d.border_t_1().border_color(rule(p)))
                        .when(self.wallpaper.weather.highlight == Some(i), |d| d.bg(p.selection))
                        .hover(move |s| s.bg(p.selection))
                        .child(label(name.clone()).text_size(px(12.)).flex_1().truncate())
                        .child(hint(p, coords).text_size(px(10.)).flex_none())
                        .tooltip(move |window, cx| Tooltip::new(name.clone()).build(window, cx))
                        .on_click(
                            cx.listener(move |this, _, window, cx| this.wp_place(data.clone(), window, cx)),
                        ),
                );
            }
        }
        // Attach to the input row, not the root scroll pane. This floats
        // above it, flips below near the window edge, and never reflows the grid.
        let target = gpui::Bounds::new(point(px(0.), px(0.)), size(px(width), px(30.)));
        Some(
            gpui::deferred(
                gpui::anchored()
                    .position_mode(gpui::AnchoredPositionMode::Local)
                    .anchor(gpui::Anchor::BottomLeft)
                    .attach(target, gpui::Anchor::TopLeft)
                    .offset(point(px(0.), px(-5.)))
                    .child(menu),
            )
            .with_priority(1)
            .into_any_element(),
        )
    }

    fn wp_weather_query(&mut self, status: &Value, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let cols = Columns::new(self.content_width(window));
        let input = self.field(CITY, "", "城市、拼音或经纬度", window, cx);
        let count = self.wp_search_results(cx).len();
        let searching = enabled(status, "searching");
        let locating = enabled(status, "locating");
        let condition = &self.wp_options()["weather"];
        let ip = active(condition) && enabled(condition, "auto_locate") && condition["place"].is_null();
        let search = btn(p, "wall-lookup", if searching { "查找中" } else { "查找" })
            .w(px(if cols.narrow { 46. } else { 50. }))
            .h(px(30.))
            .px(px(2.))
            .when_else(
                searching,
                |d| d.opacity(0.66).cursor(gpui::CursorStyle::Arrow),
                |d| {
                    d.on_click(cx.listener(|this, _, w, cx| {
                        this.focus_field(CITY, w, cx);
                        this.wp_city_event("submit", w, cx);
                    }))
                },
            );
        let locate = btn(p, "wall-ip", "")
            .aria_label("IP 定位")
            .w(px(if cols.narrow { 58. } else { 76. }))
            .h(px(30.))
            .px(px(2.))
            .gap_0()
            .when(ip, |d| d.bg(p.selection).text_color(p.link))
            .when(!cols.narrow, |d| {
                d.child(icon("locate", 14., if ip { p.link } else { p.ink }))
            })
            .child(div().when(!cols.narrow, |d| d.ml(px(4.))).child(if locating {
                "定位中"
            } else {
                "IP 定位"
            }))
            .tooltip(|window, cx| Tooltip::new("使用 ipwho.is 按公网 IP 估算城市").build(window, cx))
            .when_else(
                locating,
                |d| d.opacity(0.66).cursor(gpui::CursorStyle::Arrow),
                |d| d.on_click(cx.listener(|this, _, w, cx| this.wp_locate(w, cx))),
            );
        let popup = self.wp_city_popup(status, cols.inner(), window, cx);
        col()
            .relative()
            .h(px(30.))
            .flex_none()
            .child(
                row()
                    .w_full()
                    .h_full()
                    .gap(px(5.))
                    .child(div().flex_1().min_w_0().child(input))
                    .child(search)
                    .child(locate)
                    .capture_key_down(cx.listener(move |this, e: &gpui::KeyDownEvent, window, cx| {
                        let key = e.keystroke.key.as_str();
                        let state = &mut this.wallpaper.weather;
                        if state.query.is_none() {
                            return;
                        }
                        match key {
                            "escape" | "tab" => {
                                state.dismiss();
                                cx.notify();
                                if key == "tab" {
                                    return;
                                }
                            }
                            "down" | "up" | "home" | "end" if count > 0 => {
                                let index = next_match(state.highlight, key, count);
                                state.highlight = Some(index);
                                state.scroll.scroll_to_item(index);
                                cx.notify();
                            }
                            "enter" if state.highlight.is_some() && count > 0 => {
                                this.wp_city_event("submit", window, cx)
                            }
                            _ => return,
                        }
                        window.prevent_default();
                        cx.stop_propagation();
                    })),
            )
            .when(self.wallpaper.weather.query.is_some() && popup.is_none(), |d| {
                d.on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.wallpaper.weather.dismiss();
                    cx.notify();
                }))
            })
            .children(popup)
    }
    fn wp_current(&self, condition: &Value, status: &Value, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let using = active(condition);
        let ip = using && enabled(condition, "auto_locate") && condition["place"].is_null();
        let name = text_at(
            &condition["place"],
            "name",
            if ip { text_at(status, "place", "") } else { "" },
        );
        let title = if !name.is_empty() {
            if ip {
                format!("{name} · IP")
            } else {
                name.to_string()
            }
        } else if enabled(status, "locating") {
            "正在定位…".into()
        } else {
            "未选择城市".into()
        };
        let detail = reading(status, using, !name.is_empty());
        let text = col()
            .id("wall-current-reading")
            .min_w_0()
            .flex_1()
            .child(
                label(title.clone())
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .truncate(),
            )
            .child(
                hint(p, detail.clone())
                    .text_size(px(11.))
                    .line_height(px(16.))
                    .truncate()
                    .when(using && !text_at(status, "error", "").is_empty(), |d| {
                        d.text_color(p.warning)
                    }),
            )
            .tooltip(move |w, cx| {
                Tooltip::new(format!("{title}  {detail}"))
                    .max_w(px(440.))
                    .build(w, cx)
            });
        let action = |id: &'static str, glyph: &'static str, label: &'static str| {
            icon_btn(p, id, glyph)
                .w(px(26.))
                .h(px(28.))
                .p_0()
                .aria_label(label)
                .bg(Hsla::transparent_black())
                .border_color(Hsla::transparent_black())
                .tooltip(move |window, cx| Tooltip::new(label).build(window, cx))
        };
        row()
            .w_full()
            .h(px(46.))
            .mt(px(3.))
            .gap(px(2.))
            .flex_none()
            .child(text)
            .when(using && !name.is_empty(), |r| {
                r.child(action("wall-weather-refresh", "refresh", "刷新天气").when_else(
                    enabled(status, "busy"),
                    |b| b.opacity(0.55).cursor(gpui::CursorStyle::Arrow),
                    |b| b.on_click(cx.listener(|this, _, _, _| this.send("weather.refresh", json!({})))),
                ))
            })
            .when(!name.is_empty() || ip, |r| {
                r.child(
                    action("wall-weather-clear", "x", "移除地点")
                        .on_click(cx.listener(|this, _, window, cx| this.wp_place(Value::Null, window, cx))),
                )
            })
            .child(
                action("wall-weather-source", "info", "天气数据来源").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.toast(
                            "IP 定位由 ipwho.is 提供，城市查询和天气数据来自 Open-Meteo 与 GeoNames。",
                            cx,
                        )
                    },
                )),
            )
    }

    pub(super) fn wp_conditions(
        &mut self,
        options: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.theme;
        let w = &options["weather"];
        let status = self.state["weather"].clone();
        let mode = text_at(w, "mode", "theme");
        let custom = KINDS.iter().any(|(k, _)| *k == mode);
        let source = if custom { "custom" } else { mode };
        let columns = Columns::new(self.content_width(window));
        let clocks = row()
            .w_full()
            .h(px(30.))
            .mt(px(11.))
            .mb(px(12.))
            .gap(px(if columns.narrow { 5. } else { 10. }))
            .children(
                [
                    ("season", "季节", SEASONS.as_slice()),
                    ("time", "时段", TIMES.as_slice()),
                ]
                .into_iter()
                .map(|(key, name, items)| {
                    let select = self.select(
                        &format!("wallpaper.{key}"),
                        text_at(w, key, items[0].0),
                        choices(items),
                        window,
                        cx,
                        move |this, value, _, cx| this.wp_weather_change(cx, |w| w[key] = json!(value)),
                    );
                    row()
                        .gap(px(if columns.narrow { 3. } else { 5. }))
                        .flex_1()
                        .min_w_0()
                        .child(
                            label(name)
                                .flex_none()
                                .text_size(px(if columns.narrow { 11. } else { 12. })),
                        )
                        .child(div().flex_1().min_w_0().child(select))
                }),
            );
        let sources = self
            .liquid_tabs(
                segmented(p).h(px(32.)).w_full().gap(px(5.)),
                "weather-mode",
                match source {
                    "auto" => 1,
                    "custom" => 2,
                    "live" => 3,
                    _ => 0,
                },
                cx,
            )
            .children(
                [
                    ("theme", "原景"),
                    ("auto", "自动"),
                    ("custom", "自选"),
                    ("live", "实况"),
                ]
                .into_iter()
                .map(|(key, text)| {
                    segment(p, format!("wall-mode-{key}"), text, key == source)
                        .flex_1()
                        .min_w_0()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let next = if key == "custom" {
                                this.wallpaper
                                    .weather
                                    .remembered
                                    .clone()
                                    .unwrap_or_else(|| "clear".into())
                            } else {
                                key.into()
                            };
                            this.wp_weather_change(cx, |w| w["mode"] = json!(next));
                        }))
                }),
            );
        let rep = text_at(&status["atmosphere"], "kind", "");
        let kinds = if let Some(index) = KINDS.iter().position(|(value, _)| *value == mode) {
            self.liquid_tabs(row(), "weather-kind", index, cx)
        } else {
            row()
        };
        let kinds = kinds
            .w_full()
            .h(px(53.))
            .mt(px(10.))
            .mb(px(6.))
            .gap(px(if columns.narrow { 3. } else { 4. }))
            .children(KINDS.into_iter().map(|(key, caption)| {
                let on = matches!(source, "live" | "auto") && rep == key;
                let selected = mode == key;
                control(p, format!("wall-kind-{key}"))
                    .role(gpui::Role::Tab)
                    .rounded(px(7.))
                    .child(caption)
                    .aria_label(caption)
                    .aria_selected(selected)
                    .relative()
                    .flex_1()
                    .flex_col_reverse()
                    .min_w_0()
                    .h_full()
                    .gap(px(3.))
                    .text_size(px(11.))
                    .line_height(px(16.))
                    .p_0()
                    .border_1()
                    .bg(if selected {
                        gpui::transparent_black()
                    } else {
                        p.field.opacity(0.54)
                    })
                    .border_color(if selected { p.link } else { p.soft_line() })
                    .text_color(if selected { p.link } else { p.ink })
                    .when(selected, |d| d.font_weight(FontWeight::SEMIBOLD))
                    .hover(move |d| d.border_color(p.link))
                    .active(move |d| d.bg(p.selection))
                    .child(glyph(
                        key,
                        if columns.narrow { 17. } else { 20. },
                        choice_ink(key, p),
                    ))
                    .when(on, |t| {
                        t.child(
                            div()
                                .absolute()
                                .bottom_0()
                                .left(relative(0.09))
                                .w(relative(0.82))
                                .h(px(2.))
                                .rounded_full()
                                .bg(p.link),
                        )
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.wallpaper.weather.remembered = Some(key.into());
                        this.wp_weather_change(cx, |w| w["mode"] = json!(key));
                    }))
            }));
        let toggle_line = |d: Div| d.h(px(37.)).border_t_1().border_color(rule(p));
        col()
            .h(px(BODY))
            .child(clocks)
            .child(sources)
            .child(kinds)
            .child(toggle_line(self.wp_toggle(
                "badge",
                "天气小工具",
                widget(w),
                cx,
                |this, on, cx| {
                    this.wp_weather_change(cx, |w| {
                        w["badge"] = json!(on);
                        w["widget"] = json!(on);
                    })
                },
            )))
            .child(toggle_line(self.wp_toggle(
                "sync",
                "同步到小屋的海上电车",
                enabled(options, "sync_weather"),
                cx,
                |this, on, cx| this.wp_edit(false, cx, |o| o["sync_weather"] = json!(on)),
            )))
            .child(
                col()
                    .pt(px(9.))
                    .pb(px(4.))
                    .border_t_1()
                    .border_color(rule(p))
                    .child(self.wp_weather_query(&status, window, cx))
                    .child(self.wp_current(w, &status, cx)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn first_use_discloses_ip_location_before_enabling_the_widget() {
        let detail = reading(&json!({}), false, false);
        for text in ["IP", "ipwho.is", "Open-Meteo"] {
            assert!(detail.contains(text));
        }
    }
    #[test]
    fn city_list_wraps_both_directions_and_can_jump() {
        assert_eq!(next_match(None, "up", 10), 9);
        assert_eq!(next_match(Some(9), "down", 10), 0);
        assert_eq!(next_match(Some(3), "end", 10), 9);
        assert_eq!(next_match(Some(4), "home", 10), 0);
        assert_eq!(next_match(Some(0), "up", 1), 0);
    }
    #[test]
    fn coordinates_bypass_city_search_and_reject_non_geographic_values() {
        let Ok(Destination::Coords(city)) = parse(" 29.56， 106.55 ") else {
            panic!("coordinate pair")
        };
        assert_eq!(city["lat"], 29.56);
        assert_eq!(city["lon"], 106.55);
        assert!(parse("91,120").is_err());
        assert!(parse("0, -181").is_err());
        assert!(parse("NaN,90").is_err());
        assert!(matches!(parse("重庆"), Ok(Destination::Search(_))));
    }

    #[test]
    fn location_selection_and_correction_preserve_forecast_preferences() {
        let mut w = json!({"mode":"auto","place":null,"badge":true,"widget":false,"auto_locate":false});
        change(&mut w, |w| w["season"] = json!("autumn"));
        assert!(!enabled(&w, "auto_locate"));
        change(&mut w, |w| w["mode"] = json!("live"));
        assert!(enabled(&w, "auto_locate"));
        let selected = json!({"name":"重庆","lat":29.56,"lon":106.55});
        place(&mut w, selected.clone());
        assert_eq!(w["place"], selected);
        assert!(!enabled(&w, "auto_locate"));
        assert!(widget(&w));
        place(&mut w, Value::Null);
        assert!(!enabled(&w, "auto_locate"));
        assert!(active(&w));
    }
}
