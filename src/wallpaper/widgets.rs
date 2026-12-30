//! Only enabled components collect data. Nothing here enters pet reports or network requests.
use chrono::{Datelike, Local};
use litepet_desktop::{
    Frame, Rect,
    widgets::{Layout, TYPES},
};
use serde_json::{Value, json};
use std::sync::mpsc::{self, Receiver};

#[derive(Default)]
pub(crate) struct Sources {
    tick: i64,
    cpu: Option<(u64, u64, u64)>,
    music: Option<Receiver<Option<String>>>,
    title: String,
    next_song: i64,
}
impl Sources {
    pub fn due(&self, time: i64) -> bool {
        self.tick != time
    }
    pub fn values(
        &mut self,
        layout: &Layout,
        time: i64,
        name: &str,
        v: &litepet_core::life::Vitals,
        focus: Option<String>,
    ) -> Value {
        self.tick = time;
        if !layout.items[5].show {
            self.music = None;
            self.title.clear();
            self.next_song = 0;
        }
        if !layout.items[4].show {
            self.cpu = None
        }
        if !layout.items[1..].iter().any(|s| s.show) {
            return Value::Null;
        }
        let now = Local::now();
        let mut out = json!({});
        for (i, _) in layout
            .items
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(_, slot)| slot.show)
        {
            let (headline, detail) = match i {
                1 => (
                    now.format("%H:%M").to_string(),
                    now.format("%Y / %m / %d").to_string(),
                ),
                2 => (
                    format!("{} 月 {} 日", now.month(), now.day()),
                    format!(
                        "星期{}   ·   第 {} 周",
                        ["一", "二", "三", "四", "五", "六", "日"]
                            [now.weekday().num_days_from_monday() as usize],
                        now.iso_week().week()
                    ),
                ),
                3 => ("专注".into(), focus.clone().unwrap_or_else(|| "未开始".into())),
                4 => self.system(),
                5 => ("正在播放".into(), self.track(time)),
                6 => ("便笺".into(), layout.note.clone()),
                7 => (
                    name.into(),
                    format!(
                        "饱腹 {:.0}   心情 {:.0}   精力 {:.0}",
                        v.fullness, v.mood, v.energy
                    ),
                ),
                _ => continue,
            };
            out[TYPES[i].0] = json!({"headline":headline,"detail":detail});
        }
        out
    }
    fn system(&mut self) -> (String, String) {
        let info = crate::senses::desktop_system();
        let prev = std::mem::replace(&mut self.cpu, info.times);
        let load = prev
            .zip(info.times)
            .and_then(|((a, b, c), (d, e, f))| {
                let total = (e + f).checked_sub(b + c)?;
                (total > 0).then(|| {
                    format!(
                        "{:.0}%",
                        100. * (1. - d.saturating_sub(a) as f64 / total as f64).clamp(0., 1.)
                    )
                })
            })
            .unwrap_or_else(|| "…".to_string());
        use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut mem = MEMORYSTATUSEX::default();
        mem.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        let mut info_line = if unsafe { GlobalMemoryStatusEx(&mut mem) } != 0 {
            format!("内存 {}%", mem.dwMemoryLoad)
        } else {
            String::new()
        };
        if let Some(b) = info.battery {
            info_line.push_str(&format!("   电量 {b}%"))
        }
        (format!("CPU  {load}"), info_line)
    }
    fn track(&mut self, time: i64) -> String {
        if let Some(rx) = &self.music {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => (),
                result => {
                    self.title = result.ok().flatten().unwrap_or_default();
                    self.music = None;
                }
            }
        }
        if self.music.is_none() && time >= self.next_song {
            let (tx, rx) = mpsc::channel();
            self.next_song = time + 5;
            if std::thread::Builder::new()
                .name("desktop-media".into())
                .spawn(move || {
                    let _ = tx.send(crate::senses::desktop_song());
                })
                .is_ok()
            {
                self.music = Some(rx)
            }
        }
        if self.title.is_empty() {
            "暂无音乐".into()
        } else {
            self.title.clone()
        }
    }
}

