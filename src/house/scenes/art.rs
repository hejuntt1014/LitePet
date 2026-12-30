//! One decoded plate per visible layer. The viewport crops it; resizing never
//! changes its atlas identity or forces an image decode.
use super::{Arc, Bounds, RenderImage, Window, brush::rect, decor, tint, wash};
use gpui::{ContentMask, Corners, Pixels, SvgRenderer, fill, linear_color_stop, linear_gradient};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Theme {
    Base,
    Pink,
    Paper,
    Terminal,
    Spring,
    Summer,
    Autumn,
    Winter,
    Frost,
    Kawaii,
    Xiaoke,
    Abyss,
    Post,
}
use Theme::*;

impl Theme {
    pub(super) fn parse(id: &str) -> Self {
        match id {
            "pink" => Pink,
            "paper" => Paper,
            "terminal" => Terminal,
            "spring" => Spring,
            "summer" => Summer,
            "autumn" => Autumn,
            "winter" => Winter,
            "frost" => Frost,
            "kawaii" => Kawaii,
            "xiaoke" => Xiaoke,
            "abyss" => Abyss,
            "cloud-post" => Post,
            _ => Base,
        }
    }

    pub(super) fn images(self) -> (&'static [u8], Option<&'static [u8]>) {
        macro_rules! scene {
            ($name:literal) => {
                (
                    include_bytes!(concat!("../../../assets/scenes/thumbs/", $name, ".jpg")),
                    Some(include_bytes!(concat!(
                        "../../../assets/scenes/",
                        $name,
                        ".jpg"
                    ))),
                )
            };
        }
        match self {
            Terminal => scene!("blue-hour"),
            Spring => scene!("spring"),
            Summer => scene!("summer"),
            Autumn => scene!("autumn"),
            Winter => scene!("winter-poster-full"),
            Frost => scene!("winter-wink"),
            Kawaii => scene!("kawaii"),
            Xiaoke => scene!("xiaoke"),
            Abyss => scene!("abyss"),
            Post => scene!("cloud-post-dusk"),
            Base => (
                include_bytes!("../../../assets/scenes/thumbs/desktop-default.jpg"),
                None,
            ),
            Pink => (
                include_bytes!("../../../assets/scenes/thumbs/desktop-pink.jpg"),
                None,
            ),
            Paper => (
                include_bytes!("../../../assets/scenes/thumbs/desktop-paper.jpg"),
                None,
            ),
        }
    }

    pub(super) fn is_drawing(self) -> bool {
        self.images().1.is_none()
    }

    pub(super) fn thumbnail(self) -> Option<Arc<RenderImage>> {
        Self::decode_jpeg(self.images().0)
    }

    pub(super) fn decode(self, renderer: SvgRenderer) -> Option<Arc<RenderImage>> {
        let Some(bytes) = self.images().1 else {
            let svg = decor::drawing(self);
            return renderer.render_single_frame(svg.as_bytes(), 0.65).ok();
        };
        Self::decode_jpeg(bytes)
    }

    pub(super) fn decode_jpeg(bytes: &[u8]) -> Option<Arc<RenderImage>> {
        let mut pixels = image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg)
            .ok()?
            .into_rgba8();
        for p in pixels.chunks_exact_mut(4) {
            p.swap(0, 2);
        }
        Some(Arc::new(RenderImage::new([image::Frame::new(pixels)])))
    }

    pub(super) fn animated_panel(self) -> bool {
        !matches!(self, Base | Pink | Paper | Terminal)
    }

    fn bg(self) -> u32 {
        match self {
            Base => 0xfdfdfd,
            Pink => 0xfdf4f8,
            Paper => 0xfff8e7,
            Terminal => 0x282c34,
            Spring => 0xfdf3f6,
            Summer => 0xf1f9fd,
            Autumn => 0xfbf1e4,
            Winter => 0x5a608c,
            Frost => 0x4a5f8f,
            Kawaii => 0xfaf3ff,
            Xiaoke => 0x221f2e,
            Abyss => 0x0d2a3b,
            Post => 0xfff9f6,
        }
    }

    fn anchor(self, preview: bool) -> (f32, f32) {
        match self {
            Spring | Summer | Autumn | Kawaii | Abyss => (if preview { 0.15 } else { 0.14 }, 0.42),
            Post => (if preview { 0.90 } else { 1.0 }, 0.34),
            Winter => (0.7, 0.5),
            Terminal if preview => (0.7, 0.35),
            _ => (0.5, 0.5),
        }
    }

    pub(super) fn cover(self, bounds: Bounds, image: &RenderImage, preview: bool) -> Bounds {
        let source = image.size(0);
        cover(
            bounds,
            source.width.0 as f32,
            source.height.0 as f32,
            self.anchor(preview),
        )
    }

    pub(super) fn paint(
        self,
        window: &mut Window,
        bounds: Bounds,
        image: Option<&Arc<RenderImage>>,
        preview: bool,
    ) {
        let Some(image) = image else {
            window.paint_quad(fill(bounds, tint(self.bg(), 1.)));
            return;
        };
        let dest = self.cover(bounds, image, preview);
        let _ = window.paint_image(bounds, dest, gpui::Corners::default(), image.clone(), 0, false);
        if preview {
            if self == Terminal {
                wash(window, bounds, 115., tint(0x1d335b, 0.5), tint(0x434886, 0.18));
            }
        } else {
            self.panel_veil(window, bounds, bounds, Corners::default());
        }
    }

    pub(super) fn panel_veil(
        self,
        window: &mut Window,
        world: Bounds,
        bounds: Bounds,
        corners: Corners<Pixels>,
    ) {
        let (left, top, width, height) = geometry(world);
        let (x, y, w, h) = geometry(bounds);
        if w <= 0. || h <= 0. {
            return;
        }
        let (upper, lower) = match self {
            Base | Pink | Paper => return,
            Terminal => {
                window.paint_quad(fill(bounds, tint(0x282c34, 0.85)).corner_radii(corners));
                return;
            }
            Post => {
                // Mask each segment of the original three-stop gradient without
                // rounding the seams that cross a card.
                for (start, end, a, b) in [
                    (0., 0.46, 0.68, 0.59),
                    (0.46, 0.82, 0.59, 0.08),
                    (0.82, 1., 0.08, 0.08),
                ] {
                    let from = left + width * start;
                    let to = left + width * end;
                    let segment = rect(from, top, to - from, height);
                    if !segment.intersects(&bounds) {
                        continue;
                    }
                    let color = linear_gradient(
                        90.,
                        linear_color_stop(tint(0xfffcfb, a), (from - x) / w),
                        linear_color_stop(tint(0xfffcfb, b), (to - x) / w),
                    );
                    window.with_content_mask(Some(ContentMask { bounds: segment }), |window| {
                        window.paint_quad(fill(bounds, color).corner_radii(corners));
                    });
                }
                return;
            }
            Spring => (0xfff5f8, 0xfbe1ea),
            Summer => (0xf3fbff, 0xdbeffd),
            Autumn => (0xfff5e8, 0xf5dcc0),
            Kawaii => (0xfdf6ff, 0xf6e1fb),
            Winter => (0x575e8a, 0x9977a2),
            Frost => (0x3e5a92, 0x7090c6),
            Xiaoke => (0x141427, 0x2b1e2d),
            Abyss => (0x0c3b55, 0x05182a),
        };
        // The stops are in viewport coordinates even when the card scrolls.
        let color = linear_gradient(
            180.,
            linear_color_stop(tint(upper, 0.28), (top - y) / h),
            linear_color_stop(tint(lower, 0.24), (top + height - y) / h),
        );
        window.paint_quad(fill(bounds, color).corner_radii(corners));
    }
}

