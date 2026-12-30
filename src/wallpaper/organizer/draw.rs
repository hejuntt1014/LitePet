use super::*;
const WHITE: Color = [1.; 4];
const DARK: Color = [0.09, 0.14, 0.23, 1.];
const SHADOW: Color = [0.03, 0.06, 0.15, 0.72];
pub(super) fn rgba(hex: &str, a: f32) -> Color {
    let n = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0xf4f7ff);
    [
        ((n >> 16) & 255) as f32 / 255.,
        ((n >> 8) & 255) as f32 / 255.,
        (n & 255) as f32 / 255.,
        a,
    ]
}
fn ink(c: Color) -> Color {
    if c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114 < 0.55 {
        WHITE
    } else {
        DARK
    }
}
pub(super) fn grid(width: f32, big: bool, style: &Style) -> (usize, f32) {
    if !big {
        return (
            1,
            (style.text as f32 + 15.).max((style.icon as f32 * 0.435).round() + 8.),
        );
    }
    let tile = (style.icon as f32 + 36.).max(style.text as f32 * 5. + 20.);
    (
        ((width - 20.) / tile).floor().max(1.) as usize,
        style.icon as f32 + 16. + 2. * (style.text as f32 + 4.),
    )
}
pub(super) struct Painter<'a> {
    frame: &'a mut Frame,
    scale: f32,
    pub(super) hits: Vec<(Hit, Rect)>,
    pos: Point,
    pub(super) surface: Color,
    pub(super) active: Color,
    pub(super) ink: Color,
}
impl Painter<'_> {
    pub(super) fn label(&mut self, text: &str, x: f32, y: f32, size: f32, w: f32, col: Color, bold: bool) {
        let s = self.scale;
        if text.is_empty() {
            return;
        }
        if col == WHITE {
            self.frame
                .label(text, [x * s, y * s + 1.2 * s], size * s, w * s, bold, SHADOW)
        }
        self.frame.label(text, [x * s, y * s], size * s, w * s, bold, col)
    }
    pub(super) fn fill(&mut self, b: Rect, col: Color, r: f32) {
        self.frame
            .rect(b.map(|v| v * self.scale), col, r * self.scale, 0., 0.)
    }
    pub(super) fn panel(&mut self, b: Rect, r: f32, tint: Color, blur: f32, bend: f32) {
        let s = self.scale;
        let mut shade = b;
        shade[1] += 4.;
        self.frame
            .rect(shade.map(|v| v * s), [0.04, 0.09, 0.2, 0.17], r * s, 0., 12. * s);
        self.frame
            .glass(b.map(|v| v * s), r * s, blur * s, bend * s, tint)
    }
    pub(super) fn button(&mut self, h: Hit, b: Rect, caption: &str, active: bool) {
        let [x, y, w, height] = b;
        if active || inside(self.pos, b) {
            self.fill(b, self.active, 7.)
        }
        self.label(
            caption,
            x + w * 0.5,
            y + (height - 18.) * 0.5,
            13.,
            w - 5.,
            self.ink,
            active,
        );
        self.hits.push((h, b));
    }
    fn symbol(&mut self, key: &str, x: f32, y: f32) {
        let (key, d) = match key {
            "paste" => (1u64, "M8 6H5v15h14V6h-3M9 4h6v4H9zM8 12h8m-8 4h6"),
            "list" => (2u64, "M20 10a8 8 0 1 0-.7 6M20 4v6h-6"),
            "search" => (3u64, "M18 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0Zm-2 5 5 6"),
            "sort" | "icons" | "layout" => (4u64, "M4 4h6v6H4zm10 0h6v6h-6zM4 14h6v6H4zm10 0h6v6h-6z"),
            "panel" => (5u64, "M3 4h18v16H3zm0 12 5-5 4 4 4-5 5 5M9 8h.5"),
            "settings" => (6u64, "M3 4h18v13H3zM12 17v4m-5 0h10"),
            "disable" | "dissolve" => (7u64, "M5 10a8 8 0 1 1 0 5M5 4v6h6"),
            "weather" | "sky" | "time" | "season" | "mode" => (
                8u64,
                "M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0ZM12 2v2m0 16v2M2 12h2m16 0h2M5 5l1 1m12 12 1 1M5 19l1-1M18 6l1-1",
            ),
            "look" => (
                9u64,
                "M3 6h6m4 0h8M3 12h12m4 0h2M3 18h3m4 0h11M9 4h4v4H9zM15 10h4v4h-4zM6 16h4v4H6z",
            ),
            "rename" => (10u64, "m5 15 11-11 4 4L9 19l-6 2zM14 6l4 4"),
            "fold" => (11u64, "m6 9 6 6 6-6"),
            "lock" => (12u64, "M6 10h12v10H6zM8 10V7a4 4 0 1 1 8 0v3M12 14v2"),
            "folder" => (
                13u64,
                "M3 8h18v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a1 1 0 0 1 1-1h5l3 4",
            ),
            "txt" | "docx" | "xlsx" | "import" | "exportLayout" => {
                (14u64, "M5 3h9l5 5v13H5zM14 3v6h5M9 13h6m-6 4h6")
            }
            _ => return,
        };
        let key = key + (1u64 << 54);
        if !self.frame.cached(key) {
            let xml = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" fill="none" stroke="white" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="{d}"/></svg>"#
            );
            if let Some(mut pix) = crate::house::scenes::gpu::svg(xml.as_bytes(), 2.) {
                for p in pix.pixels_mut() {
                    p.0[..3].fill(255)
                }
                self.frame.upload(key, pix.width(), pix.height(), &pix)
            }
        }
        self.frame.sprite(
            key,
            [x, y, 17., 17.].map(|v| v * self.scale),
            [0., 0., 1., 1.],
            self.ink,
            0.,
        );
    }
    fn image(&mut self, g: &Grid, id: &str, r: Rect) {
        if let Some((key, pixels)) = g.icons.get(id) {
            if !self.frame.cached(*key) {
                self.frame.upload(*key, pixels.width(), pixels.height(), pixels)
            }
            self.frame.sprite(
                *key,
                r.map(|v| v * self.scale),
                [0., 0., 1., 1.],
                [1., 1., 1., if g.cut.contains(id) { 0.45 } else { 1. }],
                0.,
            );
        } else {
            let v = &g.files[id];
            let label = g.title(id).to_lowercase();
            let n = match category(v) {
                0 if label.contains("浏览器") || label.contains("browser") => 2,
                0 if label.contains("画") => 3,
                0 if label.contains("音乐") => 5,
                0 if label.contains("便笺") => 4,
                0 => 6,
                1 => 4,
                2 => 4,
                3 => {
                    if matches!(v["ext"].as_str(), Some("mp3" | "wav" | "ogg")) {
                        5
                    } else {
                        3
                    }
                }
                5 if v["bin"] == true => 1,
                5 => 0,
                _ => 4,
            };
            let key = (1u64 << 53) + n as u64;
            if !self.frame.cached(key) {
                macro_rules! art {
                    ($name:literal) => {
                        include_bytes!(concat!("../../../assets/desktop/fallback/", $name, ".svg")).as_slice()
                    };
                }
                let assets = [
                    art!("computer"),
                    art!("trash"),
                    art!("browser"),
                    art!("paint"),
                    art!("note"),
                    art!("music"),
                    art!("tools"),
                ];
                if let Some(mut im) = crate::house::scenes::gpu::svg(assets[n], 1.) {
                    for px in im.pixels_mut() {
                        let a = px[3];
                        if a > 0 && a < 255 {
                            for c in &mut px.0[0..3] {
                                *c = (*c as u32 * 255 / a as u32).min(255) as u8
                            }
                        }
                    }
                    self.frame.upload(key, im.width(), im.height(), &im);
                }
            }
            self.frame
                .sprite(key, r.map(|v| v * self.scale), [0., 0., 1., 1.], WHITE, 0.);
        }
    }
    fn tile(&mut self, g: &Grid, id: &str, b: Rect, big: bool, icon: f32, font: f32, col: Color) {
        let [x, y, w, h] = b;
        if g.selected.contains(id) {
            self.fill(b, self.active, 8.)
        } else if inside(self.pos, b) {
            self.fill(b, [1., 1., 1., 0.19], 8.)
        }
        let title = g.title(id);
        let edit = matches!(&g.edit,Some(Edit::Name(k)) if k==id);
        let text = if edit { &g.text } else { title };
        if big {
            self.image(g, id, [x + (w - icon) / 2., y + 4., icon, icon]);
            let mut lines = [String::new(), String::new()];
            let mut line = 0;
            let mut used = 0.;
            for c in text.chars() {
                let step = font * if c.is_ascii() { 0.54 } else { 1. };
                if used + step > w - 6. {
                    if line == 1 {
                        lines[1].pop();
                        lines[1].push('…');
                        break;
                    }
                    line = 1;
                    used = 0.;
                }
                lines[line].push(c);
                used += step;
            }
            if edit {
                self.fill([x, y + icon + 6., w, h - icon - 6.], self.surface, 5.)
            }
            for (i, v) in lines.iter().enumerate() {
                if !v.is_empty() {
                    self.label(
                        v,
                        x + w / 2.,
                        y + icon + 7. + i as f32 * (font + 3.),
                        font,
                        w - 6.,
                        if edit { self.ink } else { col },
                        false,
                    )
                }
            }
        } else {
            self.image(g, id, [x + 6., y + (h - icon) / 2., icon, icon]);
            let width = w - icon - 23.;
            let n = text.chars().count();
            let short = if n > 32 {
                format!("{}…", text.chars().take(31).collect::<String>())
            } else {
                text.to_string()
            };
            let approx = short
                .chars()
                .map(|c| if c.is_ascii() { 0.55 } else { 1. })
                .sum::<f32>()
                * font;
            self.label(
                &short,
                x + icon + 14. + width.min(approx) / 2.,
                y + (h - font * 1.32) / 2.,
                font,
                width,
                col,
                false,
            );
        }
        self.hits.push((Hit::File(id.into()), b));
    }
    fn group(&mut self, g: &Grid, group: &Group) {
        let bounds = g.bounds(group);
        let [x, y, w, h] = bounds;
        let style = group.style.as_ref().unwrap_or(&g.settings.style);
        let mut skin = if style.tint == "auto" {
            self.surface
        } else {
            rgba(&style.tint, 1.)
        };
        let text = ink(skin);
        skin[3] = if style.material == Material::Solid {
            1.
        } else {
            1. - style.transparency as f32 / 100.
        };
        self.panel(
            bounds,
            style.radius as f32,
            skin,
            if style.material == Material::Solid {
                0.
            } else {
                style.blur as f32
            },
            if style.material == Material::Liquid {
                style.bend as f32
            } else {
                0.
            },
        );
        self.hits.push((Hit::Group(group.id), bounds));
        let old = self.ink;
        self.ink = text;
        let items: Vec<_> = group
            .items
            .iter()
            .filter(|id| g.files.contains_key(*id))
            .collect();
        self.button(
            Hit::Flip(group.id),
            [x + 9., y + 10., 26., 26.],
            if group.fold { "›" } else { "⌄" },
            false,
        );
        let editing = matches!(g.edit,Some(Edit::Title(i)) if i==group.id);
        let name = if editing { &g.text } else { &group.name };
        let size = if style.playful { 17. } else { 15. };
        let width = (w - 105.).max(48.);
        let center = (x + 37. + (name.chars().count() as f32 * size).min(width) / 2.) * self.scale;
        if text == WHITE {
            self.frame.styled_label(
                name,
                [center, (y + 13.) * self.scale],
                size * self.scale,
                width * self.scale,
                true,
                style.playful,
                SHADOW,
            )
        }
        self.frame.styled_label(
            name,
            [center, (y + 12.) * self.scale],
            size * self.scale,
            width * self.scale,
            true,
            style.playful,
            text,
        );
        if style.count {
            self.label(
                &items.len().to_string(),
                x + w - 57.,
                y + 15.,
                12.,
                25.,
                text,
                true,
            )
        }
        self.button(
            Hit::More(group.id),
            [x + w - 43., y + 9., 32., 28.],
            if group.lock { "▣" } else { "•••" },
            false,
        );
        self.ink = old;
        if group.fold {
            return;
        }
        let (cols, dy) = grid(w, group.big, style);
        let rows = ((h - 46.) / dy).floor().max(1.) as usize;
        let first = g
            .scroll
            .get(&group.id)
            .copied()
            .unwrap_or(0)
            .min(items.len().div_ceil(cols).saturating_sub(rows))
            * cols;
        if items.is_empty() {
            self.label(
                "拖放文件到这里",
                x + w / 2.,
                y + (h + 24.) / 2.,
                12.,
                w - 16.,
                text,
                false,
            )
        }
        let dx = (w - 16.) / cols as f32;
        for (n, id) in items.iter().skip(first).take(rows * cols).enumerate() {
            let top = y + 47. + (n / cols) as f32 * dy;
            let height = dy.min(y + h - top - 1.);
            if height < 20. {
                continue;
            }
            let big = group.big && height >= style.icon as f32 + 22.;
            self.tile(
                g,
                id,
                [x + 8. + (n % cols) as f32 * dx, top, dx - 2., height],
                big,
                if big {
                    style.icon as f32
                } else {
                    (style.icon as f32 * 0.435).min(height - 3.)
                },
                style.text as f32,
                text,
            );
        }
    }
}
impl Grid {
    pub(super) fn results(&self) -> Vec<String> {
        let q = self.text.to_lowercase();
        let mut ids: Vec<_> = self
            .files
            .iter()
            .filter(|(k, v)| {
                let group = self.origin(k);
                (self.filter == 0 || group == self.filter)
                    && (q.is_empty()
                        || self.title(k).to_lowercase().contains(&q)
                        || v["ext"].as_str().is_some_and(|s| s.contains(&q))
                        || self
                            .group(group)
                            .is_some_and(|g| g.name.to_lowercase().contains(&q)))
            })
            .map(|(k, _)| k.clone())
            .collect();
        ids.sort_by_cached_key(|k| self.title(k).to_lowercase());
        ids
    }
    fn results_view(&self, p: &mut Painter) {
        let [l, t, w, h] = self.work;
        let w = (w - 24.).min(470.);
        let height = (h - 74.).min(516.);
        let b = [l + 12., t + h - height - 62., w, height];
        let [x, y, _, _] = b;
        p.panel(b, 16., p.surface, 10., 56.);
        p.hits.push((Hit::Back, b));
        let ids = self.results();
        p.label(
            if self.text.is_empty() {
                "搜索文件、文件夹或格子"
            } else {
                &self.text
            },
            x + 130.,
            y + 14.,
            16.,
            w - 124.,
            p.ink,
            false,
        );
        p.label(
            &format!("{} 项", ids.len()),
            x + w - 71.,
            y + 16.,
            12.,
            60.,
            p.ink,
            false,
        );
        p.button(Hit::Close, [x + w - 40., y + 8., 30., 30.], "×", false);
        let mut left = x + 10.;
        let mut top = y + 49.;
        for (id, name) in
            std::iter::once((0, "全部")).chain(self.layout.boxes.iter().map(|g| (g.id, g.name.as_str())))
        {
            let tw = (name.chars().count() as f32 * 12. + 20.).min(w - 20.);
            if left + tw > x + w - 8. {
                left = x + 10.;
                top += 30.
            }
            if top > y + height * 0.35 {
                break;
            }
            p.button(Hit::Tab(id), [left, top, tw, 27.], name, id == self.filter);
            left += tw + 3.;
        }
        top += 35.;
        let count = ((y + height - top - 4.) / 37.).floor().max(0.) as usize;
        let start = self
            .scroll
            .get(&0)
            .copied()
            .unwrap_or(0)
            .min(ids.len().saturating_sub(count));
        for id in ids.iter().skip(start).take(count) {
            p.tile(self, id, [x + 9., top, w - 148., 37.], false, 21., 13., p.ink);
            let name = self
                .group(self.origin(id))
                .map_or("散放图标", |g| g.name.as_str());
            p.label(name, x + w - 71., top + 10., 11.5, 115., p.ink, false);
            p.hits
                .push((Hit::File(id.clone()), [x + w - 135., top, 125., 37.]));
            top += 37.;
        }
        if ids.is_empty() {
            p.label(
                "没有匹配的文件",
                x + w / 2.,
                top + 20.,
                14.,
                w - 32.,
                p.ink,
                false,
            )
        }
    }
    pub fn draw(&mut self, frame: &mut Frame, theme: &str) {
        frame.backdrop();
        let palette = crate::themes::palette(theme);
        let palette = &palette["palette"];
        let color = |id: &str| rgba(palette[id].as_str().unwrap_or("#ffffff"), 1.);
        let mut surface = color("surface");
        surface[3] = 0.66;
        let mut active = color("selection");
        active[3] = 0.80;
        let mut p = Painter {
            frame,
            scale: self.scale,
            hits: vec![],
            pos: self.pos,
            surface,
            active,
            ink: color("ink"),
        };
        let [l, t, w, h] = self.work;
        let mut occupied = BTreeSet::new();
        let rows = (((h - 55.) / 98.).floor() as u32).max(1);
        let cols = ((w / 84.).floor() as u32).max(1);
        for (id, cell) in &self.layout.loose {
            if !self.files.contains_key(id) {
                continue;
            }
            let free = self.layout.free.get(id).filter(|_| !self.settings.align_icons);
            let mut slot = cell[0].saturating_mul(rows).saturating_add(cell[1]);
            let valid = |n: u32| {
                let r = [
                    l + 6. + (n / rows) as f32 * 84.,
                    t + 5. + (n % rows) as f32 * 98.,
                    80.,
                    94.,
                ];
                !occupied.contains(&n) && !self.layout.boxes.iter().any(|g| overlaps(r, self.bounds(g)))
            };
            if free.is_none() && (slot >= rows * cols || !valid(slot)) {
                let Some(next) = (0..rows * cols).find(|n| valid(*n)) else {
                    continue;
                };
                slot = next
            }
            occupied.insert(slot);
            let (x, y) = free.map_or(
                (6. + (slot / rows) as f32 * 84., 5. + (slot % rows) as f32 * 98.),
                |v| (v[0] as f32, v[1] as f32),
            );
            p.tile(
                self,
                id,
                constrain([l + x, t + y, 81., 94.], self.work),
                true,
                46.,
                12.,
                WHITE,
            );
        }
        for group in &self.layout.boxes {
            p.group(self, group)
        }
        let launch = [l + 12., t + h - 52., 184., 40.];
        p.panel(launch, 18., surface, 6., 58.);
        p.button(Hit::Search, launch, "", self.search);
        p.symbol("search", l + 25., t + h - 40.);
        p.label("搜索桌面", l + 81., t + h - 41., 13., 78., p.ink, false);
        p.fill([l + 135., t + h - 43., 51., 22.], active, 7.);
        p.label("Ctrl F", l + 160., t + h - 40., 11., 42., p.ink, true);
        if self.search {
            self.results_view(&mut p)
        }
        for (m, menu) in self.menus.iter().enumerate() {
            let b = self.menu_bounds(menu);
            p.panel(b, 12., surface, 10., 65.);
            p.hits.push((Hit::Back, b));
            for (i, (key, label)) in menu.rows.iter().enumerate() {
                let y = b[1] + 6. + i as f32 * 32.;
                let r = [b[0] + 6., y, b[2] - 12., 32.];
                let chosen = menu.selected == Some(i);
                if chosen || inside(self.pos, r) {
                    p.fill(r, active, 7.)
                }
                if m == 0
                    || matches!(
                        *key,
                        "txt" | "docx" | "xlsx" | "folder" | "import" | "exportLayout"
                    )
                {
                    p.symbol(key, b[0] + 16., y + 7.);
                    p.label(
                        label,
                        b[0] + 44. + label.chars().count() as f32 * 6.5,
                        y + 7.,
                        13.,
                        b[2] - 76.,
                        p.ink,
                        false,
                    );
                } else {
                    p.label(
                        label,
                        b[0] + 20. + label.chars().count() as f32 * 6.5,
                        y + 7.,
                        13.,
                        b[2] - 52.,
                        p.ink,
                        false,
                    );
                }
                if let Some(short) = match *key {
                    "paste" => Some("Ctrl V"),
                    "list" => Some("F5"),
                    "search" => Some("Ctrl F"),
                    _ => None,
                } {
                    p.label(short, b[0] + b[2] - 38., y + 9., 11., 50., p.ink, false)
                }
                if self.branch(key) {
                    p.label("›", b[0] + b[2] - 20., y + 3., 18., 18., p.ink, true)
                }
                p.hits.push((Hit::Command(m, i), r));
            }
        }
        if let Some(Drag::Band(start, _)) = &self.drag {
            p.fill(rect(*start, self.pos), [0.3, 0.65, 1., 0.33], 3.)
        }
        if let Some(Drag::Files(_, id)) = &self.drag
            && self.press.is_none()
            && self.files.contains_key(id)
        {
            p.image(self, id, [self.pos[0] - 21., self.pos[1] - 21., 42., 42.]);
        }
        if let Some((notice, _)) = &self.notice {
            p.fill([l + w / 2. - 180., t + h - 55., 360., 38.], SHADOW, 15.);
            p.label(notice, l + w / 2., t + h - 46., 13., 348., WHITE, false);
        }
        if self.editor.is_some() {
            self.panel(&mut p)
        }
        self.hits = p.hits;
    }
}
