//! Position widgets relative to the usable screen so that DPI changes and
//! switching between a laptop and a dock never strand them off screen.
use crate::Rect;
use serde::{Deserialize, Serialize};

pub const TYPES: [(&str, &str); 8] = [
    ("weather", "天气"),
    ("clock", "时钟"),
    ("calendar", "日历"),
    ("focus", "专注"),
    ("system", "系统状态"),
    ("music", "音乐"),
    ("note", "便笺"),
    ("pet", "宠物状态"),
];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Widget {
    pub show: bool,
    pub position: Option<[f32; 2]>,
    pub scale: u16,
    pub opacity: u8,
}
impl Default for Widget {
    fn default() -> Self {
        Self {
            show: false,
            position: None,
            scale: 100,
            opacity: 100,
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub items: [Widget; 8],
    pub note: String,
    pub keep: bool,
}
impl Layout {
    pub fn valid(&self) -> bool {
        self.note.chars().count() <= 240
            && self.items.iter().all(|w| {
                (60..=180).contains(&w.scale)
                    && (30..=100).contains(&w.opacity)
                    && w.position
                        .is_none_or(|p| p.iter().all(|v| (0.0..=1.0).contains(v)))
            })
    }
    pub fn placements(&self, work: Rect, dpi: f32, weather: bool, blocked: &[Rect]) -> Vec<(usize, Rect)> {
        let [x, y, w, h] = work;
        let mut occupied = blocked.to_vec();
        let mut placed = Vec::new();
        for manual in [true, false] {
            for (index, slot) in self.items.iter().enumerate() {
                let enabled = if index == 0 { weather } else { slot.show };
                if !enabled || slot.position.is_some() != manual {
                    continue;
                }
                let width = if index == 0 { 255. } else { 205. };
                let k = (dpi * slot.scale as f32 / 100.).min(w / width).min(h / 64.);
                let (a, b) = (width * k, 64. * k);
                let bounds = if let Some([u, v]) = slot.position {
                    [x + (w - a) * u, y + (h - b) * v, a, b]
                } else {
                    let gap = 10. * dpi;
                    let mut right = x + w - gap;
                    let mut top = y + gap;
                    loop {
                        let left = right - a;
                        if let Some(r) = occupied.iter().find(|r| {
                            left < r[0] + r[2] + gap
                                && right > r[0] - gap
                                && top < r[1] + r[3] + gap
                                && top + b > r[1] - gap
                        }) {
                            top = r[1] + r[3] + gap;
                            if top + b > y + h {
                                right -= a + gap;
                                top = y + gap;
                                if right - a < x {
                                    break [x, y, a, b];
                                }
                            }
                        } else {
                            break [left.max(x), top.min(y + h - b), a, b];
                        }
                    }
                };
                occupied.push(bounds);
                placed.push((index, bounds));
            }
        }
        placed
    }
}
