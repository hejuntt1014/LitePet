//! A small immediate image while the full seasonal set is prepared.
use super::Line;
use crate::{ambience::brush::rect, paint::Painter};
use gpui::RenderImage;
use std::sync::Arc;

pub(super) fn image(line: Line) -> Arc<RenderImage> {
    let data: &[u8] = match line {
        Line::Sea => include_bytes!("../../../../assets/scenes/thumbs/card-day.jpg"),
        Line::Night => include_bytes!("../../../../assets/scenes/thumbs/sea-night.jpg"),
        Line::Stars => include_bytes!("../../../../assets/scenes/thumbs/card-night.jpg"),
    };
    let mut pixels = image::load_from_memory_with_format(data, image::ImageFormat::Jpeg)
        .expect("bundled train preview")
        .into_rgba8();
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    Arc::new(RenderImage::new([image::Frame::new(pixels)]))
}

pub(super) fn show(image: &Arc<RenderImage>, (w, h): (f32, f32), window: &mut Painter) {
    let dim = image.size(0);
    let (iw, ih) = (i32::from(dim.width) as f32, i32::from(dim.height) as f32);
    let k = (w / iw).max(h / ih);
    let crop = rect((w - iw * k) * 0.65, (h - ih * k) * 0.5, iw * k, ih * k);
    window.draw_image(rect(0., 0., w, h), crop, image.clone());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_line_has_a_complete_poster() {
        for line in [Line::Sea, Line::Night, Line::Stars] {
            let image = image(line);
            let dim = image.size(0);
            assert_eq!((i32::from(dim.width), i32::from(dim.height)), (480, 270));
            assert!(image.as_bytes(0).unwrap().chunks_exact(4).all(|p| p[3] == 255));
        }
    }
}