fn glyph(f: &mut Frame, kind: &str, x: f32, y: f32, s: f32, a: f32) {
    let cloud = r#"<path d="M7.3 17h10.3a4 4 0 0 0 .2-8A6 6 0 0 0 6.5 8.4 4.4 4.4 0 0 0 7.3 17Z" fill="white" fill-opacity=".23"/>"#;
    let (index, path, col) = match kind {
        "clear" => (
            0,
            r#"<circle cx="12" cy="12" r="4.5" fill="white" fill-opacity=".3"/><path d="M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5"/>"#,
            [1., 0.81, 0.25, a],
        ),
        "snow" => (
            1,
            r#"<path d="M12 2v20M3.4 7l17.2 10M3.4 17 20.6 7M9 4l3 3 3-3m-6 16 3-3 3 3M4 10l4-1-1-4m10 14-1-4 4-1M4 14l4 1-1 4M17 5l-1 4 4 1"/>"#,
            [0.82, 0.94, 1., a],
        ),
        "fog" => (
            2,
            r#"<path d="M4 6h12M8 10h13M3 14h12M8 18h12M4 10h.3M19 14h.5"/>"#,
            [1., 1., 1., a],
        ),
        "storm" => (
            3,
            r#"<path d="m13.5 11-5 6.5h4L11 22l6-7h-4.5Z" fill="white"/>"#,
            [1., 0.88, 0.52, a],
        ),
        "rain" => (4, r#"<path d="m8 19-1 2m5-2-1 2m5-2-1 2"/>"#, [0.78, 0.9, 1., a]),
        _ => (5, "", [1., 1., 1., a]),
    };
    let key = (1u64 << 52) + index;
    if !f.cached(key) {
        let cloud = if index >= 3 { cloud } else { "" };
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" fill="none" stroke="white" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round">{cloud}{path}</svg>"#
        );
        if let Some(mut pix) = crate::house::scenes::gpu::svg(svg.as_bytes(), 4.) {
            for p in pix.pixels_mut() {
                p.0[..3].fill(255)
            }
            f.upload(key, pix.width(), pix.height(), &pix)
        }
    }
    for (dy, ink) in [(1.3, [0.04, 0.09, 0.24, a * 0.7]), (0., col)] {
        f.sprite(key, [x, y + s * dy, 30. * s, 30. * s], [0., 0., 1., 1.], ink, 0.);
    }
}

pub(super) fn paint(
    frame: &mut Frame,
    climate: &Value,
    theme: &str,
    scale: f32,
    work: Rect,
    blocks: &[Rect],
) {
    let badge = &climate["badge"];
    let current = &badge["current"];
    if !current.is_object() && !climate["lines"].is_object() {
        return;
    }
    let layout: Layout = serde_json::from_value(climate["widgets"].clone()).unwrap_or_default();
    let corner = if theme.contains("train") { 130. * scale } else { 0. };
    let mut exclusions = blocks.to_vec();
    if corner > 0. {
        exclusions.push([work[0] + work[2] - corner, work[1], corner, corner]);
    }
    for (index, [x, y, _, h]) in layout.placements(work, scale, current.is_object(), &exclusions) {
        let s = h / 64.;
        let a = layout.items[index].opacity as f32 / 100.;
        let label = |f: &mut Frame, text: &str, u: f32, v: f32, px: f32, width: f32, bold: bool| {
            f.text(
                text,
                [x + s * u, y + s * v],
                px * s,
                width * s,
                bold,
                litepet_desktop::Face::Ui,
                0.5,
                [1., 1., 1., a],
                1.65 * s,
            );
        };
        if index == 0 {
            let degrees = |key: &str| format!("{:.0}°", current[key].as_f64().unwrap_or_default());
            use litepet_desktop::Face;
            let mut weather =
                |text: &str, u: f32, v: f32, px: f32, width: f32, bold: bool, face: Face, opacity: f32| {
                    frame.text(
                        text,
                        [x + u * s, y + v * s],
                        px * s,
                        width * s,
                        bold,
                        face,
                        0.,
                        [1., 1., 1., a * opacity],
                        1.8 * s,
                    ) / s
                };
            let temp = degrees("temperature");
            let size = if temp.chars().count() > 3 { 39. } else { 48. };
            let digits = weather(&temp, 39., 32. - size * 0.75, size, 109., true, Face::Number, 1.);
            let left = 39. + digits + 15.;
            let width = 255. - left;
            let place = badge["place"]
                .as_str()
                .unwrap_or("")
                .split([',', '，', '·'])
                .next()
                .unwrap_or("");
            weather(place, left, 4., 14., width, true, Face::Ui, 1.);
            let desc = format!(
                "{}  {} – {}",
                current["label"].as_str().unwrap_or(""),
                degrees("min"),
                degrees("max")
            );
            weather(&desc, left, 24., 13., width, false, Face::Ui, 1.);
            let stamp = current["time"].as_str().and_then(|t| t.get(11..16)).unwrap_or("");
            let stale = if badge["stale"] == true { "缓存 " } else { "" };
            weather(
                &format!("{stale}{stamp} · Open-Meteo"),
                left,
                43.,
                10.,
                width,
                false,
                Face::Ui,
                0.88,
            );
            glyph(
                frame,
                current["kind"].as_str().unwrap_or("cloud"),
                x,
                y + 17. * s,
                s,
                a,
            );
        } else {
            let line = &climate["lines"][TYPES[index].0];
            let top = line["headline"].as_str().unwrap_or("");
            let sub = line["detail"].as_str().unwrap_or("");
            if index == 6 {
                let chars: Vec<_> = sub.chars().take(42).collect();
                for (n, part) in chars.chunks(14).enumerate() {
                    label(
                        frame,
                        &part.iter().collect::<String>(),
                        102.,
                        n as f32 * 19.,
                        14.,
                        204.,
                        true,
                    );
                }
            } else {
                label(
                    frame,
                    top,
                    102.,
                    0.,
                    if index == 1 { 32. } else { 23. },
                    200.,
                    true,
                );
                label(frame, sub, 102., 40., 14., 200., false);
            }
        }
    }
}
