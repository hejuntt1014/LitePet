use super::geometry::Stage;
use super::*;

fn stand(width: f32) -> AnyElement {
    // Two mirrored gradients meet under the middle of the display.
    gpui::canvas(
        |_, _, _| (),
        |bounds, (), window, _| {
            for (right, edge) in [(false, 0xa7b0bd), (true, 0xbac0cb)] {
                let pt = |x: f32, y: f32| {
                    point(
                        bounds.left() + bounds.size.width * if right { 1. - x } else { x },
                        bounds.top() + bounds.size.height * y,
                    )
                };
                let mut body = gpui::PathBuilder::fill();
                body.move_to(pt(0.5, 0.));
                for (x, y) in [(0.34, 0.), (0.3, 0.7), (0.01, 0.89), (0., 1.), (0.5, 1.)] {
                    body.line_to(pt(x, y));
                }
                body.close();
                if let Ok(path) = body.build() {
                    window.paint_path(
                        path,
                        gpui::linear_gradient(
                            if right { 270. } else { 90. },
                            gpui::linear_color_stop(rgb(edge), 0.),
                            gpui::linear_color_stop(rgb(0xdee3ec), 1.),
                        ),
                    );
                }
            }
        },
    )
    .w(px(width * 0.27))
    .h(px(20.))
    .flex_none()
    .into_any_element()
}

fn bezel(width: f32, height: f32, scene: impl IntoElement) -> Div {
    let ring = gpui::BoxShadow {
        color: rgba(0x0609143b).into(),
        offset: point(px(0.), px(0.)),
        spread_radius: px(1.),
        blur_radius: px(0.),
        inset: false,
    };
    let shadow = gpui::BoxShadow {
        color: rgba(0x0b0d1b20).into(),
        offset: point(px(0.), px(7.)),
        spread_radius: px(0.),
        blur_radius: px(18.),
        inset: false,
    };
    div()
        .relative()
        .w(px(width + 10.))
        .h(px(height + 10.))
        .rounded(px(9.))
        .p(px(5.))
        .bg(rgb(0x282838))
        .flex_none()
        .shadow(vec![ring, shadow])
        .child(scene)
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(9.))
                .border(px(5.))
                .border_color(rgb(0x282838)),
        )
}

fn taskbar(width: f32, height: f32) -> Div {
    let diameter = width * 0.018;
    let apps = [0x2189ee, 0xf7be50, 0x42bdbb, 0x8f77dd, 0x5186e1];
    row()
        .absolute()
        .w_full()
        .bottom_0()
        .h(px(height))
        .justify_center()
        .gap(px(width * 0.013))
        .bg(rgba(0xeef1f9b8))
        .children(apps.into_iter().enumerate().map(|(i, fill)| {
            div().size(px(diameter)).bg(rgb(fill)).rounded(px(diameter
                * match i {
                    0 => 0.,
                    2 => 0.5,
                    _ => 0.22,
                }))
        }))
        .child(
            div()
                .absolute()
                .right(px(width * 0.012))
                .h(px(height * 0.35))
                .w(px(width * 0.04))
                .border_t_1()
                .border_b_1()
                .border_color(rgb(0x8999af)),
        )
}

fn badge_position(view: [f32; 2], size: [f32; 2], corner: f32, group: Option<geometry::Rect>) -> [f32; 2] {
    let [width, height] = view;
    let [w, h] = size;
    let gap = (width * 0.024).min(16.);
    let x = width - gap - w;
    let mut candidates = vec![[x - corner, gap], [x, gap + corner]];
    if let Some(r) = group {
        candidates.extend([[r.x - gap - w, gap], [x, r.y + r.h + gap], [x, height - gap - h]]);
        candidates.retain(|&[x, y]| {
            x + w + gap <= r.x || x >= r.x + r.w + gap || y + h + gap <= r.y || y >= r.y + r.h + gap
        });
    }
    candidates
        .into_iter()
        .find(|&[x, y]| x >= 0. && y + h <= height && (x + w <= width - corner || y >= corner))
        .unwrap_or([x - corner, gap])
}

