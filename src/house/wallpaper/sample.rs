//! The example is deliberately self-contained. It never reads the desktop's
//! files, previews or icon cache. All dimensions scale with the work area.
use super::*;
use chrono::Timelike;
use gpui::{linear_color_stop, linear_gradient};

fn value(v: &Value, key: &str, default: f32) -> f32 {
    v[key].as_f64().map_or(default, |n| n as f32)
}

fn scene_tint(id: &str, air: &Value) -> u32 {
    let night = 0x202f4b;
    let dusk = 0xffeed8;
    let day = 0xffffff;
    if id == "abyss" || air["kind"] == "storm" || value(air, "storm", 0.) > 0.5 {
        return night;
    }
    match text_at(air, "time", "scene") {
        "clock" => {
            let h = chrono::Local::now().num_seconds_from_midnight() as f32 / 3600.;
            if !(5.65..18.7).contains(&h) {
                night
            } else if !(7.2..16.4).contains(&h) {
                dusk
            } else {
                day
            }
        }
        "night" => night,
        "dawn" | "sunset" => dusk,
        "scene" if matches!(id, "sea-train-night" | "star-train" | "xiaoke") => night,
        _ => day,
    }
}

fn swatch(style: &Value, id: &str, air: &Value) -> (Hsla, Hsla) {
    let tone = groups::parse_color(text_at(style, "tint", "auto")).unwrap_or_else(|| scene_tint(id, air));
    let rgb_value = rgb(tone);
    let light = rgb_value.r * 0.299 + rgb_value.g * 0.587 + rgb_value.b * 0.114;
    let ink = if light < 140. / 255. { 0xf7fbff } else { 0x182948 };
    (rgb_value.into(), rgb(ink).into())
}

fn gradient(first: Hsla, last: Hsla) -> gpui::Background {
    linear_gradient(140., linear_color_stop(first, 0.), linear_color_stop(last, 1.))
}

// GPUI has no backdrop-filter. A tinted gradient and concentric highlights
// approximate the desktop's glass without copying an animated scene each frame.
fn material(style: &Value, tone: Hsla, scale: f32, radius: f32) -> Div {
    let face = div().absolute().inset_0().rounded(px(radius));
    let kind = text_at(style, "material", "liquid");
    if kind == "solid" {
        return face.bg(tone);
    }
    let opacity = 1. - value(style, "transparency", 100.) / 100.;
    let haze = value(style, "blur", 0.) / 24.;
    let bend = if kind == "liquid" {
        value(style, "bend", 100.) / 100.
    } else {
        0.
    };
    let first = tone
        .blend(Hsla::white().opacity(0.14 * bend))
        .opacity((opacity + 0.25 * haze + 0.14 * bend * opacity).min(1.));
    let last = tone.opacity((opacity + 0.08 * haze).min(1.));
    let mut surface = face
        .bg(gradient(first, last))
        .border_1()
        .border_color(Hsla::white().opacity((0.08 + bend * 0.2) * opacity));
    if bend > 0. {
        let rim = (scale * 4. * bend).clamp(0.5, 5.);
        surface = surface
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(radius))
                    .border(px(rim))
                    .border_color(Hsla::white().opacity((0.03 + 0.10 * bend) * opacity)),
            )
            .child(
                div()
                    .absolute()
                    .inset(px(rim))
                    .rounded(px((radius - rim).max(0.)))
                    .border_1()
                    .border_color(tone.blend(Hsla::black().opacity(0.5)).opacity(0.07 * bend)),
            );
    }
    surface
}

const ITEMS: [&str; 6] = ["浏览器", "相册", "旅行", "文稿", "音乐", "便笺"];

