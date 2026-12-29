//! Match a companion's raised paw to the reach of the current look.
use super::physics::{Position, Rig};
use litepet_core::art::{Book, Clip, H, W};

#[derive(Clone, Copy)]
pub(super) struct Paw {
    pub frame: u32,
    pub target: Position,
}

impl Paw {
    pub fn measure(book: &Book, pose: &str, width: f32, home: Position, [owner, buddy]: [Rig; 2]) -> Self {
        let clip = book.0.get(pose);
        let mut frame = clip.or_else(|| book.0.get("wave")).map_or(0, |c| c.len() / 2);
        let mut hand = [0.9 * owner.half, 0.18 * owner.height];
        if let Some(clip) = clip {
            let foot = book.0.get("idle").and_then(baseline).unwrap_or(H - 7);
            let reach = |index, top| {
                low_reach(clip, index, top).map(|[x, y]| {
                    let ratio = width / W as f32;
                    [(x - W as f32 * 0.5) * ratio, (foot as f32 - y) * ratio]
                })
            };
            if let Some(tip) = reach(frame, 0.69) {
                hand = tip;
            }
            // A tall partner cannot reach a low hand without sinking through the floor.
            if frame > 0
                && hand[1] < buddy.height * 0.3
                && let Some(earlier) = reach(frame - 1, 0.54)
                && earlier[1] > hand[1]
            {
                frame -= 1;
                hand = earlier;
            }
        }
        let side = if home[0] < 0. { -1. } else { 1. };
        Self {
            frame,
            target: [
                side * (hand[0] + 0.65 * buddy.half),
                -(hand[1] - 0.30 * buddy.height).max(0.),
            ],
        }
    }
}

fn baseline(idle: &Clip) -> Option<u32> {
    if idle.is_empty() {
        return None;
    }
    (0..H)
        .rev()
        .find(|&y| (0..W).any(|x| idle.strip.get_pixel(x, y)[3] > 24))
        .map(|y| y + 1)
}

/// Rightmost painted column below the shoulder. Ignore isolated specks.
fn low_reach(clip: &Clip, frame: u32, top: f32) -> Option<Position> {
    if frame >= clip.len() {
        return None;
    }
    for x in (W / 2..W).rev() {
        let (mut total, mut count) = (0, 0);
        for y in (H as f32 * top) as u32..H {
            if clip.strip.get_pixel(frame * W + x, y)[3] > 24 {
                total += y;
                count += 1;
            }
        }
        if count >= 2 {
            return Some([x as f32, total as f32 / count as f32]);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reaches_for_a_higher_frame_without_clipping_the_buddy() {
        let mut book = Book::default();
        let mut strip = image::RgbaImage::new(W * 4, H);
        for y in 155..=159 {
            strip.put_pixel(W + 151, y, image::Rgba([30, 20, 10, 255]));
        }
        for y in 194..=198 {
            strip.put_pixel(W * 2 + 172, y, image::Rgba([30, 20, 10, 255]));
        }
        strip.put_pixel(W + 189, 157, image::Rgba([30, 20, 10, 255]));
        book.0.insert(
            "offer_paw".into(),
            Clip {
                label: "碰爪".into(),
                strip: strip.into(),
            },
        );
        let rigs = [
            Rig {
                half: 56.,
                height: 150.,
            },
            Rig {
                half: 20.,
                height: 55.,
            },
        ];
        let paw = Paw::measure(&book, "offer_paw", W as f32, [-90., 0.], rigs);
        assert_eq!(paw.frame, 1);
        assert_eq!(paw.target, [-68., -27.5]);
    }
}
