//! Desktop layout and interactions. File operations stay behind Desk's verified IDs.
mod draw;
mod editor;
mod events;
pub(super) mod input;
mod menu;
use super::{
    Request,
    desktop::{Display, Window},
};
use crate::desk::{
    Desk,
    layout::{Group, Layout},
    style::{Material, Settings, Style},
};
use anyhow::Result;
use base64::{Engine, engine::general_purpose::STANDARD};
use litepet_desktop::{Color, Frame, Rect};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    collections::{BTreeSet, HashMap},
    time::{Duration, Instant},
};
use windows_sys::Win32::Foundation::HWND;

type Point = [f32; 2];
fn inside(p: Point, [x, y, w, h]: Rect) -> bool {
    p[0] >= x && p[1] >= y && p[0] < x + w && p[1] < y + h
}
fn rect(a: Point, b: Point) -> Rect {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        (b[0] - a[0]).abs(),
        (b[1] - a[1]).abs(),
    ]
}
fn overlaps([x, y, w, h]: Rect, [a, b, c, d]: Rect) -> bool {
    x < a + c && x + w > a && y < b + d && y + h > b
}
fn constrain([x, y, w, h]: Rect, [l, t, r, b]: Rect) -> Rect {
    let w = w.min(r);
    let h = h.min(b);
    [
        x.clamp(l, l + (r - w).max(0.)),
        y.clamp(t, t + (b - h).max(0.)),
        w,
        h,
    ]
}
fn category(v: &Value) -> usize {
    if v["sys"] == true {
        return 5;
    }
    if v["dir"] == true {
        return 1;
    }
    match v["ext"]
        .as_str()
        .unwrap_or("")
        .trim_start_matches('.')
        .to_ascii_lowercase()
        .as_str()
    {
        "exe" | "lnk" | "url" | "cmd" | "bat" | "msc" | "appref-ms" | "website" => 0,
        "pdf" | "md" | "csv" | "txt" | "xls" | "xlsx" | "doc" | "docx" | "ppt" | "pptx" | "rtf" | "wps"
        | "odt" | "epub" => 2,
        "jpg" | "png" | "webp" | "jpeg" | "gif" | "mp3" | "mp4" | "mov" | "svg" | "wav" | "mkv" | "flac"
        | "webm" | "bmp" | "ogg" | "avi" => 3,
        _ => 4,
    }
}
#[derive(Clone, PartialEq)]
enum Hit {
    Editor(editor::Control),
    File(String),
    Group(u64),
    Flip(u64),
    More(u64),
    Search,
    Tab(u64),
    Close,
    Command(usize, usize),
    Back,
}
#[derive(Clone)]
struct Menu {
    at: Point,
    rows: Vec<(&'static str, &'static str)>,
    selected: Option<usize>,
}
enum Drag {
    Box(u64, Point, Rect, [bool; 4]),
    Files(Point, String),
    Band(Point, BTreeSet<String>),
}
enum Edit {
    Name(String),
    Title(u64),
    Query,
}
pub(super) struct Grid {
    desk: Desk,
    hwnd: HWND,
    input: input::Queue,
    work: Rect,
    scale: f32,
    layout: Layout,
    fresh: bool,
    pub(super) ready: bool,
    pub(super) settings: Settings,
    files: HashMap<String, Value>,
    icons: HashMap<String, (u64, image::RgbaImage)>,
    serial: u64,
    hits: Vec<(Hit, Rect)>,
    selected: BTreeSet<String>,
    cut: BTreeSet<String>,
    scroll: HashMap<u64, usize>,
    pos: Point,
    press: Option<(String, Instant)>,
    drag: Option<Drag>,
    edit: Option<Edit>,
    text: String,
    replace_text: bool,
    filter: u64,
    search: bool,
    editor: Option<editor::Editor>,
    menus: Vec<Menu>,
    delay: Option<(Instant, usize, usize)>,
    target: u64,
    anchor: Point,
    landing: Option<(u64, Point, Instant)>,
    notice: Option<(String, Instant)>,
    pub actions: Vec<Request>,
    pub opened: bool,
    inherit: RefCell<Vec<u64>>,
    away: HashMap<String, Instant>,
    dirty: bool,
    save: bool,
}
impl Grid {
    pub fn new(mut desk: Desk, window: &Window, d: Display, scale: f32, now: Instant) -> Result<Self> {
        let hwnd = window.hwnd;
        let messages = desk.command(hwnd, &json!({"do":"start"}))?;
        let w = d.work;
        let b = d.bounds;
        let mut ui = Self {
            desk,
            hwnd,
            input: input::Queue::new(hwnd, scale),
            work: [
                (w.x - b.x) as f32 / scale,
                (w.y - b.y) as f32 / scale,
                w.width as f32 / scale,
                w.height as f32 / scale,
            ],
            scale,
            layout: Default::default(),
            fresh: false,
            ready: false,
            settings: Default::default(),
            files: Default::default(),
            icons: Default::default(),
            serial: 1 << 51,
            hits: vec![],
            selected: Default::default(),
            cut: Default::default(),
            scroll: Default::default(),
            pos: [-1.; 2],
            press: None,
            drag: None,
            edit: None,
            text: String::new(),
            replace_text: false,
            filter: 0,
            search: false,
            editor: None,
            menus: vec![],
            delay: None,
            target: 0,
            anchor: [0.; 2],
            landing: None,
            notice: None,
            actions: vec![],
            opened: false,
            inherit: Default::default(),
            away: HashMap::new(),
            dirty: true,
            save: false,
        };
        ui.receive(messages, now)?;
        Ok(ui)
    }
    #[cfg(test)]
    pub(crate) fn item_count(&self) -> usize {
        self.files.len()
    }
    pub fn independent(&self) -> Vec<(u64, &str)> {
        self.desk.independent_styles()
    }
    pub fn follow(&self, ids: &[u64]) {
        self.inherit.borrow_mut().extend_from_slice(ids)
    }
    fn title(&self, id: &str) -> &str {
        self.files.get(id).and_then(|v| v["name"].as_str()).unwrap_or("")
    }
    fn group(&self, id: u64) -> Option<&Group> {
        self.layout.boxes.iter().find(|b| b.id == id)
    }
    fn origin(&self, id: &str) -> u64 {
        self.layout
            .boxes
            .iter()
            .find(|g| g.items.iter().any(|v| v == id))
            .map_or(0, |g| g.id)
    }
    fn item_at(&self, p: Point) -> Option<Hit> {
        self.hits
            .iter()
            .rev()
            .find(|(_, r)| inside(p, *r))
            .map(|(hit, _)| hit.clone())
    }
    fn box_at(&self, p: Point) -> u64 {
        self.layout
            .boxes
            .iter()
            .rev()
            .find(|g| inside(p, self.bounds(g)))
            .map_or(0, |g| g.id)
    }
    fn bounds(&self, g: &Group) -> Rect {
        constrain(
            [
                self.work[0] + g.x as f32,
                self.work[1] + g.y as f32,
                g.w as f32,
                if g.fold { 46. } else { g.h as f32 },
            ],
            self.work,
        )
    }
    fn create(&mut self, name: &str, p: Point, big: bool) -> u64 {
        let mut id = chrono::Utc::now().timestamp_millis() as u64;
        while self.group(id).is_some() {
            id += 1;
        }
        let [x, y, w, h] = constrain(
            [
                p[0],
                p[1],
                self.settings.width.into(),
                self.settings.height.into(),
            ],
            self.work,
        );
        self.layout.boxes.push(Group {
            id,
            name: name.into(),
            x: (x - self.work[0]) as f64,
            y: (y - self.work[1]) as f64,
            w: w.into(),
            h: h.into(),
            big,
            fold: false,
            lock: false,
            style: None,
            items: vec![],
        });
        self.save = true;
        id
    }
    fn unlink(&mut self, id: &str) {
        self.layout.loose.remove(id);
        self.layout.free.remove(id);
        self.layout.gone.remove(id);
        for g in &mut self.layout.boxes {
            g.items.retain(|s| s != id)
        }
    }
    fn place(&mut self, id: String, group: u64, pt: Option<Point>, before: Option<&str>) {
        let vacated = self
            .layout
            .loose
            .get(&id)
            .copied()
            .filter(|_| self.settings.fill && !self.layout.free.contains_key(&id));
        self.unlink(&id);
        if group != 0
            && let Some(at) = vacated
        {
            self.close_gap(at);
        }
        if let Some(g) = self.layout.boxes.iter_mut().find(|g| g.id == group) {
            let i = before
                .and_then(|k| g.items.iter().position(|v| v == k))
                .unwrap_or(g.items.len());
            g.items.insert(i, id);
        } else {
            let cell = if let Some([x, y]) = pt {
                let x = (x - self.work[0]).clamp(0., (self.work[2] - 82.).max(0.));
                let y = (y - self.work[1]).clamp(0., (self.work[3] - 96.).max(0.));
                if !self.settings.align_icons {
                    self.layout.free.insert(id.clone(), [x.into(), y.into()]);
                }
                [(x / 84.).round() as u32, (y / 98.).round() as u32]
            } else {
                self.free_cell()
            };
            self.layout.loose.insert(id, cell);
        }
        self.save = true;
    }
    fn close_gap(&mut self, at: [u32; 2]) {
        let rows = (((self.work[3] - 55.) / 98.).floor() as u32).max(1);
        let mut current = at;
        let occupied: HashMap<_, _> = self
            .layout
            .loose
            .iter()
            .filter(|(key, _)| !self.layout.free.contains_key(*key))
            .map(|(id, cell)| (*cell, id.clone()))
            .collect();
        // Stop at intentional gaps. Freely positioned icons never move.
        loop {
            let next = if current[1] + 1 < rows {
                [current[0], current[1] + 1]
            } else {
                [current[0] + 1, 0]
            };
            let Some(key) = occupied.get(&next) else { break };
            self.layout.loose.insert(key.clone(), current);
            current = next;
        }
    }
    fn free_cell(&self) -> [u32; 2] {
        let rows = ((self.work[3] - 54.) / 98.).floor().max(1.) as u32;
        let taken: BTreeSet<_> = self.layout.loose.values().collect();
        (0..32768)
            .map(|i| [i / rows, i % rows])
            .find(|p| !taken.contains(p))
            .unwrap_or([0, 0])
    }
    fn reconcile(&mut self, items: &[Value], now: Instant) {
        let previous = std::mem::take(&mut self.files);
        self.files = items
            .iter()
            .filter_map(|v| Some((v["path"].as_str()?.into(), v.clone())))
            .collect();
        self.icons.retain(|k, _| self.files.contains_key(k));
        self.selected.retain(|k| self.files.contains_key(k));
        let day = (chrono::Utc::now().timestamp() / 86400) as u32;
        let known: Vec<_> = self
            .layout
            .loose
            .keys()
            .chain(self.layout.boxes.iter().flat_map(|g| g.items.iter()))
            .cloned()
            .collect();
        for id in &known {
            if self.files.contains_key(id) {
                self.save |= self.layout.gone.remove(id).is_some();
            } else if !self.layout.gone.contains_key(id) {
                self.layout.gone.insert(id.clone(), day);
                self.save = true
            } else if self.layout.gone[id].saturating_add(30) < day {
                self.unlink(id);
                self.save = true
            }
        }
        self.away
            .retain(|id, _| !self.files.contains_key(id) && self.layout.loose.contains_key(id));
        if self.settings.fill {
            for id in self
                .layout
                .loose
                .keys()
                .filter(|id| !self.files.contains_key(*id) && !self.layout.free.contains_key(*id))
            {
                self.away.entry(id.clone()).or_insert(now);
            }
        }
        if self.fresh && !items.is_empty() {
            let names = ["应用与快捷方式", "文件夹", "文档", "图片与影音", "其他文件"];
            let mut at = [self.work[0] + 96., self.work[1] + 12.];
            for (i, name) in names.iter().enumerate() {
                let ids: Vec<String> = items
                    .iter()
                    .filter(|v| category(v) == i)
                    .filter_map(|v| v["path"].as_str().map(str::to_owned))
                    .collect();
                if ids.is_empty() {
                    continue;
                }
                if at[1] + 160. > self.work[1] + self.work[3] {
                    at[1] = self.work[1] + 12.;
                    at[0] += self.settings.width as f32 + 14.;
                }
                if at[0] + self.settings.width as f32 > self.work[0] + self.work[2] {
                    break;
                }
                self.create(name, at, i < 2);
                if let Some(g) = self.layout.boxes.last_mut() {
                    g.h = (if g.big {
                        64. + 94. * ids.len().div_ceil(3) as f64
                    } else {
                        62. + 32. * ids.len() as f64
                    })
                    .min(g.h)
                    .max(108.);
                    at[1] += g.h as f32 + 14.;
                    g.items = ids;
                }
            }
            self.fresh = false;
        }
        let occupied: BTreeSet<_> = self
            .layout
            .loose
            .keys()
            .chain(self.layout.boxes.iter().flat_map(|g| g.items.iter()))
            .cloned()
            .collect();
        for v in items {
            let Some(id) = v["path"].as_str() else { continue };
            if occupied.contains(id) {
                continue;
            }
            let landing = self
                .landing
                .filter(|(_, _, until)| now < *until && !previous.contains_key(id));
            let (target, pt) = landing.map_or((0, None), |(g, pt, _)| (g, Some(pt)));
            self.place(id.into(), target, pt, None);
        }
        self.landing = None;
        self.ready = true;
    }
    fn toast(&mut self, s: impl Into<String>) {
        self.notice = Some((s.into(), Instant::now() + Duration::from_secs(3)));
        self.dirty = true
    }
    fn receive(&mut self, messages: Vec<Value>, now: Instant) -> Result<()> {
        for m in messages {
            self.dirty = true;
            if let Some(v) = m.get("layout") {
                self.fresh = v.is_null();
                self.layout = if self.fresh {
                    Layout::default()
                } else {
                    serde_json::from_value(v.clone())?
                };
                self.save = m["imported"].is_object();
                self.scroll.clear();
                self.selected.clear();
                self.editor = None;
                self.drag = None;
                self.edit = None;
                if self.save {
                    let items: Vec<_> = self.files.values().cloned().collect();
                    self.reconcile(&items, now);
                }
            }
            if let Some(ids) = m.get("renamed").or_else(|| m.get("replaced")) {
                if let (Some(old), Some(new)) = (ids[0].as_str(), ids[1].as_str()) {
                    self.unlink(new);
                    for g in &mut self.layout.boxes {
                        for f in &mut g.items {
                            if f == old {
                                *f = new.to_owned()
                            }
                        }
                    }
                    if let Some(c) = self.layout.loose.remove(old) {
                        self.layout.loose.insert(new.into(), c);
                    }
                    if let Some(c) = self.layout.free.remove(old) {
                        self.layout.free.insert(new.into(), c);
                    }
                    self.layout.gone.remove(old);
                    self.save = true;
                }
            }
            if let Some(items) = m["items"].as_array() {
                self.reconcile(items, now)
            }
            if let Some(batch) = m["icons"].as_object() {
                for (id, uri) in batch {
                    let Some(data) = uri.as_str().and_then(|t| t.split_once(',')).map(|p| p.1) else {
                        continue;
                    };
                    if let Ok(bytes) = STANDARD.decode(data)
                        && let Ok(im) = image::load_from_memory(&bytes)
                    {
                        let mut pixels = im.into_rgba8();
                        for px in pixels.pixels_mut() {
                            px.0.swap(0, 2)
                        }
                        self.serial += 1;
                        self.icons.insert(id.clone(), (self.serial, pixels));
                    }
                }
            }
            if let Some(id) = m["rename"].as_str() {
                self.begin_edit(Edit::Name(id.into()), self.title(id).to_owned())
            }
            if let Some(ids) = m["cut"].as_array() {
                self.cut = ids.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect()
            }
            if m["pasted"] == true {
                self.cut.clear()
            }
            if let Some(text) = m["toast"].as_str() {
                if !self.ready {
                    anyhow::bail!("{text}")
                }
                self.toast(text)
            }
        }
        Ok(())
    }
    fn request(&mut self, msg: Value) {
        self.opened |= msg["do"] == "open";
        let result = self
            .desk
            .command(self.hwnd, &msg)
            .and_then(|m| self.receive(m, Instant::now()));
        if let Err(e) = result {
            self.toast(e.to_string())
        }
    }
    pub(super) fn blocks(&self) -> Vec<Rect> {
        self.layout
            .boxes
            .iter()
            .map(|g| self.bounds(g).map(|v| v * self.scale))
            .collect()
    }
    pub fn update(&mut self, now: Instant) -> Result<bool> {
        let messages = self.desk.tick(now);
        self.receive(messages, now)?;
        let ids = std::mem::take(self.inherit.get_mut());
        if !ids.is_empty() {
            self.editor = None;
            for g in &mut self.layout.boxes {
                if ids.contains(&g.id) {
                    g.style = None
                }
            }
            self.save = true;
        }
        let events = self.input.drain();
        if self.ready {
            for event in events {
                self.dirty = true;
                self.handle(event, now);
            }
        }
        if let Some((at, m, i)) = self.delay
            && now >= at
        {
            self.delay = None;
            self.expand(m, i);
            self.dirty = true
        }
        if self.notice.as_ref().is_some_and(|n| n.1 <= now) {
            self.notice = None;
            self.dirty = true
        }
        if !self.settings.fill {
            self.away.clear()
        }
        if !self.away.is_empty() && self.drag.is_none() && self.edit.is_none() {
            let mut lost: Vec<_> = self
                .away
                .iter()
                .filter(|(_, at)| now.saturating_duration_since(**at) > Duration::from_secs(2))
                .filter_map(|(id, _)| self.layout.loose.get(id).map(|at| (*at, id.clone())))
                .collect();
            lost.sort_unstable();
            for (_, id) in lost.into_iter().rev() {
                self.away.remove(&id);
                if let Some(at) = self.layout.loose.get(&id).copied() {
                    self.unlink(&id);
                    self.close_gap(at);
                    self.save = true;
                }
            }
        }
        if self.ready && self.save && self.drag.is_none() && self.editor.is_none() {
            self.desk
                .command(self.hwnd, &json!({"do":"save","layout":self.layout}))?;
            self.save = false;
            self.dirty = true;
            self.actions.push(Request::StylesChanged);
        }
        Ok(std::mem::take(&mut self.dirty))
    }
}
