//! Frosted panels sample a smaller, filtered copy of the original artwork.
//! The copy is shared by all cards, independent of scrolling, tint and size.
use super::{Arc, Bounds, ContentMask, Context, Hsla, Layers, Plate, RenderImage, Window};
use gpui::{Corners, fill, px};

#[derive(Default)]
pub(super) struct Filter {
    pub image: Option<Arc<RenderImage>>,
    pub requested: bool,
    pub toolbar: Option<Arc<RenderImage>>,
    started: bool,
}

impl Plate {
    pub(super) fn prepare_glass(&mut self, cx: &mut Context<Self>) {
        if self.filter.started {
            return;
        }
        let Some(source) = self.image.clone() else {
            return;
        };
        self.filter.requested = true;
        if !self.full {
            // The first card can paint before the original JPEG is decoded.
            // Bilinear enlargement of a second, smaller mip gives a similar
            // footprint without running a convolution on the UI thread.
            if self.filter.image.is_none() {
                self.filter.image = reduce(&source, 118., 216.).map(as_plate);
            }
            return;
        }
        self.filter.started = true;
        let job = cx.background_executor().spawn(async move {
            let image = soften(&source)?;
            let mut small = reduce(&image, 172., 316.)?;
            // Saturation and blur are baked once per wallpaper. No GPU
            // readback is needed as the header moves or the view scrolls.
            for pixel in small.pixels_mut() {
                let v = (pixel[0] as f32 * 0.0722) + (pixel[1] as f32 * 0.7152) + (pixel[2] as f32 * 0.2126);
                for c in &mut pixel.0[..3] {
                    *c = (v + (*c as f32 - v) * 1.45).round().clamp(0., 255.) as u8;
                }
            }
            let bar = as_plate(image::imageops::fast_blur(&small, 1.6));
            Some((image, bar))
        });
        cx.spawn(async move |weak, cx| {
            if let Some((image, bar)) = job.await {
                let _ = weak.update(cx, |this, cx| {
                    this.filter.toolbar = Some(bar);
                    if let Some(previous) = this.filter.image.replace(image) {
                        cx.defer(move |cx| cx.drop_image(previous, None));
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

fn as_plate(image: image::RgbaImage) -> Arc<RenderImage> {
    Arc::new(RenderImage::new([image::Frame::new(image)]))
}

fn reduce(source: &RenderImage, max_height: f32, max_width: f32) -> Option<image::RgbaImage> {
    use image::{ImageBuffer, Rgba, imageops};
    let size = source.size(0);
    let (width, height) = (size.width.0 as u32, size.height.0 as u32);
    // The filter treats the four opaque BGRA channels independently.
    let view = ImageBuffer::<Rgba<u8>, _>::from_raw(width, height, source.as_bytes(0)?)?;
    let scale = (max_height / height as f32).min(max_width / width as f32).min(1.);
    Some(imageops::thumbnail(
        &view,
        (width as f32 * scale).round() as u32,
        (height as f32 * scale).round() as u32,
    ))
}

fn soften(source: &RenderImage) -> Option<Arc<RenderImage>> {
    // At half the common logical window height, three 3×3 box passes plus
    // bilinear sampling approximate the 3px Gaussian in the desktop panel.
    let small = reduce(source, 384., 688.)?;
    Some(as_plate(image::imageops::fast_blur(&small, 1.45)))
}

pub(super) fn paint(window: &mut Window, cx: &gpui::App, bounds: Bounds, paper: Hsla, radius: f32) {
    if paper.a >= 1. || !window.is_visible() || !window.content_mask().bounds.intersects(&bounds) {
        return;
    }
    let key = (window.window_handle().window_id(), false);
    let Some(scene) = cx.try_global::<Layers>().and_then(|layers| layers.0.get(&key)) else {
        return;
    };
    let scene = scene.read(cx);
    let (Some(world), Some((plate, _))) = (scene.extent, &scene.plate) else {
        return;
    };
    let plate = plate.read(cx);
    let (Some(source), Some(soft)) = (&plate.image, &plate.filter.image) else {
        return;
    };
    let corners = Corners::all(px(radius.max(0.)));
    let dest = scene.theme.cover(world, source, false);
    window.with_content_mask(Some(ContentMask { bounds: world }), |window| {
        if window
            .paint_image(bounds, dest, corners, soft.clone(), 0, false)
            .is_ok()
        {
            scene.theme.panel_veil(window, world, bounds, corners);
            window.paint_quad(fill(bounds, paper).corner_radii(corners));
        }
    });
}

// Render several nested crops of the same plate. Only the narrow perimeter
// magnifies the underlying illustration; labels stay in the normal pixel grid.
pub(super) fn header(window: &mut Window, cx: &gpui::App, b: Bounds, p: super::super::Palette, radius: f32) {
    use gpui::{linear_color_stop, linear_gradient, point, size};
    let w = f32::from(b.size.width);
    let h = f32::from(b.size.height);
    if w < 24. || h < 12. || !window.content_mask().bounds.intersects(&b) {
        return;
    }
    let white = Hsla::white();
    let shade = if p.dark { Hsla::black() } else { p.ink };
    let light = if p.dark {
        p.surface.blend(white.opacity(0.05))
    } else {
        white
    };
    let r = radius.min(h / 2.);
    let corners = Corners::all(px(r));
    let key = (window.window_handle().window_id(), false);
    if let Some(view) = cx.try_global::<Layers>().and_then(|layers| layers.0.get(&key)) {
        let scene = view.read(cx);
        if let (Some(world), Some((plate, _))) = (scene.extent, &scene.plate) {
            let plate = plate.read(cx);
            if let (Some(source), Some(frost)) = (
                &plate.image,
                plate.filter.toolbar.as_ref().or(plate.filter.image.as_ref()),
            ) {
                let dest = scene.theme.cover(world, source, false);
                for n in 0..=5 {
                    let d = n as f32;
                    let edge = 1. - d / 5.;
                    let zoom = 1. + 0.043 * edge * edge;
                    let clip = Bounds::new(
                        b.origin + point(px(d), px(d)),
                        size(px(w - 2. * d), px(h - 2. * d)),
                    );
                    let mid = b.center();
                    let area = Bounds::new(
                        mid + (dest.origin - mid) * zoom,
                        size(dest.size.width * zoom, dest.size.height * zoom),
                    );
                    let corners = Corners::all(px((r - d).max(0.)));
                    let sample = if n < 2 { source } else { frost };
                    let _ = window.paint_image(clip, area, corners, sample.clone(), 0, false);
                }
            }
        }
    }
    let gradient = |angle, a: Hsla, lo, c: Hsla, hi| {
        linear_gradient(angle, linear_color_stop(a, lo), linear_color_stop(c, hi))
    };
    let alpha = if p.dark { 0.72 } else { 0.52 };
    window.paint_quad(
        fill(
            b,
            gradient(
                180.,
                light.opacity(alpha + 0.08),
                0.,
                p.surface.opacity(alpha - 0.055),
                1.,
            ),
        )
        .corner_radii(corners)
        .border_widths(px(0.65))
        .border_color(shade.opacity(0.16)),
    );
    let inset = Bounds::new(b.origin + point(px(0.8), px(0.8)), size(px(w - 1.6), px(h - 1.6)));
    let soft = Corners::all(px(r - 0.8));
    let strength = if p.dark { 0.18 } else { 0.7 };
    for (angle, power) in [(115., strength), (295., strength * 0.75)] {
        window.paint_quad(
            fill(
                inset,
                gradient(angle, white.opacity(power), 0., white.opacity(0.), 0.15),
            )
            .corner_radii(soft),
        );
    }
    window.paint_quad(
        fill(
            inset,
            gradient(180., shade.opacity(0.), 0.79, shade.opacity(0.075), 1.),
        )
        .corner_radii(soft)
        .border_widths(px(0.95))
        .border_color(white.opacity(strength)),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn softened_edge_keeps_interior_colors_and_source_pixels() {
        let source = as_plate(image::RgbaImage::from_fn(192, 48, |x, _| {
            if x < 96 {
                image::Rgba([20, 70, 180, 255])
            } else {
                image::Rgba([220, 70, 40, 255])
            }
        }));
        let soft = soften(&source).unwrap();
        let pixel = |plate: &RenderImage, x: usize| {
            let offset = 4 * (192 * 24 + x);
            <[u8; 4]>::try_from(&plate.as_bytes(0).unwrap()[offset..offset + 4]).unwrap()
        };
        assert_eq!(pixel(&source, 95), [20, 70, 180, 255]);
        assert_eq!(pixel(&source, 96), [220, 70, 40, 255]);
        assert_eq!(pixel(&soft, 32), pixel(&source, 32));
        assert_eq!(pixel(&soft, 160), pixel(&source, 160));
        let left = pixel(&soft, 95);
        let right = pixel(&soft, 96);
        assert!(20 < left[0] && left[0] < right[0] && right[0] < 220);
        assert!(180 > left[2] && left[2] > right[2] && right[2] > 40);
        assert_eq!((left[1], left[3]), (70, 255));
    }

    #[test]
    fn frost_plate_preserves_the_original_cover_geometry() {
        let renderer = gpui::SvgRenderer::new(Arc::new(()));
        let original = super::super::Theme::Frost.decode(renderer).unwrap();
        let blurred = soften(&original).unwrap();
        let size = blurred.size(0);
        assert!(size.width.0 <= 688 && size.height.0 <= 384);
        let source = original.size(0);
        let expected = size.height.0 as f32 * source.width.0 as f32 / source.height.0 as f32;
        assert!((size.width.0 as f32 - expected).abs() <= 0.5);
        assert!(blurred.as_bytes(0).unwrap().len() < original.as_bytes(0).unwrap().len() / 4);
    }
}
