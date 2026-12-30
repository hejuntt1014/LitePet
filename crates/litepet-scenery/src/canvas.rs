//! Shared drawing vocabulary for the GPUI preview and native wallpaper.
use gpui::{
    App, Bounds, BoxShadow, Corners, Hsla, LinearColorStop, PaintQuad, Pixels, Point, RenderImage, Window,
    point, px,
};
use litepet_desktop::{Color, Frame, Paint, Rect};
use std::sync::Arc;
pub enum Canvas<'a> {
    Ui(&'a mut Window, &'a mut App),
    Gpu(&'a mut Frame, Option<Point<Pixels>>),
}
pub fn color(c: Hsla) -> Color {
    let c = gpui::Rgba::from(c);
    [c.r, c.g, c.b, c.a]
}
pub fn rect(b: Bounds<Pixels>) -> Rect {
    [
        b.origin.x.into(),
        b.origin.y.into(),
        b.size.width.into(),
        b.size.height.into(),
    ]
}
#[derive(Clone, Copy)]
pub enum Ink {
    Flat(Hsla),
    Gradient(f32, LinearColorStop, LinearColorStop),
}
impl From<Hsla> for Ink {
    fn from(c: Hsla) -> Self {
        Self::Flat(c)
    }
}
impl From<gpui::Rgba> for Ink {
    fn from(c: gpui::Rgba) -> Self {
        Self::Flat(c.into())
    }
}
impl Ink {
    fn ui(self) -> gpui::Background {
        match self {
            Self::Flat(c) => c.into(),
            Self::Gradient(a, s, e) => gpui::linear_gradient(a, s, e),
        }
    }
    fn gpu(self) -> Paint {
        match self {
            Self::Flat(c) => color(c).into(),
            Self::Gradient(a, s, e) => Paint {
                from: color(s.color),
                to: color(e.color),
                angle: a,
                stops: [s.percentage, e.percentage],
            },
        }
    }
}
pub fn linear_gradient(angle: f32, a: LinearColorStop, b: LinearColorStop) -> Ink {
    Ink::Gradient(angle, a, b)
}
pub struct Quad(pub(crate) PaintQuad, Ink);
pub fn fill(b: Bounds<Pixels>, ink: impl Into<Ink>) -> Quad {
    let ink = ink.into();
    Quad(gpui::fill(b, ink.ui()), ink)
}
impl Quad {
    pub fn corner_radii(mut self, v: Pixels) -> Self {
        self.0 = self.0.corner_radii(v);
        self
    }
    pub fn border_widths(mut self, v: Pixels) -> Self {
        self.0 = self.0.border_widths(v);
        self
    }
    pub fn border_color(mut self, v: Hsla) -> Self {
        self.0 = self.0.border_color(v);
        self
    }
}
impl Canvas<'_> {
    pub fn paint_quad(&mut self, quad: Quad) {
        let Quad(q, ink) = quad;
        match self {
            Self::Ui(w, _) => w.paint_quad(q),
            Self::Gpu(f, _) => {
                let r = rect(q.bounds);
                let radius = q.corner_radii.top_left.into();
                f.rect(r, ink.gpu(), radius, 0., 0.);
                if q.border_widths.top > px(0.) {
                    f.rect(r, color(q.border_color), radius, q.border_widths.top.into(), 0.)
                }
            }
        }
    }
    pub fn paint_path(&mut self, path: gpui::Path<Pixels>, ink: impl Into<Ink>) {
        let ink = ink.into();
        match self {
            Self::Ui(w, _) => w.paint_path(path, ink.ui()),
            Self::Gpu(f, _) => f.triangles(
                rect(path.bounds),
                ink.gpu(),
                path.vertices
                    .iter()
                    .map(|v| [v.xy_position.x.into(), v.xy_position.y.into()]),
            ),
        }
    }
    pub fn paint_drop_shadows(&mut self, b: Bounds<Pixels>, corners: Corners<Pixels>, shadows: &[BoxShadow]) {
        match self {
            Self::Ui(w, _) => w.paint_drop_shadows(b, corners, shadows),
            Self::Gpu(f, _) => {
                for shadow in shadows {
                    let mut r = rect(b);
                    let spread = f32::from(shadow.spread_radius);
                    r[0] += f32::from(shadow.offset.x) - spread;
                    r[1] += f32::from(shadow.offset.y) - spread;
                    r[2] += spread * 2.;
                    r[3] += spread * 2.;
                    f.rect(
                        r,
                        color(shadow.color),
                        corners.top_left.into(),
                        0.,
                        shadow.blur_radius.into(),
                    );
                }
            }
        }
    }
    pub fn image(&mut self, clip: Bounds<Pixels>, at: Bounds<Pixels>, image: Arc<RenderImage>) {
        match self {
            Self::Ui(w, _) => {
                let _ = w.paint_image(clip, at, Corners::default(), image, 0, false);
            }
            Self::Gpu(f, _) => {
                let dest = rect(clip.intersect(&at));
                if dest[2] <= 0. || dest[3] <= 0. {
                    return;
                }
                let key = image.id.0 as u64 + 1;
                if !f.cached(key) {
                    let s = image.size(0);
                    if let Some(data) = image.as_bytes(0) {
                        f.upload(key, s.width.0 as u32, s.height.0 as u32, data);
                    }
                }
                let [x, y, w, h] = rect(at);
                f.sprite(
                    key,
                    dest,
                    [(dest[0] - x) / w, (dest[1] - y) / h, dest[2] / w, dest[3] / h],
                    [1.; 4],
                    0.,
                );
            }
        }
    }
    pub fn mouse_position(&self) -> Point<Pixels> {
        match self {
            Self::Ui(w, _) => w.mouse_position(),
            Self::Gpu(_, p) => p.unwrap_or(point(px(-1.), px(-1.))),
        }
    }
    pub fn is_window_hovered(&self) -> bool {
        match self {
            Self::Ui(w, _) => w.is_window_hovered(),
            Self::Gpu(_, p) => p.is_some(),
        }
    }
    pub fn scale_factor(&self) -> f32 {
        match self {
            Self::Ui(w, _) => w.scale_factor(),
            Self::Gpu(..) => 1.,
        }
    }
}
