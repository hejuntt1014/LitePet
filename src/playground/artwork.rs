use litepet_core::art::{Book, Clip, H, W};
use std::hash::{DefaultHasher, Hasher};

include!(concat!(env!("OUT_DIR"), "/guides.rs"));

/// Read expensive alpha extents and authored wall/seat guides only on art or
/// size changes. User drawings use the painted outline instead of guide lines.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Metrics {
    pixels: (i32, i32),
    pub width: f32,
    pub foot: f32,
    pub body: f32,
    pub half: f32,
    pub scale: f32,
    pub seat: f32,
    pub grip: f32,
    pub climb_x: f32,
    pub push_x: f32,
    pub pull_x: f32,
    pub peek_half: f32,
    pub sit: bool,
    pub hang: bool,
    pub climb: bool,
    pub peek: bool,
    pub push: bool,
    pub pull: bool,
    pub look: bool,
}

impl Metrics {
    pub fn invalidate(&mut self) {
        self.pixels = (0, 0);
    }

    pub fn update(&mut self, book: &Book, (w, h): (i32, i32)) -> bool {
        let pixels = (w.max(1), h.max(1));
        if self.pixels == pixels {
            return false;
        }
        let (w, h) = (pixels.0 as f32, pixels.1 as f32);
        let (sx, sy) = (w / W as f32, h / H as f32);
        let idle = book.0.get("idle").and_then(extents).unwrap_or((118., 33., 201.));
        let body = (idle.2 - idle.1) * sy;
        let half = (idle.0 * sx * 0.5).max(5.);
        let foot = idle.2 * sy;
        let gap = h - foot;
        let get = |id: &str| book.0.get(id);
        let has = |id: &str| get(id).is_some();
        let width = |id: &str| {
            get(id)
                .and_then(extents)
                .map_or(half, |(width, ..)| width * sx * 0.5)
        };
        let seat = |id: &str, fallback: f32| {
            get(id)
                .and_then(|c| contact(id, c).0)
                .map_or(body * fallback, |v| (v * h - gap).clamp(0., foot))
        };
        let wall = |id: &str| {
            get(id)
                .and_then(|c| contact(id, c).1)
                .map_or_else(|| width(id), |v| ((v - 0.5) * w).clamp(4., w * 0.55 + 4.))
        };
        *self = Self {
            pixels,
            width: w,
            foot,
            half,
            body,
            scale: (w / 132.).clamp(0.7, 3.),
            seat: seat("sit", 0.32),
            grip: seat("hang", 0.97),
            climb_x: wall("climb"),
            push_x: wall("push"),
            pull_x: wall(if has("pull") { "pull" } else { "push" }),
            peek_half: width("peek"),
            sit: has("sit"),
            hang: has("hang"),
            climb: has("climb"),
            peek: has("peek"),
            push: has("push"),
            pull: has("pull"),
            look: get("look").is_some_and(|c| c.len() == 16),
        };
        true
    }

    pub fn click_height(self) -> f32 {
        (self.body * 0.7).max(10.)
    }
}

fn contact(id: &str, clip: &Clip) -> (Option<f32>, Option<f32>) {
    let Some((_, seat, edge, stamp)) = GUIDES.iter().find(|(name, ..)| *name == id) else {
        return (None, None);
    };
    if crate::hd::is_redrawn(id, clip) {
        return (*seat, *edge);
    }
    let mut hash = DefaultHasher::new();
    hash.write(clip.strip.as_raw());
    if hash.finish() == *stamp {
        (*seat, *edge)
    } else {
        (None, None)
    }
}

fn extents(clip: &Clip) -> Option<(f32, f32, f32)> {
    let (mut l, mut r, mut t, mut b) = (W, 0, H, 0);
    for (y, row) in clip.strip.rows().enumerate() {
        for (x, p) in row.take(W as usize).enumerate() {
            if p[3] > 40 {
                l = l.min(x as u32);
                r = r.max(x as u32 + 1);
                t = t.min(y as u32);
                b = b.max(y as u32 + 1);
            }
        }
    }
    (l < r && t < b).then(|| ((r - l) as f32, t as f32, b as f32))
}
