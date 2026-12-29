//! Coloured enamel artwork for the navigation rail and caption. Keep a
//! common optical grid, including the compact and dark-window variants.
use super::*;
use gpui::{AnyElement, App, RenderImage, SvgSize, Window, size};
use std::{cell::RefCell, collections::HashMap, sync::Arc};

type BadgeCache = HashMap<(&'static str, u32), Arc<RenderImage>>;
thread_local! {
    static BADGES:RefCell<BadgeCache>=RefCell::default();
}

pub(crate) fn emblem(name: &'static str, side: f32, window: &Window, cx: &App) -> AnyElement {
    macro_rules! badge {
        ($body:literal) => {{
            const SVG:&str=concat!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32" viewBox="0 0 32 32" fill="none" stroke="#492f31" stroke-width="2.15" stroke-linecap="round" stroke-linejoin="round">"##,$body,"</svg>");
            SVG.as_bytes()
        }}
    }
    let art = match name {
        "paw" => badge!(
            r##"<g fill="#ff9b9a">
<ellipse cx="5.5" cy="13" rx="3.05" ry="3.95" transform="rotate(-24 5.5 13)"/>
<ellipse cx="12" cy="7.6" rx="3.1" ry="4.3" transform="rotate(-10 12 7.6)"/>
<ellipse cx="20.3" cy="7.6" rx="3.1" ry="4.3" transform="rotate(10 20.3 7.6)"/>
<ellipse cx="26.5" cy="13" rx="3.05" ry="3.95" transform="rotate(24 26.5 13)"/>
<path d="M16 13.2c4 0 5.7 3.5 8.1 6.3 3.9 4.5 1.1 10-3.6 9.1-1.8-.3-3.1-1.3-4.5-1.3s-2.7 1-4.5 1.3c-4.7.9-7.5-4.6-3.6-9.1C10.3 16.7 12 13.2 16 13.2Z"/></g>
<path fill="#e56579" stroke="none" d="M7.4 23c3.7 4 5.5.9 8.6.9s4.9 3.1 8.6-.9c.9 4.8-3.5 4.9-5.4 3.9-2-1-4.4-1-6.4 0-1.9 1-6.3.9-5.4-3.9Z"/>
<path stroke="#fff1d6" d="M11 20q1-2 3-3M11 7l.1-1M19 7l.2-1"/>"##
        ),
        "brush" => badge!(
            r##"<path fill="#ffb94d" d="M12.9 15.7C16 10.6 25.9.7 28.5 3.4c2.5 2.6-6.2 12.2-12.2 15.9Z"/>
<path fill="#9cdedb" d="m8.9 17.5 5.5-5.5 5.6 5.7-5.3 5.3Z"/>
<path fill="#f77b87" d="M2.6 27.3c5.6-2.4 1.3-8.9 7.6-10.1 4.6-1 7.9 4.7 4.2 8.6-3.1 3.3-7.7 4-11.8 1.5Z"/>
<path fill="#dd506b" stroke="none" d="M5.3 27.3C11 26 12.2 24 15 21c.5 3-4 8-9.7 6.3Z"/>
<path stroke="#fff8e6" d="m19 10 5-4M8.9 21.7l.6-1"/>"##
        ),
        "wallpaper" => badge!(
            r##"<path fill="#f8b65b" d="m13 21-.9 4.5-3.2 1.3c-.9.5-.5 1.9.7 1.9h12.9c1.2 0 1.6-1.4.7-1.9L20 25.5l-.9-4.5Z"/>
<rect x="2.1" y="4" width="27.8" height="19.5" rx="4" fill="#ffedbf"/>
<rect x="5.4" y="7.1" width="21.2" height="13.2" rx="1.6" fill="#8ed3f6" stroke-width="1.5"/>
<circle cx="11" cy="11.5" r="2.5" fill="#ffdf65" stroke="none"/>
<path fill="#43bea3" stroke-width="1.4" d="m5.4 17 5.5-3.2 3.6 2 6.2-5.2 5.9 5.7v2.4q0 1.6-1.6 1.6H7q-1.6 0-1.6-1.6Z"/>
<path stroke="#fff" d="M6.6 5.7h8" stroke-width="1.35"/>"##
        ),
        "chat" => badge!(
            r##"<path fill="#64cfca" d="M3.2 14.8C3.2 8.1 8.6 4 16.3 4c8.5 0 13.2 4.6 13.2 11.1 0 7.4-6.3 11.3-15 10.7l-7.7 3 1.1-5.1q-4.7-3-4.7-8.9Z"/>
<path fill="#a0eddf" stroke="none" d="M4.3 14.4C5 2.2 26 1.9 28.2 14c-1 10-21 11.3-23.9.4"/>
<path stroke="#fff" d="M7.5 10.6q1.7-2.8 6.1-3.2"/>
<path stroke-width="3.2" d="M10.5 15h.2m5.3 0h.2m5.3 0h.2"/>"##
        ),
        "wand" => badge!(
            r##"<path fill="#ad96fb" d="m4 25 12.8-13 3.5 3.5L7.6 28.6q-1.5 1.5-3.4-.4T4 25Z"/>
<path stroke="#fff8df" d="m9 22 3-3" stroke-width="1.5"/>
<path fill="#ffcc45" d="m20.9 2.8 2.7 5.1L29.4 9l-4.1 4.2.6 5.9-5.2-2.8-5.3 2.4.9-5.7-4-4.5 5.9-.7Z"/>
<path stroke="#fff" d="m20.7 7.2-1 2.5-2.2.3"/>
<path stroke="#804e7e" d="M6.4 7v6m-3-3h6m13 12.7v5m-2.5-2.5h5"/>"##
        ),
        "family" => badge!(
            r##"<path fill="#ffb860" d="M13 12 14 4l5.6 3.1q2.7-.4 4.9.6l4-2 .4 8.1c2.6 10.9-17.5 11.2-16.9 1Z"/>
<path d="M20 13h.1m5 0h.1" stroke-width="2.8"/>
<path fill="#dbc4ff" d="M3.4 18 4 10l5.2 3.3a13 13 0 0 1 6-.1l5.4-3 .4 8.6c4.4 13.5-23.8 13.3-17.6-.8Z"/>
<path fill="#fff1da" stroke="none" d="M5 22c3.5 1 5.5-2.6 8-2.6s4.4 3.6 7.4 2.8C19 28.6 6 28.6 5 22Z"/>
<path d="M8 19.7v.7m8.5-.7v.7" stroke-width="2.65"/><path d="M11.2 22q1 1.8 2.2 0" stroke-width="1.55"/>"##
        ),
        "book" => badge!(
            r##"<path fill="#fff2cf" d="M5 11h22v17H8.3A3.6 3.6 0 0 1 5 24Z"/>
<path fill="#f78176" d="M5 24V7.3c0-2.6 1.8-4.3 4.5-4.3H26q1.5 0 1.5 1.5V21H8.7Q6 21 5 24Z"/>
<path d="M9.6 4v16" stroke-width="1.5"/>
<path fill="#ffdb5f" stroke-width="1.6" d="M16 3h6v11l-3-2.3-3 2.3Z"/>
<path d="M10 24.4h12" stroke="#c69464" stroke-width="1.4"/><path d="M12.4 6h1.1" stroke="white"/>"##
        ),
        "clock" => badge!(
            r##"<path d="m9 24-2.7 4.3M23 24l2.7 4.3" stroke-width="3"/>
<path fill="#ff8a6c" d="M3.2 11C.8 6.4 6.1.8 11 3.9l.9 1.3-7.6 7Zm25.6 0c2.4-4.6-2.9-10.2-7.8-7.1l-.9 1.3 7.6 7Z"/>
<circle cx="16" cy="16.6" r="11.4" fill="#68cbdf"/>
<circle cx="16" cy="16.6" r="8.3" fill="#fff7d9" stroke-width="1.6"/>
<path d="M16 11.5v5l3.8 2.1" stroke-width="2.35"/>"##
        ),
        "game" => badge!(
            r##"<path fill="#af9de7" d="M9 7.3Q16 8 23 7.3c5 .1 6.1 9.8 6.7 15 .4 5.1-4.2 5.6-6.7 2.6l-3-3.6h-8l-3 3.6c-2.8 3.1-7 2.2-6.7-2.6C2.9 17 4 7.4 9 7.3Z"/>
<path fill="#fff1d4" stroke="none" d="M9 8.5q7 .9 14 0c2.8.2 4.1 6.4 4.7 10.6q-3.9-2.7-7-.1h-9.4q-3.1-2.6-7 .1C5 15 6.3 8.6 9 8.5Z"/>
<path d="M10 11.7v6m-3-3h6" stroke-width="2.6"/><circle fill="#f57972" cx="23.5" cy="13" r="1.9" stroke-width="1.6"/><circle fill="#6acece" cx="19.7" cy="16.6" r="1.9" stroke-width="1.6"/>"##
        ),
        "settings" => badge!(
            r##"<path d="M6.5 4v24M16 4v24M25.5 4v24" stroke-width="3"/>
<rect x="2.8" y="15.8" width="7.4" height="7.6" rx="2.7" fill="#ffbb43"/>
<rect x="12.3" y="7" width="7.4" height="7.6" rx="2.7" fill="#fb8b83"/>
<rect x="21.8" y="13" width="7.4" height="7.6" rx="2.7" fill="#75d6cb"/>"##
        ),
        "settings-gear" => badge!(
            r##"<path d="M13 3h6l.9 3.6 2.4 1.5 3.8-.8 3 5.1-2.8 2.6v2.2l2.8 2.6-3.1 5-3.7-.8-2.4 1.5L19 29h-6l-1-3.5-2.3-1.4-3.7.8-3.1-5.1 2.8-2.6V15l-2.8-2.6L6 7.3l3.7.8 2.3-1.5Z" fill="#ab9de4"/>
<circle cx="16" cy="16" r="6" fill="#fff3d3"/>
<path d="M8.6 12.6q1.2-3.1 4.6-4.2" fill="none" stroke="white" stroke-width="1.8"/>"##
        ),
        "codicon-search" => badge!(
            r##"<path d="m17.5 20.8 4-4 7 7.6c2.6 2.5-1.1 6.2-3.8 3.8Z" fill="#ffae48"/>
<circle cx="13.4" cy="13.3" r="10.2" fill="#fff4d7"/>
<circle cx="13.4" cy="13.3" r="7.4" stroke-width="1.4" fill="#8cdbf3"/>
<path d="M9 13q.8-3.6 4.6-4.1" fill="none" stroke="white"/>"##
        ),
        "layout-sidebar-left" => badge!(
            r##"<rect x="2.8" y="5" width="26.4" height="22" rx="5" fill="#fff3d3"/><path fill="#f49483" d="M12.5 5v22H8q-5.2 0-5.2-5V10Q2.8 5 8 5Z"/>
<path d="M6.8 10h1.6m-1.6 5h1.6M17 11h7m-7 5h5" stroke-width="1.9"/>"##
        ),
        "moon" => badge!(
            r##"<path fill="#ffd360" d="M14.2 3.2C8.1 17 19 23.4 28.8 17.7a13 13 0 1 1-14.6-14.5Z"/>
<path d="M7.1 16.1q-.1-3.3 2.1-5.8" stroke="#fff7cd" fill="none"/>
<path d="M23 3.2 24.6 7l3.6 1.4-3.6 1.5-1.6 3.8-1.4-3.8-3.7-1.5L21.6 7Z" fill="#ffc494" stroke-width="1.6"/>"##
        ),
        "chrome-minimize" => badge!(
            r##"<path fill="#d88938" d="M4.7 9Q5 5 10 5h12q5 0 5.3 4l.4 13q0 6-5.7 6H10q-5.7 0-5.7-6Z"/>
<rect x="4.4" y="4.4" width="23.2" height="21" rx="6.4" fill="#ffd773"/>
<path d="M8 10q.5-2.5 3-2.5h4" fill="none" stroke="#fff7cf" stroke-width="1.5"/>
<path fill="none" d="M10.7 16.6h10.6" stroke-width="2.45"/>"##
        ),
        "chrome-maximize" => badge!(
            r##"<path fill="#359e9c" d="M4.7 9Q5 5 10 5h12q5 0 5.3 4l.4 13q0 6-5.7 6H10q-5.7 0-5.7-6Z"/>
<rect x="4.4" y="4.4" width="23.2" height="21" rx="6.4" fill="#88dace"/>
<path d="M8 10q.5-2.5 3-2.5h4" fill="none" stroke="#fff7cf" stroke-width="1.5"/>
<path fill="none" d="M11.8 10.7h8.4q1.2 0 1.2 1.2v6.8q0 1-1 1h-8.8q-1 0-1-1v-6.8q0-1.2 1.2-1.2Z" stroke-width="2.45"/>"##
        ),
        "chrome-restore" => badge!(
            r##"<path fill="#359e9c" d="M4.7 9Q5 5 10 5h12q5 0 5.3 4l.4 13q0 6-5.7 6H10q-5.7 0-5.7-6Z"/>
<rect x="4.4" y="4.4" width="23.2" height="21" rx="6.4" fill="#88dace"/>
<path d="M8 10q.5-2.5 3-2.5h4" fill="none" stroke="#fff7cf" stroke-width="1.5"/>
<path fill="none" d="M14 10h7v7m-11-3.5h7.5V21H10Z" stroke-width="2.45"/>"##
        ),
        "chrome-close" => badge!(
            r##"<path fill="#cf5f5b" d="M4.7 9Q5 5 10 5h12q5 0 5.3 4l.4 13q0 6-5.7 6H10q-5.7 0-5.7-6Z"/>
<rect x="4.4" y="4.4" width="23.2" height="21" rx="6.4" fill="#ff9581"/>
<path d="M8 10q.5-2.5 3-2.5h4" fill="none" stroke="#fff7cf" stroke-width="1.5"/>
<path fill="none" d="m11.6 10.8 8.8 8.8m0-8.8-8.8 8.8" stroke-width="2.45"/>"##
        ),
        _ => return icon(name, side, Hsla::black()),
    };
    // Match the sprite atlas to the actual device pixel grid, including fractional scales.
    let pixels = (side * window.scale_factor()).round().clamp(1., 192.) as u32;
    let bitmap = BADGES.with_borrow_mut(|cache| {
        cache
            .entry((name, pixels))
            .or_insert_with(|| {
                let renderer = cx.svg_renderer();
                let shape = renderer.parse_svg(art).expect("embedded navigation badge");
                renderer
                    .render_parsed(&shape, SvgSize::ExactSize(size(pixels.into(), pixels.into())))
                    .expect("navigation badge")
            })
            .clone()
    });
    gpui::img(bitmap)
        .object_fit(gpui::ObjectFit::Contain)
        .size(px(side))
        .flex_none()
        .into_any_element()
}