fn sample_icon(index: usize, d: f32) -> Div {
    let body = div()
        .relative()
        .size(px(d))
        .rounded(px(0.23 * d))
        .flex()
        .items_center()
        .justify_center()
        .shadow(vec![gpui::BoxShadow {
            color: rgba(0x19284422).into(),
            offset: point(px(0.), px(0.065 * d)),
            blur_radius: px(0.13 * d),
            spread_radius: px(0.),
            inset: false,
        }]);
    let colors = |a, b| gradient(rgb(a).into(), rgb(b).into());
    match index{
        0=>body.bg(colors(0x45d8b2,0x1369df)).rounded_full()
            .child(div().absolute().top(px(0.37*d)).left(px(0.39*d)).size(px(0.44*d)).rounded_full().bg(Hsla::white())),
        1=>body.bg(colors(0x73dcff,0x4178c9))
            .child(svg().data(br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M0 22 9 5 13 13 17 9 24 22Z"/></svg>"#)
                .size(px(0.78*d)).text_color(Hsla::white())),
        2=>div().relative().size(px(d))
            .child(div().absolute().top(px(d*0.08)).w(px(d*0.51)).h(px(d*0.24)).rounded(px(d*0.06)).bg(rgb(0xffe8a0)))
            .child(body.absolute().top(px(d*0.19)).w_full().h(px(d*0.72)).rounded(px(d*0.09)).bg(colors(0xffe297,0xf7b540))),
        3=>body.bg(Hsla::white()).children((1..5).map(|n|div().absolute().top(px(d*n as f32/5.))
            .w_full().h(px((d*0.045).max(0.55))).bg(rgb(0x8abbea)))),
        4=>body.bg(colors(0xff93ad,0xee4277))
            .child(svg().data(br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M11 2v14c-4-1-8 2-7 5s9 2 9-3V8q8 1 5 9 5-7-1-11L12 2Z"/></svg>"#)
                .size(px(0.82*d)).text_color(Hsla::white())),
        _=>body.bg(linear_gradient(180.,linear_color_stop(rgb(0xf9c337),0.21),linear_color_stop(rgb(0xfff6cc),0.24))),
    }
}

fn tiles(style: &Value, stage: geometry::Stage, ink: Hsla) -> Div {
    let s = stage.scale;
    let icon_size = value(style, "icon", 46.);
    let text_size = value(style, "text", 12.);
    let tile = (text_size * 5. + 20.).max(icon_size + 36.);
    let row_height = icon_size + 16. + (text_size + 4.) * 2. + 2.;
    let count = ((stage.rect.w - 18.) / (tile + 2.)).floor().max(1.) as usize;
    let mut grid = div().absolute().inset_0().overflow_hidden();
    for (i, label) in ITEMS.into_iter().enumerate() {
        let top = 54. + row_height * (i / count) as f32;
        if top >= stage.rect.h {
            break;
        }
        let x = 10. + (i % count) as f32 * (tile + 2.);
        let dim = icon_size * s;
        let item = col()
            .absolute()
            .left(px(x * s))
            .top(px(top * s))
            .w(px(tile * s))
            .items_center()
            .gap(px(4. * s))
            .child(sample_icon(i, dim))
            .when(text_size * s >= 3.6, |d| {
                d.child(
                    div()
                        .text_size(px(text_size * s))
                        .line_height(px((text_size + 4.) * s))
                        .text_color(ink)
                        .whitespace_nowrap()
                        .child(label),
                )
            });
        grid = grid.child(item);
    }
    grid
}

pub(super) fn draw(id: &str, air: &Value, style: &Value, stage: geometry::Stage) -> Div {
    let s = stage.scale;
    let r = stage.rect;
    let radius = value(style, "radius", 10.).min(r.w * 0.5).min(r.h * 0.5) * s;
    let (tone, ink) = swatch(style, id, air);
    let mut area = div()
        .absolute()
        .left(px(r.x * s))
        .top(px(r.y * s))
        .w(px(r.w * s))
        .h(px(r.h * s))
        .rounded(px(radius))
        .overflow_hidden()
        .when(
            text_at(style, "material", "liquid") == "solid" || value(style, "transparency", 100.) < 100.,
            |d| {
                let density = if style["material"] == "solid" {
                    1.
                } else {
                    1. - value(style, "transparency", 100.) / 100.
                };
                d.shadow(vec![gpui::BoxShadow {
                    color: rgba(0x17254133).opacity(density).into(),
                    inset: false,
                    offset: point(px(0.), px(4. * s)),
                    blur_radius: px(10. * s),
                    spread_radius: px(-2. * s),
                }])
            },
        )
        .child(material(style, tone, s, radius));
    if s < 0.17 {
        return area;
    }
    let playful = enabled(style, "playful");
    let header = row()
        .absolute()
        .top_0()
        .left_0()
        .w_full()
        .h(px(46. * s))
        .gap(px(10. * s))
        .px(px(18. * s))
        .text_color(ink)
        .text_size(px(12. * s))
        .line_height(px(20. * s))
        .child(
            div()
                .flex_1()
                .text_size(px(if playful { 18. * s } else { 15. * s }))
                .when_else(
                    playful,
                    |d| d.font_family("KaiTi"),
                    |d| d.font_weight(FontWeight::SEMIBOLD),
                )
                .child("常用"),
        )
        .when(enabled(style, "count"), |d| d.child("6"))
        .child(icon("ellipsis", 17. * s, ink));
    area = area.child(header).child(tiles(style, stage, ink));
    area
}