struct Observation<'a> {
    kind: &'a str,
    city: SharedString,
    temperature: SharedString,
    forecast: SharedString,
    source: SharedString,
}

fn degree(value: f64) -> String {
    // Round like the desktop widget, including negatives close to zero.
    format!("{}°", (value + 0.5).floor() as i32)
}

fn observation<'a>(weather: &Value, status: &'a Value) -> Option<Observation<'a>> {
    if !weather::widget(weather) {
        return None;
    }
    let current = &status["current"];
    let temp = current["temperature"].as_f64()?;
    let min = current["min"].as_f64()?;
    let max = current["max"].as_f64()?;
    let city = text_at(&weather["place"], "name", text_at(status, "place", ""));
    if city.is_empty() || status["place"].as_str().is_some_and(|p| p != city) {
        return None;
    }
    let city = city.split([',', '，', '·']).next()?.trim();
    let mut credits = Vec::new();
    if enabled(status, "stale") {
        credits.push("缓存");
    }
    if let Some(time) = text_at(current, "time", "")
        .split_once('T')
        .and_then(|(_, s)| s.get(..5))
    {
        credits.push(time);
    }
    credits.push("Open-Meteo");
    Some(Observation {
        kind: text_at(current, "kind", "cloud"),
        city: city.to_owned().into(),
        temperature: degree(temp).into(),
        forecast: format!(
            "{}　{} – {}",
            text_at(current, "label", ""),
            degree(min),
            degree(max)
        )
        .into(),
        source: credits.join(" · ").into(),
    })
}

fn weather_ink(kind: &str) -> Hsla {
    rgb(match kind {
        "clear" => 0xffdf87,
        "storm" => 0xffecaa,
        "rain" | "snow" => 0xcff3ff,
        _ => 0xffffff,
    })
    .into()
}

impl Observation<'_> {
    fn layer(&self, s: f32, offset: [f32; 2], shadow: Option<Hsla>) -> Div {
        let text = shadow.unwrap_or_else(Hsla::white);
        let glyph = shadow.unwrap_or_else(|| weather_ink(self.kind));
        let details = col()
            .flex_1()
            .child(
                div()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(14. * s))
                    .line_height(px(20. * s))
                    .child(self.city.clone()),
            )
            .child(
                div()
                    .truncate()
                    .text_size(px(13. * s))
                    .line_height(px(19. * s))
                    .child(self.forecast.clone()),
            )
            .child(
                div()
                    .truncate()
                    .text_size(px(10. * s))
                    .line_height(px(15. * s))
                    .text_color(text.opacity(0.88))
                    .child(self.source.clone()),
            );
        row()
            .absolute()
            .left(px(offset[0]))
            .top(px(offset[1]))
            .size_full()
            .gap(px(15. * s))
            .font_family("Segoe UI")
            .text_color(text)
            .child(
                row()
                    .gap(px(9. * s))
                    .flex_none()
                    .child(weather::glyph(self.kind, 30. * s, glyph))
                    .child(
                        div()
                            .text_size(px(48. * s))
                            .line_height(px(48. * s))
                            .font_weight(FontWeight::SEMIBOLD)
                            .whitespace_nowrap()
                            .child(self.temperature.clone()),
                    ),
            )
            .child(details)
    }
}

fn badge(weather: &Value, status: &Value, view: [f32; 2], corner: f32, stage: Option<Stage>) -> Option<Div> {
    let observation = observation(weather, status)?;
    // The miniature is scaled as one unit, keeping the full three-line stack.
    let s = (view[0] / 720.).clamp(0.5, 1.);
    let [w, h] = [286. * s, 54. * s];
    let [x, y] = badge_position(
        view,
        [w, h],
        corner,
        stage.map(|d| geometry::Rect {
            x: d.rect.x * d.scale,
            y: d.rect.y * d.scale,
            w: d.rect.w * d.scale,
            h: d.rect.h * d.scale,
        }),
    );
    // GPUI has no text-shadow. Offset translucent copies of the same glyphs,
    // leaving every bit of space between the characters transparent.
    let offset = (s * 1.1).max(0.65);
    Some(
        div()
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(w))
            .h(px(h))
            .child(observation.layer(s, [-offset, -offset * 0.4], Some(rgba(0x07173545).into())))
            .child(observation.layer(s, [offset, 0.], Some(rgba(0x07173548).into())))
            .child(observation.layer(s, [0., offset], Some(rgba(0x071735a8).into())))
            .child(observation.layer(s, [0., 0.], None)),
    )
}