pub(super) fn geometry(bounds: Bounds) -> (f32, f32, f32, f32) {
    (
        bounds.origin.x.into(),
        bounds.origin.y.into(),
        bounds.size.width.into(),
        bounds.size.height.into(),
    )
}

fn cover(bounds: Bounds, iw: f32, ih: f32, anchor: (f32, f32)) -> Bounds {
    let (x, y, w, h) = geometry(bounds);
    let ratio = (w / iw).max(h / ih);
    let (dw, dh) = (iw * ratio, ih * ratio);
    rect(x + (w - dw) * anchor.0, y + (h - dh) * anchor.1, dw, dh)
}

pub(super) fn edge_shade(window: &mut litepet_scenery::canvas::Canvas, bounds: Bounds, theme: Theme) {
    use super::gpu::wash;
    let (x, y, w, h) = geometry(bounds);
    let (color, alpha) = match theme {
        Winter | Frost | Terminal | Xiaoke | Abyss => (0x080f30, 0.17),
        _ => (0x1e2d50, 0.29),
    };
    wash(
        window,
        rect(x, y, (w * 0.36).min(560.), h),
        90.,
        tint(color, alpha),
        tint(color, 0.),
    );
    wash(
        window,
        rect(x, y + h * 0.83, w, h * 0.17),
        0.,
        tint(0x121934, 0.15),
        tint(0x121934, 0.),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_plates_are_decodable_without_a_file_or_network_asset_source() {
        let renderer = SvgRenderer::new(Arc::new(()));
        for theme in [
            Base, Pink, Paper, Terminal, Spring, Summer, Autumn, Winter, Frost, Kawaii, Xiaoke, Abyss, Post,
        ] {
            let plate = theme
                .decode(renderer.clone())
                .unwrap_or_else(|| panic!("missing plate {theme:?}"));
            let size = plate.size(0);
            assert!(size.width.0 >= 1280 && size.height.0 >= 810, "{theme:?}");
            let pixels = plate.as_bytes(0).unwrap();
            assert!(
                pixels.chunks_exact(4).step_by(7919).all(|p| p[3] == 255),
                "{theme:?}"
            );
        }
    }

    #[test]
    fn every_theme_starts_with_a_distinct_nonempty_thumbnail() {
        let mut ids = std::collections::HashSet::new();
        for theme in [
            Base, Pink, Paper, Terminal, Spring, Summer, Autumn, Winter, Frost, Kawaii, Xiaoke, Abyss, Post,
        ] {
            let thumbnail = theme
                .thumbnail()
                .unwrap_or_else(|| panic!("missing thumbnail {theme:?}"));
            let size = thumbnail.size(0);
            assert!(size.width.0 >= 240 && size.height.0 >= 144, "{theme:?}");
            let samples = thumbnail
                .as_bytes(0)
                .unwrap()
                .chunks_exact(4)
                .step_by(503)
                .collect::<Vec<_>>();
            assert!(samples.iter().all(|s| s[3] == 255), "{theme:?}");
            assert!(samples.iter().any(|&s| s != samples[0]), "{theme:?}");
            assert!(ids.insert(theme.images().0), "{theme:?}");
        }
    }

    #[test]
    fn cover_anchors_keep_art_in_scrolled_preview() {
        let viewport = rect(71., -21., 300., 200.);
        let (x, y, w, h) = geometry(cover(viewport, 600., 200., Post.anchor(true)));
        assert!((x + 199.).abs() < 0.01);
        assert_eq!((y, w, h), (-21., 600., 200.));
        assert_eq!(
            geometry(cover(viewport, 300., 320., Winter.anchor(true))),
            (71., -81., 300., 320.)
        );
    }
}
