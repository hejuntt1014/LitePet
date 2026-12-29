//! Screen projection for immediate-mode GPUI drawing. Paths, sprites, shadows,
//! labels and mouse input all use the same affine map, even in a scrolled card.
use gpui::{Bounds, BoxShadow, Corners, PaintQuad, Pixels, Point, RenderImage, Window, point, px};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub(crate) struct Projection {
    bounds: Bounds<Pixels>,
    zoom: f32,
}

impl Projection {
    pub(crate) fn new(bounds: Bounds<Pixels>) -> Option<Self> {
        let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        if !w.is_finite() || !h.is_finite() || w < 1. || h < 1. {
            return None;
        }
        // Keep the rails in the same part of the frame on scaled desktops.
        // Portrait views gain vertical room rather than cropping both ends
        // of a station or changing the aspect ratio of a passenger.
        let zoom = (h / 900.).min(w / 680.).max(h / 1400.);
        Some(Self { bounds, zoom })
    }

    pub(crate) fn dimensions(self) -> (f32, f32) {
        (
            f32::from(self.bounds.size.width) / self.zoom,
            f32::from(self.bounds.size.height) / self.zoom,
        )
    }

    pub(crate) fn local(self, pos: Point<Pixels>) -> Option<(f32, f32)> {
        if !self.bounds.contains(&pos) {
            return None;
        }
        let delta = pos - self.bounds.origin;
        Some((f32::from(delta.x) / self.zoom, f32::from(delta.y) / self.zoom))
    }

    fn project(self, rect: Bounds<Pixels>) -> Bounds<Pixels> {
        let mut result = rect.map(|v| v * self.zoom);
        result.origin += self.bounds.origin;
        result
    }
}

pub(crate) struct Painter<'a> {
    pub(crate) inner: &'a mut Window,
    map: Projection,
}

impl<'a> Painter<'a> {
    pub fn new(inner: &'a mut Window, map: Projection) -> Self {
        Self { inner, map }
    }
    pub fn at(&self, x: f32, y: f32) -> Point<Pixels> {
        self.map.bounds.origin + point(px(x * self.zoom()), px(y * self.zoom()))
    }
    pub fn zoom(&self) -> f32 {
        self.map.zoom
    }
    pub fn scale_factor(&self) -> f32 {
        self.zoom() * self.inner.scale_factor()
    }

    pub fn paint_quad(&mut self, mut quad: PaintQuad) {
        let z = self.zoom();
        quad.bounds = self.map.project(quad.bounds);
        if !quad.bounds.intersects(&self.map.bounds) {
            return;
        }
        quad.corner_radii = quad.corner_radii.map(|v| *v * z);
        quad.border_widths = quad.border_widths.map(|v| *v * z);
        self.inner.paint_quad(quad);
    }

    pub fn paint_drop_shadows(
        &mut self,
        rect: Bounds<Pixels>,
        radius: Corners<Pixels>,
        shadows: &[BoxShadow],
    ) {
        let z = self.zoom();
        let rect = self.map.project(rect);
        let radius = radius.map(|v| *v * z);
        for s in shadows {
            let shadow = BoxShadow {
                color: s.color,
                inset: s.inset,
                offset: s.offset.map(|v| v * z),
                blur_radius: s.blur_radius * z,
                spread_radius: s.spread_radius * z,
            };
            self.inner.paint_drop_shadows(rect, radius, &[shadow]);
        }
    }

    pub fn draw_image(&mut self, clip: Bounds<Pixels>, at: Bounds<Pixels>, image: Arc<RenderImage>) {
        let clip = self.map.project(clip);
        if clip.intersects(&self.map.bounds) {
            let _ = self
                .inner
                .paint_image(clip, self.map.project(at), Corners::default(), image, 0, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ambience::brush::rect;

    #[test]
    fn translated_preview_maps_mouse_and_paint_to_the_same_cell() {
        for (w, h) in [(164., 87.), (1920., 1080.), (375., 834.), (3840., 2160.)] {
            let b = rect(52., 71., w, h);
            let view = Projection::new(b).unwrap();
            let (width, height) = view.dimensions();
            let r = view.project(rect(0., 0., width, height));
            assert_eq!(r.origin, b.origin);
            assert!((f32::from(r.size.height) - h).abs() < 0.01);
            assert!((f32::from(r.size.width) - w).abs() < 0.01);
            let (x, y) = view.local(point(px(52. + w / 2.), px(71. + h / 2.))).unwrap();
            assert!((x - width / 2.).abs() < 0.01 && (y - height / 2.).abs() < 0.01);
            assert!(view.local(point(px(0.), px(0.))).is_none());
        }
        assert!(Projection::new(rect(0., 0., 0., 800.)).is_none());
    }
}
