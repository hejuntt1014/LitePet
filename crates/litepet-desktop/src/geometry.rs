use bytemuck::{Pod, Zeroable};
use std::{collections::HashMap, ops::Range};

pub type Color = [f32; 4];
pub type Rect = [f32; 4];

#[derive(Clone, Copy)]
pub struct Paint {
    pub from: Color,
    pub to: Color,
    pub angle: f32,
    pub stops: [f32; 2],
}
impl From<Color> for Paint {
    fn from(c: Color) -> Self {
        Self {
            from: c,
            to: c,
            angle: 0.,
            stops: [0., 1.],
        }
    }
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(crate) struct Vertex {
    position_uv: [f32; 4],
    color: Color,
    // signed offset from centre and half extents
    distance: [f32; 4],
    // radius, inner stroke, feather, shape type
    style: [f32; 4],
    end: Color,
    gradient: [f32; 4],
}

pub(crate) struct Texture {
    pub bind: wgpu::BindGroup,
    pub seen: u64,
    pub size: [f32; 2],
}
pub type Rasterizer = fn(&str, u32, bool, bool) -> Option<image::RgbaImage>;
pub struct Frame {
    pub label_rasterizer: Option<Rasterizer>,
    pub(crate) device: super::Device,
    pub(crate) textures: HashMap<u64, Texture>,
    pub(crate) vertices: Vec<Vertex>,
    pub(crate) batches: Vec<(u64, Range<u32>)>,
    pub(crate) tick: u64,
    pub(crate) split: Option<usize>,
    pub(crate) viewport: [f32; 2],
}
impl Frame {
    pub fn coordinates(&mut self, width: f32, height: f32) {
        self.viewport = [2. / width, -2. / height];
    }
    pub fn forget_scene(&mut self) {
        // Keep labels and icons on theme changes, drop the old scene immediately.
        self.textures.retain(|key, _| *key >= 1 << 50);
    }
    pub fn begin(&mut self, width: f32, height: f32) {
        self.tick += 1;
        self.split = None;
        self.viewport = [2. / width, -2. / height];
        self.vertices.clear();
        self.batches.clear();
    }
    fn batch(&mut self, id: u64, n: u32) {
        let i = self.vertices.len() as u32;
        if let Some((last, range)) = self.batches.last_mut()
            && *last == id
        {
            range.end += n;
        } else {
            self.batches.push((id, i..i + n))
        }
    }
    fn vertex(&self, r: Rect, paint: Paint, style: [f32; 4]) -> Vertex {
        let (s, c) = paint.angle.to_radians().sin_cos();
        let width = (s.abs() * r[2] + c.abs() * r[3]).max(0.0001);
        Vertex {
            position_uv: [0.; 4],
            color: paint.from,
            distance: [0., 0., r[2] * 0.5, r[3] * 0.5],
            style,
            end: paint.to,
            gradient: [s / width, -c / width, paint.stops[0], paint.stops[1]],
        }
    }
    fn xy(&self, x: f32, y: f32, u: f32, v: f32) -> [f32; 4] {
        [x * self.viewport[0] - 1., y * self.viewport[1] + 1., u, v]
    }
    pub fn triangles(&mut self, r: Rect, paint: Paint, points: impl Iterator<Item = [f32; 2]>) {
        let mut v = self.vertex(r, paint, [0.; 4]);
        let mut n = 0;
        for [x, y] in points {
            v.position_uv = self.xy(x, y, 0., 0.);
            v.distance[0] = x - r[0] - r[2] * 0.5;
            v.distance[1] = y - r[1] - r[3] * 0.5;
            self.vertices.push(v);
            n += 1;
        }
        if n > 0 {
            let end = self.vertices.len() as u32;
            if let Some((0, range)) = self.batches.last_mut() {
                range.end = end
            } else {
                self.batches.push((0, end - n..end))
            }
        }
    }
    pub fn rect(&mut self, r: Rect, paint: impl Into<Paint>, radius: f32, stroke: f32, blur: f32) {
        let [x, y, w, h] = r;
        if w <= 0. || h <= 0. {
            return;
        }
        let p = paint.into();
        if p.from[3] <= 0. && p.to[3] <= 0. {
            return;
        }
        let mut v = self.vertex(r, p, [radius.min(w.min(h) * 0.5), stroke, blur, 1.]);
        let pad = blur * 1.65;
        let hw = w * 0.5;
        let hh = h * 0.5;
        self.batch(0, 6);
        for [a, b] in CORNERS {
            let dx = (2. * a - 1.) * (hw + pad);
            let dy = (2. * b - 1.) * (hh + pad);
            v.position_uv = self.xy(x + hw + dx, y + hh + dy, a, b);
            v.distance[0] = dx;
            v.distance[1] = dy;
            self.vertices.push(v)
        }
    }
    /// Freeze just the background, then composite independent glass lenses.
    pub fn backdrop(&mut self) {
        if self.split.is_some() {
            return;
        }
        self.split = Some(self.batches.len());
        self.glass(
            [0., 0., 2. / self.viewport[0], -2. / self.viewport[1]],
            0.,
            0.,
            0.,
            [0.; 4],
        );
    }
    pub fn glass(&mut self, r: Rect, radius: f32, blur: f32, bend: f32, tint: Color) {
        self.backdrop();
        let [x, y, w, h] = r;
        let mut v = self.vertex(r, tint.into(), [radius.min(w.min(h) * 0.5), blur, bend, 3.]);
        self.batch(u64::MAX, 6);
        for [a, b] in CORNERS {
            v.position_uv = self.xy(x + a * w, y + b * h, a, b);
            v.distance[0] = (a - 0.5) * w;
            v.distance[1] = (b - 0.5) * h;
            self.vertices.push(v)
        }
    }
    pub fn cached(&self, key: u64) -> bool {
        self.textures.contains_key(&key)
    }
    /// Texture pixels are straight-alpha BGRA. Keys must be nonzero and immutable.
    pub fn upload(&mut self, key: u64, w: u32, h: u32, pixels: &[u8]) {
        if key == 0 || w == 0 || h == 0 || pixels.len() != w as usize * h as usize * 4 {
            return;
        }
        self.textures.entry(key).or_insert_with(|| Texture {
            size: [w as f32, h as f32],
            bind: self.device.texture(w, h, pixels),
            seen: self.tick,
        });
    }
    pub fn sprite(&mut self, key: u64, r: Rect, uv: Rect, tint: Color, angle: f32) {
        let Some(t) = self.textures.get_mut(&key) else {
            return;
        };
        t.seen = self.tick;
        let [x, y, w, h] = r;
        let (sin, cos) = angle.sin_cos();
        let mut v = self.vertex(r, tint.into(), [0., 0., 0., 2.]);
        self.batch(key, 6);
        for [a, b] in CORNERS {
            let dx = (a - 0.5) * w;
            let dy = (b - 0.5) * h;
            v.position_uv = self.xy(
                x + w * 0.5 + dx * cos - dy * sin,
                y + h * 0.5 + dy * cos + dx * sin,
                uv[0] + a * uv[2],
                uv[1] + b * uv[3],
            );
            self.vertices.push(v);
        }
    }
}
const CORNERS: [[f32; 2]; 6] = [[0., 0.], [1., 0.], [0., 1.], [0., 1.], [1., 0.], [1., 1.]];

impl Frame {
    pub fn label(&mut self, text: &str, center: [f32; 2], pixels: f32, width: f32, bold: bool, color: Color) {
        self.styled_label(text, center, pixels, width, bold, false, color);
    }
    pub fn styled_label(
        &mut self,
        text: &str,
        center: [f32; 2],
        pixels: f32,
        width: f32,
        bold: bool,
        playful: bool,
        color: Color,
    ) {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let Some(raster) = self.label_rasterizer else {
            return;
        };
        let height = pixels.round().clamp(6., 168.) as u32;
        let mut hash = DefaultHasher::new();
        (text, height, bold, playful).hash(&mut hash);
        let key = hash.finish() | (1 << 63);
        if !self.cached(key) {
            let Some(image) = raster(text, height, bold, playful) else {
                return;
            };
            self.upload(key, image.width(), image.height(), &image);
        }
        let Some(t) = self.textures.get(&key) else { return };
        let [w, h] = t.size;
        let k = (width / w).min(pixels / height as f32);
        self.sprite(
            key,
            [(center[0] - w * k * 0.5).round(), center[1].round(), w * k, h * k],
            [0., 0., 1., 1.],
            color,
            0.,
        );
    }
}