impl House {
    fn wp_zoom(&mut self, cx: &mut Context<Self>) {
        if self.wallpaper.groups.drag.is_some() {
            return;
        }
        self.fullscreen("壁纸预览", cx, |house, window, cx| {
            let width = f32::from(window.viewport_size().width).max(1.);
            house.wp_preview(width, true, window, cx)
        });
    }

    pub(super) fn wp_preview(
        &mut self,
        width: f32,
        zoom: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.theme;
        let options = self.wp_options().clone();
        let id = selected(&self.state["prefs"], &options).to_string();
        let name = self
            .wallpaper
            .tiles
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.name.clone())
            .unwrap_or_else(|| {
                match id.as_str() {
                    "pink" => "粉色",
                    "default" => "默认",
                    "paper" => "纸黄",
                    _ => "桌面壁纸",
                }
                .into()
            });
        let editing = self.wallpaper.pane == Pane::Groups;
        let organizer = enabled(&options, "organizer");
        let followed = enabled(&options, "follow");
        let manual = enabled(&options, "enabled") && enabled(&self.state["wallpaper"], "manual");
        let effects = !self.suspended && !manual;
        let mut air = self.state["weather"]["atmosphere"].clone();
        if !air.is_object() {
            air = json!({});
        }
        air["fps"] = json!(if !zoom {
            12
        } else {
            match text_at(&options, "quality", "standard") {
                "eco" => 12,
                "high" => 30,
                _ => 24,
            }
        });
        air["interactive"] = json!(enabled(&options, "interactive"));
        let scene = self.scene_preview(&id, &air, effects, window, cx);
        let column = width;
        let width = if zoom {
            width
        } else {
            (column * 0.98).round() - 10.
        };
        let height = if zoom {
            f32::from(window.viewport_size().height).max(1.)
        } else {
            ((width + 10.) * 9. / 16.).round() - 10.
        };
        let task_height = if zoom { 0. } else { height * 0.06 };
        let groups = &options["groups"];
        let view = [width, height - task_height];
        if self.wallpaper.groups.zoom != zoom {
            self.wallpaper.groups.drag = None;
            self.wallpaper.groups.zoom = zoom;
        }
        let projected = (editing || organizer).then(|| {
            self.wallpaper.groups.drag.map(|d| d.stage).unwrap_or_else(|| {
                Stage::project(
                    view,
                    self.wallpaper.groups.origin.unwrap_or([52., 40.]),
                    self.wallpaper
                        .groups
                        .typed
                        .unwrap_or_else(|| groups::dimensions(groups)),
                    editing,
                )
            })
        });
        let mut corner = if matches!(id.as_str(), "sea-train" | "sea-train-night" | "star-train") {
            (width * 0.13).min(130.)
        } else {
            0.
        };
        if zoom {
            corner = corner.max(50.);
        }
        let mut screen = div()
            .relative()
            .w(px(width))
            .h(px(height))
            .flex_none()
            .when(!zoom, |d| d.rounded(px(4.)))
            .overflow_hidden()
            .bg(p.selection)
            .child(scene)
            .children(
                (self.wallpaper.pane != Pane::Widgets)
                    .then(|| {
                        badge(
                            &options["weather"],
                            &self.state["weather"],
                            view,
                            corner,
                            projected,
                        )
                    })
                    .flatten(),
            );
        if let Some(stage) = projected {
            screen = screen.child(sample::draw(&id, &air, &groups["style"], stage));
            if editing {
                screen = screen.child(self.wp_handles(stage, cx));
            }
        }
        if self.wallpaper.pane == Pane::Widgets {
            screen = screen.child(self.wp_widget_preview(&options, view, cx));
        }
        if !zoom {
            screen = screen.child(taskbar(width, task_height));
        }
        if manual {
            screen = screen.child(
                row()
                    .absolute()
                    .bottom(px(task_height + 8.))
                    .left_2()
                    .bg(rgba(0x15203baa))
                    .rounded_md()
                    .px_2()
                    .py_1()
                    .child(icon("pause", 11., Hsla::white()))
                    .child(hint(p, "已暂停").text_color(Hsla::white())),
            );
        }
        let screen = screen
            .id(if zoom { "wall-large-screen" } else { "wall-screen" })
            .on_click(cx.listener(move |this, e: &gpui::ClickEvent, _, cx| {
                if e.click_count() == 2 {
                    if zoom {
                        this.close_modal(cx);
                    } else {
                        this.wp_zoom(cx);
                    }
                }
            }));
        if zoom {
            return col().w(px(width)).child(screen);
        }
        let detail = if editing {
            "新格子"
        } else if organizer {
            "布局示例"
        } else if followed {
            "跟随外观主题"
        } else {
            "独立壁纸"
        };
        let caption = row()
            .max_w(px(column))
            .mt(px(12.))
            .rounded(px(7.))
            .bg(p.paper)
            .px(px(8.))
            .py(px(3.))
            .gap(px(8.))
            .child(label(name).font_weight(FontWeight::SEMIBOLD).truncate())
            .child(hint(p, detail).text_size(px(11.5)).flex_none())
            .child(
                quiet(p, "wall-enlarge", "")
                    .aria_label("预览")
                    .px(px(4.))
                    .py(px(3.))
                    .min_h(px(24.))
                    .gap_0()
                    .child(icon("eye", 14., p.link))
                    .child(div().ml(px(4.)).child("预览"))
                    .on_click(cx.listener(|this, _, _, cx| this.wp_zoom(cx))),
            );
        col()
            .w(px(column))
            .flex_none()
            .items_center()
            .child(bezel(width, height, screen))
            .child(stand(column))
            .child(caption)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn badge_moves_below_a_group_that_blocks_both_top_slots() {
        let r = geometry::Rect {
            x: 150.,
            y: 8.,
            w: 220.,
            h: 106.,
        };
        let [x, y] = badge_position([420., 218.], [140., 38.], 50., Some(r));
        assert!(x >= 0. && x + 140. <= 420. && y >= r.y + r.h && y + 38. <= 218.);
    }
    #[test]
    fn weather_badge_keeps_the_source_and_observation_time_at_every_width() {
        let mut options = json!({"badge":true,"widget":true});
        let report = json!({"place":"重庆，中国","stale":true,
            "current":{"kind":"rain","label":"小雨","temperature":16.5,"min":-0.4,"max":20.5,"time":"2026-12-29T18:45"}});
        let obs = observation(&options, &report).unwrap();
        assert_eq!(obs.city.as_ref(), "重庆");
        assert_eq!(obs.temperature.as_ref(), "17°");
        assert_eq!(obs.forecast.as_ref(), "小雨　0° – 21°");
        assert_eq!(obs.source.as_ref(), "缓存 · 18:45 · Open-Meteo");
        for width in [310., 430., 680., 1120.] {
            assert!(badge(&options, &report, [width, width * 0.56], 48., None).is_some());
        }
        options["place"] = json!({"name":"成都"});
        assert!(observation(&options, &report).is_none());
        options["badge"] = json!(false);
        options["place"] = Value::Null;
        assert!(observation(&options, &report).is_none());
    }
    #[test]
    fn badge_leaves_the_train_corner_visible() {
        let [x, y] = badge_position([420., 218.], [140., 38.], 50., None);
        assert!(y < 50. && x + 140. < 370.);
    }
}
