//! The desktop uses the same painters and simulations as the settings preview.
use super::{Air, Bounds, Hsla, Playback, RenderImage, Theme, art, brush, decor, motes, tint};
use gpui::{linear_color_stop, point, px};
use litepet_scenery::{
    Railway,
    canvas::{Canvas, fill, linear_gradient},
};
use serde_json::Value;
use std::sync::Arc;

pub(super) fn wash(window: &mut Canvas, bounds: Bounds, degrees: f32, from: Hsla, to: Hsla) {
    window.paint_quad(fill(
        bounds,
        linear_gradient(degrees, linear_color_stop(from, 0.), linear_color_stop(to, 1.)),
    ));
}
pub(crate) fn svg(bytes: &[u8], scale: f32) -> Option<image::RgbaImage> {
    let tree = resvg::usvg::Tree::from_data(bytes, &Default::default()).ok()?;
    let size = tree.size().to_int_size().scale_by(scale)?;
    let mut pix = resvg::tiny_skia::Pixmap::new(size.width(), size.height())?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pix.as_mut(),
    );
    for pixel in pix.data_mut().chunks_exact_mut(4) {
        pixel.swap(0, 2)
    }
    image::RgbaImage::from_raw(size.width(), size.height(), pix.take())
}

pub(crate) struct DesktopScene {
    system: bool,
    rail: Option<Railway>,
    theme: Theme,
    plate: Option<Arc<RenderImage>>,
    uploaded: Option<(u64, litepet_desktop::Rect)>,
    particles: motes::Field,
}
impl DesktopScene {
    pub fn new(id: &str, air: &Value, w: f32, h: f32) -> anyhow::Result<Self> {
        let theme = Theme::parse(id);
        let rail = Railway::new(id, air, w, h);
        let plate = if rail.is_some() {
            None
        } else {
            let image = if id == "system" {
                let mut pixels =
                    image::DynamicImage::ImageRgb8(crate::wallpaper::system_background()).into_rgba8();
                for px in pixels.pixels_mut() {
                    px.0.swap(0, 2)
                }
                Some(Arc::new(RenderImage::new([image::Frame::new(pixels)])))
            } else if let Some(bytes) = theme.images().1 {
                Theme::decode_jpeg(bytes)
            } else {
                svg(
                    decor::drawing(theme).as_bytes(),
                    (w / 1680.).max(h / 960.).clamp(1., 2.),
                )
                .map(|im| Arc::new(RenderImage::new([image::Frame::new(im)])))
            };
            Some(image.ok_or_else(|| anyhow::anyhow!("无法解码桌面场景"))?)
        };
        Ok(Self {
            uploaded: None,
            system: id == "system",
            theme,
            rail,
            plate,
            particles: Default::default(),
        })
    }
    pub fn draw(
        &mut self,
        frame: &mut litepet_desktop::Frame,
        viewport: [f32; 2],
        air: &Value,
        dt: f32,
        animated: bool,
        pointer: Option<(i32, i32)>,
        dpi: f32,
    ) -> bool {
        let bounds = brush::rect(0., 0., viewport[0], viewport[1]);
        let pointer = pointer.map(|(x, y)| point(px(x as f32), px(y as f32)));
        if let Some(rail) = &mut self.rail {
            return rail.draw(Canvas::Gpu(frame, pointer), bounds, air, dt, animated);
        }
        // The viewport is immutable for the lifetime of a desktop surface. Release
        // the decoded CPU copy once the background has been uploaded.
        if let Some(plate) = self.plate.take() {
            let dest = self.theme.cover(bounds, &plate, true);
            let key = plate.id.0 as u64 + 1;
            let dims = plate.size(0);
            frame.upload(
                key,
                dims.width.0 as u32,
                dims.height.0 as u32,
                plate.as_bytes(0).unwrap(),
            );
            self.uploaded = Some((key, litepet_scenery::canvas::rect(dest)));
        }
        if let Some((key, dest)) = self.uploaded {
            frame.sprite(key, dest, [0., 0., 1., 1.], [1.; 4], 0.);
        }
        if self.system {
            return false;
        }
        // Particle sizes, pointer forces and vignette distances are in logical pixels.
        let bounds = brush::rect(0., 0., viewport[0] / dpi, viewport[1] / dpi);
        frame.coordinates(viewport[0] / dpi, viewport[1] / dpi);
        let pointer = pointer.map(|p| point(p.x / dpi, p.y / dpi));
        let mut canvas = Canvas::Gpu(frame, pointer);
        if self.theme == Theme::Terminal {
            wash(
                &mut canvas,
                bounds,
                115.,
                tint(0x1d335b, 0.5),
                tint(0x434886, 0.18),
            )
        }
        let air = Air::from_config(air, self.theme);
        air.paint(&mut canvas, bounds);
        let playback = Playback {
            effects: animated,
            interactive: pointer.is_some(),
            busy: false,
            fps: 30,
        };
        self.particles
            .paint(self.theme, air, playback, bounds, dt, &mut canvas);
        art::edge_shade(&mut canvas, bounds, self.theme);
        frame.coordinates(viewport[0], viewport[1]);
        false
    }
}
