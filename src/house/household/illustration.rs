//! Decorative layers use the same logical coordinates at every display scale.
//! The pet and its companion are separate sprites, anchored at their feet.
use super::*;
use std::sync::OnceLock;

const SKY: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="257" height="173" viewBox="0 0 257 173">
<defs>
  <linearGradient id="sunrise" gradientUnits="userSpaceOnUse" x1="72" y1="-34" x2="185" y2="207">
    <stop stop-color="#efeaff"/><stop offset="1" stop-color="#fff4ef"/>
  </linearGradient>
  <radialGradient id="light" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="1" gradientTransform="translate(236.4 34.6) scale(200.6 117.4)">
    <stop stop-color="#fff7df"/><stop offset="1" stop-color="#fff7df" stop-opacity="0"/>
  </radialGradient>
</defs>
<rect width="257" height="173" fill="url(#sunrise)"/>
<rect width="257" height="173" fill="url(#light)"/>
<ellipse cx="128.5" cy="151.4" rx="95.1" ry="6.05" fill="#8058a9" fill-opacity=".082"/>
</svg>"##;

const SPARKLES: &[u8] =
    br##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20">
  <path fill="#b2a1e0" d="M10 1Q11.8 8.2 19 10Q11.8 11.8 10 19Q8.2 11.8 1 10Q8.2 8.2 10 1Z"/>
</svg>"##;
const GLINT: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20">
  <path fill="none" stroke="#e0a455" stroke-width="1.2" d="M10 2L12 8 18 10 12 12 10 18 8 12 2 10 8 8Z"/>
</svg>"##;

const PAW: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100">
<circle cx="50" cy="50" r="49.5" fill="#fff" fill-opacity=".5" stroke="#beaad5" stroke-width=".9" stroke-dasharray="3 2"/>
<g transform="translate(14 14)" fill="#b8a4d4">
  <ellipse cx="15" cy="32" rx="6" ry="8" transform="rotate(-22 15 32)"/>
  <ellipse cx="28" cy="20" rx="6" ry="9" transform="rotate(-8 28 20)"/>
  <ellipse cx="44" cy="20" rx="6" ry="9" transform="rotate(8 44 20)"/>
  <ellipse cx="57" cy="32" rx="6" ry="8" transform="rotate(22 57 32)"/>
  <path d="M36 32C27 32 17 47 17 53C17 65 30 58 36 58C42 58 55 65 55 53C55 47 45 32 36 32Z"/>
</g>
</svg>"##;

fn plate(data: &'static [u8], cache: &'static OnceLock<Arc<RenderImage>>, cx: &App) -> gpui::Img {
    let image = cache.get_or_init(|| {
        cx.svg_renderer()
            .render_single_frame(data, 3.)
            .expect("embedded household drawing")
    });
    gpui::img(image.clone()).object_fit(gpui::ObjectFit::Fill)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scene_layers_render_with_transparent_icons_and_an_opaque_backdrop() {
        let renderer = gpui::SvgRenderer::new(Arc::new(()));
        for source in [SKY, SPARKLES, GLINT, PAW] {
            let bitmap = renderer.render_single_frame(source, 3.).unwrap();
            let bytes = bitmap.as_bytes(0).unwrap();
            let mut alpha = bytes.chunks_exact(4).map(|p| p[3]);
            assert_eq!(alpha.clone().max(), Some(255));
            assert_eq!(alpha.any(|a| a == 0), source != SKY);
        }
    }
}

impl House {
    pub(super) fn hh_scene(&self, page: &View, m: Option<&Member>, window: &Window, cx: &App) -> Div {
        static GRADIENT: OnceLock<Arc<RenderImage>> = OnceLock::new();
        static STAR: OnceLock<Arc<RenderImage>> = OnceLock::new();
        static AMBER: OnceLock<Arc<RenderImage>> = OnceLock::new();
        static MEDALLION: OnceLock<Arc<RenderImage>> = OnceLock::new();
        let compact = f32::from(window.viewport_size().width) <= 795.;
        let width = (self.content_width(window) - 32.) * if compact { 0.30 } else { 0.33 };
        let height = if compact {
            140.
        } else if m.is_some_and(|f| f.wish.is_some() || f.stage == "deferred") {
            145.
        } else {
            173.
        };
        let frames = page
            .moves
            .iter()
            .find(|pose| pose.id == "idle")
            .map_or(1, |pose| pose.frames.max(1));
        let owner_h = (height * 0.8_f32).min(width * 0.61 * 208. / 192.);
        let owner_w = owner_h * 192. / 208.;
        let owner = if frames > 1 && !page.idle.is_empty() && page.prefs.show {
            self.animated_sprite(&page.idle, frames, 240, owner_w, owner_h)
        } else {
            self.hh_thumbnail(Some(&page.portrait), owner_w, owner_h)
        };
        let companion = if let Some(src) = m.and_then(|f| f.portrait.as_deref()).filter(|s| !s.is_empty()) {
            let h = (height * 0.43).min(width * 0.29 * 208. / 192.);
            let w = h * 192. / 208.;
            div()
                .absolute()
                .left(px(width * 0.775 - w * 0.5))
                .bottom(px(height * 0.1))
                .child(self.picture(src, w, h))
        } else {
            div()
                .absolute()
                .left(px(width * 0.63))
                .bottom(px(height * 0.13))
                .child(plate(PAW, &MEDALLION, cx).size(px(width * 0.24)))
        };
        div()
            .relative()
            .w(px(width))
            .h(px(height))
            .flex_none()
            .child(plate(SKY, &GRADIENT, cx).size_full().rounded(px(15.)))
            .child(
                plate(SPARKLES, &STAR, cx)
                    .absolute()
                    .left(px(width * 0.13))
                    .top(px(height * 0.12 + 6.))
                    .size(px(18.)),
            )
            .child(
                plate(GLINT, &AMBER, cx)
                    .absolute()
                    .right(px(width * 0.13))
                    .top(px(height * 0.20 + 8.))
                    .size(px(20.)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(width * 0.355 - owner_w * 0.5))
                    .bottom(px(height * 0.1))
                    .child(owner),
            )
            .child(companion)
    }
}
