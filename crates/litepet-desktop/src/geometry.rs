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
#[derive(Clone, Copy, Hash)]
pub enum Face {
    Ui,
    Title,
    Number,
    Tile,
}
pub type Rasterizer = fn(&str, u32, bool, Face, u32) -> Option<image::RgbaImage>;
pub struct Frame {
    pub(crate) sprite_bottom: Option<f32>,
    pub label_rasterizer: Option<Rasterizer>,
    pub(crate) device: super::Device,
    pub(crate) textures: HashMap<u64, Texture>,
    pub(crate) vertices: Vec<Vertex>,
    pub(crate) batches: Vec<(u64, Range<u32>)>,
    pub(crate) tick: u64,
    pub(crate) lenses: Vec<(usize, Rect, bool)>,
    pub(crate) reduction: Option<Range<u32>>,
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
        self.lenses.clear();
        self.reduction = None;
        self.viewport = [2. / width, -2. / height];
        self.vertices.clear();
        self.batches.clear();
    }
    fn batch(&mut self, id: u64, n: u32) {
        let i = self.vertices.len() as u32;
        if let Some((last, range)) = self.batches.last_mut()
            && *last == id
            && id != u64::MAX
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
    pub fn radial(&mut self, bounds: Rect, color: Color) {
        let first = self.vertices.len();
        self.rect(bounds, color, 0., 0., 0.);
        for v in &mut self.vertices[first..] {
            v.style[3] = 5.;
        }
    }
    /// A round-ended, antialiased segment. Streaks share the untextured batch.
    pub fn streak(&mut self, from: [f32; 2], to: [f32; 2], width: f32, color: Color) {
        let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
        let length = dx.hypot(dy).max(0.001);
        let (cos, sin) = (dx / length, dy / length);
        let pad = width * 0.5 + 1.5;
        let mut v = self.vertex(
            [0., 0., length, width],
            color.into(),
            [width * 0.5, length, 0., 6.],
        );
        self.batch(0, 6);
        for [a, b] in CORNERS {
            let (x, y) = (a * (length + 2. * pad) - pad, (2. * b - 1.) * pad);
            v.position_uv = self.xy(from[0] + x * cos - y * sin, from[1] + y * cos + x * sin, x, y);
            self.vertices.push(v);
        }
    }
    /// The shadow must stay outside the lens, including when the tint is clear.
    pub fn shadow(&mut self, r: Rect, radius: f32, blur: f32, down: f32, spread: f32, color: Color) {
        let first = self.vertices.len();
        self.rect(r, color, radius, 0., blur);
        for v in &mut self.vertices[first..] {
            v.style[3] = -1.;
            v.gradient = [down, spread, 0., 1.];
        }
    }
    pub fn glass(&mut self, r: Rect, radius: f32, blur: f32, bend: f32, tint: Color, scale: f32) {
        let [x, y, w, h] = r;
        if tint[3] >= 1. {
            self.rect(r, tint, radius, 0., 0.);
            return;
        }
        // Reduce large blur footprints before filtering so fine text cannot alias through the glass.
        let reduce = blur >= 4.;
        if reduce && self.reduction.is_none() {
            let first = self.vertices.len() as u32;
            let mut quad = self.vertex(r, tint.into(), [0., 0., 0., 4.]);
            for [a, b] in CORNERS {
                quad.position_uv = [a * 2. - 1., 1. - b * 2., a, b];
                self.vertices.push(quad);
            }
            self.reduction = Some(first..first + 6);
        }
        let pad = 5. + blur * 3. + bend * 0.5;
        self.lenses.push((
            self.batches.len(),
            [x - pad, y - pad, x + w + pad, y + h + pad],
            reduce,
        ));
        let mut v = self.vertex(r, tint.into(), [radius.min(w.min(h) * 0.5), blur, bend, 3.]);
        v.gradient[3] = scale;
        v.gradient[2] = if reduce { 4. } else { 1. };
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
    /// Limit the last visible row of unrotated list icons and text.
    pub fn clip_sprites_below(&mut self, y: Option<f32>) {
        self.sprite_bottom = y;
    }
    pub fn sprite(&mut self, key: u64, r: Rect, uv: Rect, tint: Color, angle: f32) {
        let Some(t) = self.textures.get_mut(&key) else {
            return;
        };
        t.seen = self.tick;
        let [x, y, w, mut h] = r;
        let mut uv = uv;
        if let Some(bottom) = self.sprite_bottom
            && angle == 0.
            && y + h > bottom
        {
            if bottom <= y {
                return;
            }
            uv[3] *= (bottom - y) / h;
            h = bottom - y;
        }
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
        self.text(text, center, pixels, width, bold, Face::Ui, 0.5, color, 0.);
    }
    /// Position is the top edge and horizontal anchor (0 left, 0.5 centre, 1 right).
    /// Limit the raster rather than stretching glyphs to fit narrow columns.
    pub fn text(
        &mut self,
        text: &str,
        pos: [f32; 2],
        pixels: f32,
        width: f32,
        bold: bool,
        face: Face,
        anchor: f32,
        color: Color,
        shadow: f32,
    ) -> f32 {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let Some(raster) = self.label_rasterizer else {
            return 0.;
        };
        if text.is_empty() || width < 1. {
            return 0.;
        }
        let height = pixels.round().clamp(6., 168.) as u32;
        let limit = (width.floor() as u32).min(4096);
        let mut hash = DefaultHasher::new();
        let pad = (shadow * 3.).ceil() as u32;
        (text, height, bold, face, limit, pad).hash(&mut hash);
        let key = hash.finish() | (1 << 63);
        if !self.cached(key) {
            let Some(image) = raster(text, height, bold, face, limit) else {
                return 0.;
            };
            let image = if pad > 0 {
                // Pack glyph and shadow coverage together. A moving panel reuses one texture.
                let (w, h) = (image.width() + pad * 2, image.height() + pad * 2);
                let mut mask = image::GrayImage::new(w, h);
                for (x, y, pixel) in image.enumerate_pixels() {
                    mask.put_pixel(x + pad, y + pad, image::Luma([pixel[3]]));
                }
                let shade = image::imageops::fast_blur(&mask, pad as f32 / 3.);
                image::RgbaImage::from_fn(w, h, |x, y| {
                    image::Rgba([
                        shade[(x, y.saturating_sub(pad / 4))][0],
                        255,
                        255,
                        mask[(x, y)][0],
                    ])
                })
            } else {
                image
            };
            self.upload(key, image.width(), image.height(), &image);
        }
        let Some(t) = self.textures.get(&key) else {
            return 0.;
        };
        let [w, h] = t.size;
        let used = w - pad as f32 * 2.;
        let first = self.vertices.len();
        self.sprite(
            key,
            [
                (pos[0] - used * anchor).round() - pad as f32,
                pos[1].round() - pad as f32,
                w,
                h,
            ],
            [0., 0., 1., 1.],
            color,
            0.,
        );
        if pad > 0 {
            for v in &mut self.vertices[first..] {
                v.style[3] = 2.25;
            }
        }
        used
    }
}
