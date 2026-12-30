use super::*;
use litepet_desktop::{Face, Paint};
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
        ((width - 20.) / (tile + 2.)).floor().max(1.) as usize,
        style.icon as f32 + 18. + 2. * (style.text as f32 + 4.),
    )
}
pub(super) struct Painter<'a> {
    frame: &'a mut Frame,
    scale: f32,
    pub(super) hits: Vec<(Hit, Rect)>,
    pos: Point,
    pub(super) surface: Color,
    accent: Color,
    pub(super) active: Color,
    pub(super) ink: Color,
}
impl Painter<'_> {
    pub(super) fn label(&mut self, text: &str, x: f32, y: f32, size: f32, w: f32, col: Color, bold: bool) {
        self.text(text, x, y, size, w, col, bold, Face::Ui, 0.5);
    }
    fn text(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        w: f32,
        col: Color,
        bold: bool,
        face: Face,
        anchor: f32,
    ) -> f32 {
        let s = self.scale;
        let shadow = if col == WHITE { 1.15 * s } else { 0. };
        self.frame.text(
            text,
            [x * s, y * s],
            size * s,
            w * s,
            bold,
            face,
            anchor,
            col,
            shadow,
        ) / s
    }
    pub(super) fn fill(&mut self, b: Rect, col: Color, r: f32) {
        self.frame
            .rect(b.map(|v| v * self.scale), col, r * self.scale, 0., 0.)
    }
    pub(super) fn panel(&mut self, b: Rect, r: f32, tint: Color, blur: f32, bend: f32) {
        let s = self.scale;
        let bounds = b.map(|v| v * s);
        let dark = ink(tint) == WHITE;
        self.frame.shadow(
            bounds,
            r * s,
            32. * s,
            15. * s,
            -15. * s,
            [0.025, 0.065, 0.17, if dark { 0.45 } else { 0.31 }],
        );
        self.frame.shadow(
            bounds,
            r * s,
            7. * s,
            2. * s,
            0.,
            [0.025, 0.065, 0.17, if dark { 0.15 } else { 0.09 }],
        );
        self.frame.glass(bounds, r * s, blur * s, bend * s, tint, s)
    }
    fn sheet(&mut self, b: Rect, style: &Style, launcher: bool) {
        let mut tint = self.surface;
        let base = if launcher { 5. } else { 9. };
        let mut blur = base + style.blur as f32 * (1. - base / 24.);
        if style.material == Material::Solid {
            tint[3] = 1.;
            blur = 0.;
        } else if launcher {
            tint[3] = 1. - style.transparency as f32 * 0.0068;
        }
        let bend = if style.material == Material::Liquid {
            style.bend as f32
        } else {
            0.
        };
        self.panel(b, style.radius as f32, tint, blur, bend)
    }
    fn chip(&mut self, b: Rect, active: bool) {
        let s = self.scale;
        let r = b.map(|v| v * s);
        let mut base = self.surface;
        base[3] = 0.48;
        if active {
            base[3] = 0.95;
            self.frame
                .shadow(r, 9. * s, 5. * s, 2. * s, -2. * s, [0.06, 0.15, 0.24, 0.28]);
            self.frame.rect(
                r,
                Paint {
                    from: base,
                    to: self.active,
                    angle: 145.,
                    stops: [0., 1.],
                },
                9. * s,
                0.,
                0.,
            );
            let mut line = self.accent;
            line[3] = 0.28;
            self.frame.rect(r, line, 9. * s, s, 0.);
        } else {
            self.fill(b, if inside(self.pos, b) { self.active } else { base }, 9.);
        }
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
            "create" | "icons" | "layout" => (4u64, "M4 4h6v6H4zm10 0h6v6h-6zM4 14h6v6H4zm10 0h6v6h-6z"),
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
            "close" => (15, "M6 6l12 12M6 18 18 6"),
            "open" => (16, "M6 9l6 6 6-6"),
            "next" => (17, "M9 6l6 6-6 6"),
            "more" => (18, "M4 12h.7m6.9 0h.7m6.9 0h.7"),
            "sort" => (20, "M3 6h9M3 12h6M3 18h4M16 5v15m-5-5 5 5 5-5"),
            "new" => (19, "M12 4v16M4 12h16"),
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
            if key == (1u64 << 54) + 3 {
                self.accent
            } else {
                self.ink
            },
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
    fn tile(
        &mut self,
        g: &Grid,
        id: &str,
        mut b: Rect,
        big: bool,
        icon: f32,
        font: f32,
        col: Color,
        bottom: f32,
    ) {
        let [x, y, w, h] = b;
        b[3] = h.min(bottom - y);
        if g.selected.contains(id) {
            self.fill(b, self.active, 8.)
        } else if inside(self.pos, b) {
            self.fill(b, [1., 1., 1., 0.19], 8.)
        }
        let title = g.title(id);
        let edit = matches!(&g.edit,Some(Edit::Name(k)) if k==id);
        let text = if edit { &g.text } else { title };
        if big {
            self.image(g, id, [x + (w - icon) / 2., y + 6., icon, icon]);
            if edit {
                self.fill([x, y + icon + 8., w, h - icon - 8.], self.surface, 5.)
            }
            self.text(
                text,
                x + w / 2.,
                y + icon + 10.,
                font,
                w - 6.,
                if edit { self.ink } else { col },
                false,
                Face::Tile,
                0.5,
            );
        } else {
            self.image(g, id, [x + 8., y + (h - icon) / 2., icon, icon]);
            self.text(
                text,
                x + icon + 16.,
                y + (h - font * 1.32) / 2.,
                font,
                w - icon - 24.,
                col,
                false,
                Face::Ui,
                0.,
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
        let editing = matches!(g.edit,Some(Edit::Title(i)) if i==group.id);
        let name = if editing { &g.text } else { &group.name };
        let (size, face) = if style.playful {
            (18., Face::Title)
        } else {
            (15., Face::Ui)
        };
        self.text(
            name,
            x + 40.,
            y + 24. - size * 0.66,
            size,
            w - if style.count { 110. } else { 86. },
            text,
            true,
            face,
            0.,
        );
        if style.count {
            self.text(
                &items.len().to_string(),
                x + w - 51.,
                y + 15.,
                12.,
                27.,
                text,
                true,
                Face::Number,
                0.5,
            );
        }
        for (id, left, symbol) in [
            (
                Hit::Flip(group.id),
                x + 9.,
                if group.fold { "next" } else { "open" },
            ),
            (
                Hit::More(group.id),
                x + w - 38.,
                if group.lock { "lock" } else { "more" },
            ),
        ] {
            self.button(id, [left, y + 10., 27., 28.], "", false);
            self.symbol(symbol, left + 5., y + 15.5);
        }
        self.ink = old;
        if group.fold {
            return;
        }
        let (cols, dy) = grid(w, group.big, style);
        let rows = ((h - 58.) / dy).floor().max(1.) as usize;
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
        let dx = if group.big {
            (style.icon as f32 + 36.).max(style.text as f32 * 5. + 20.) + 2.
        } else {
            w - 20.
        };
        let bottom = y + h - 12.;
        self.frame.clip_sprites_below(Some(bottom * self.scale));
        for (n, id) in items.iter().skip(first).take((rows + 1) * cols).enumerate() {
            let top = y + 48. + (n / cols) as f32 * dy;
            if top >= bottom {
                break;
            }
            let big = group.big && h >= style.icon as f32 + 81.;
            let height = if big { dy - 2. } else { dy.min(h - 60.) };
            let left = x + 11. + (n % cols) as f32 * dx;
            let tile = [left, top, dx - 2., height];
            self.tile(
                g,
                id,
                tile,
                big,
                if big {
                    style.icon as f32
                } else {
                    (style.icon as f32 * 20. / 46.).round().min(height - 3.)
                },
                style.text as f32 + if big { 0. } else { 1. },
                text,
                bottom,
            );
        }
        self.frame.clip_sprites_below(None);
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
    pub(super) fn search_bounds(&self) -> Rect {
        let [l, t, w, h] = self.work;
        let height = (h - 72.).min(520.);
        [l + 12., t + h - height - 60., (w - 24.).min(468.), height]
    }
    fn results_view(&self, p: &mut Painter) {
        let b = self.search_bounds();
        let [x, y, w, height] = b;
        p.sheet(b, &self.settings.style, false);
        p.hits.push((Hit::Back, b));
        let ids = self.results();
        let mut soft = p.ink;
        soft[3] = 0.83;
        p.symbol("search", x + 18., y + 19.);
        let query = if self.text.is_empty() {
            "搜索文件、文件夹或格子"
        } else {
            &self.text
        };
        let used = p.text(
            query,
            x + 49.,
            y + 17.,
            14.,
            w - 154.,
            if self.text.is_empty() { soft } else { p.ink },
            false,
            Face::Ui,
            0.,
        );
        if matches!(self.edit, Some(Edit::Query)) {
            let caret = if self.text.is_empty() { 0. } else { used };
            p.fill([x + 49. + caret, y + 18., 1., 18.], p.ink, 0.);
        }
        let count = format!("{} 项", ids.len());
        let cw = 26. + 7. * ids.len().to_string().len() as f32;
        let mut tint = p.surface;
        tint[3] = 0.48;
        p.fill([x + w - 48. - cw, y + 17., cw, 20.], tint, 10.);
        p.label(&count, x + w - 48. - cw / 2., y + 19., 11., cw - 4., soft, true);
        p.button(Hit::Close, [x + w - 40., y + 13., 27., 27.], "", false);
        p.symbol("close", x + w - 35., y + 18.);
        let mut left = x + 16.;
        let mut top = y + 55.;
        for (id, name) in
            std::iter::once((0, "全部")).chain(self.layout.boxes.iter().map(|g| (g.id, g.name.as_str())))
        {
            let tw = (name
                .chars()
                .map(|c| if c.is_ascii() { 7. } else { 12. })
                .sum::<f32>()
                + 18.)
                .min(w - 32.);
            if left + tw > x + w - 16. {
                left = x + 16.;
                top += 31.;
            }
            if top > y + height * 0.35 {
                break;
            }
            let active = id == self.filter;
            let r = [left, top, tw, 27.];
            p.chip(r, active);
            p.label(
                name,
                left + tw / 2.,
                top + 5.,
                12.,
                tw - 10.,
                if active { p.accent } else { p.ink },
                active,
            );
            p.hits.push((Hit::Tab(id), r));
            left += tw + 4.;
        }
        top += 34.;
        let bottom = y + height - 12.;
        let count = ((bottom - top) / 37.).floor().max(1.) as usize;
        let start = self
            .scroll
            .get(&0)
            .copied()
            .unwrap_or(0)
            .min(ids.len().saturating_sub(count));
        p.frame.clip_sprites_below(Some(bottom * p.scale));
        for id in ids.iter().skip(start).take(count + 1) {
            if top >= bottom {
                break;
            }
            let name = self
                .group(self.origin(id))
                .map_or("散放图标", |g| g.name.as_str());
            let row = [x + 12., top, w - 24., (bottom - top).min(37.)];
            if self.selected.contains(id) || inside(self.pos, row) {
                p.fill(row, p.active, 9.);
            }
            p.image(self, id, [x + 21., top + 8.5, 20., 20.]);
            let col = p.text(
                name,
                x + w - 20.,
                top + 10.,
                12.,
                (w - 24.) * 0.31,
                soft,
                false,
                Face::Ui,
                1.,
            );
            p.text(
                self.title(id),
                x + 51.,
                top + 9.,
                13.,
                w - 81. - col,
                p.ink,
                false,
                Face::Ui,
                0.,
            );
            p.hits.push((Hit::File(id.clone()), row));
            top += 37.;
        }
        p.frame.clip_sprites_below(None);
        if ids.is_empty() {
            p.label("没有匹配的文件", x + w / 2., top + 20., 14., w - 32., soft, false)
        }
    }
    pub fn draw(&mut self, frame: &mut Frame, theme: &str) {
        let palette = crate::themes::palette(theme);
        let palette = &palette["palette"];
        let color = |id: &str| rgba(palette[id].as_str().unwrap_or("#ffffff"), 1.);
        let style = &self.settings.style;
        let mut surface = if style.tint == "auto" {
            color("surface")
        } else {
            rgba(&style.tint, 1.)
        };
        let contrast = ink(surface);
        let matching = contrast == ink(color("surface"));
        let fg = if matching { color("ink") } else { contrast };
        let link = if matching {
            color("link")
        } else if contrast == WHITE {
            rgba("#a9e2ff", 1.)
        } else {
            rgba("#135780", 1.)
        };
        surface[3] = if style.material == Material::Solid {
            1.
        } else {
            1. - style.transparency as f32 * 0.0052
        };
        let mut active = surface;
        let mut accent = link;
        for i in 0..3 {
            active[i] = surface[i] * 0.65 + link[i] * 0.35;
            accent[i] = link[i] * 0.68 + fg[i] * 0.32;
        }
        active[3] = 0.65;
        let mut p = Painter {
            frame,
            scale: self.scale,
            hits: vec![],
            pos: self.pos,
            surface,
            active,
            ink: fg,
            accent,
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
                t + h,
            );
        }
        for group in &self.layout.boxes {
            p.group(self, group)
        }
        let launch = [l + 12., t + h - 52., 184., 40.];
        p.sheet(launch, style, true);
        p.button(Hit::Search, launch, "", false);
        p.symbol("search", l + 26., t + h - 41.);
        p.text(
            "搜索桌面",
            l + 51.,
            t + h - 41.,
            13.,
            78.,
            p.ink,
            false,
            Face::Ui,
            0.,
        );
        let mut key = surface;
        key[3] = 0.56;
        p.fill([l + 145., t + h - 42., 40., 20.], key, 7.);
        p.label("Ctrl F", l + 165., t + h - 40., 11., 39., p.ink, true);
        if self.search {
            self.results_view(&mut p)
        }
        for (m, menu) in self.menus.iter().enumerate() {
            let b = self.menu_bounds(menu);
            p.sheet(b, style, false);
            p.hits.push((Hit::Back, b));
            for (i, (key, label)) in menu.rows.iter().enumerate() {
                let y = b[1] + menu.row_y(i);
                if menu.divider(i) {
                    let mut line = p.ink;
                    line[3] = 0.15;
                    p.fill([b[0] + 16., y - 7., b[2] - 32., 1. / p.scale], line, 0.);
                }
                let r = [b[0] + 7., y, b[2] - 14., 34.];
                let chosen = menu.selected == Some(i);
                if chosen || inside(self.pos, r) {
                    p.fill(r, active, 10.)
                }
                let icon = m == 0
                    || matches!(
                        *key,
                        "txt" | "docx" | "xlsx" | "folder" | "import" | "exportLayout" | "panel" | "sky"
                    );
                let offset = if icon {
                    p.ink = accent;
                    p.symbol(key, b[0] + 17., y + 8.5);
                    p.ink = fg;
                    45.
                } else {
                    18.
                };
                p.text(
                    label,
                    b[0] + offset,
                    y + 8.,
                    13.,
                    b[2] - offset - 50.,
                    p.ink,
                    false,
                    Face::Ui,
                    0.,
                );
                if let Some(short) = match *key {
                    "paste" => Some("Ctrl V"),
                    "list" => Some("F5"),
                    "search" => Some("Ctrl F"),
                    _ => None,
                } {
                    p.text(
                        short,
                        b[0] + b[2] - 17.,
                        y + 9.,
                        11.,
                        50.,
                        p.ink,
                        false,
                        Face::Ui,
                        1.,
                    );
                }
                if self.branch(key) {
                    p.symbol("next", b[0] + b[2] - 33., y + 8.5)
                }
                p.hits.push((Hit::Command(m, i), r));
            }
        }
        if let Some(Drag::Box(id, start, _, edge)) = &self.drag
            && *start != self.pos
            && let Some(group) = self.group(*id)
        {
            let hint = if edge.iter().any(|v| *v) {
                format!("{:.0} × {:.0}", group.w, group.h)
            } else {
                format!("{:.0}, {:.0}", group.x, group.y)
            };
            let width = hint.chars().count() as f32 * 6.8 + 17.;
            let b = constrain([self.pos[0] + 13., self.pos[1] + 16., width, 25.], self.work);
            p.fill(b, [0.04, 0.1, 0.19, 0.84], 8.);
            p.label(&hint, b[0] + width / 2., b[1] + 4., 12., width - 8., WHITE, true);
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
