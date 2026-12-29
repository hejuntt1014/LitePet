//! Head rubs and four lightweight, borderless hover actions. Reads only
//! pointer position and only tests for contact with this pet's own HWND.
use super::*;
use litepet_core::art;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Rub {
    last: Option<i32>,
    turned: i32,
    direction: i32,
    count: u8,
    at: Option<Instant>,
}
impl Rub {
    fn track(&mut self, x: i32, travel: i32, t: Instant) -> bool {
        if self
            .at
            .is_some_and(|start| t.saturating_duration_since(start) > Duration::from_millis(1400))
        {
            self.count = 0;
            self.at = None;
        }
        let Some(last) = self.last.replace(x) else {
            self.turned = x;
            return false;
        };
        let direction = (x - last).signum();
        if direction == 0 || direction == self.direction {
            return false;
        }
        if self.direction != 0 && (last - self.turned).abs() >= travel {
            self.at.get_or_insert(t);
            self.count += 1;
        }
        self.direction = direction;
        self.turned = last;
        if self.count == 3 {
            *self = Self::default();
            return true;
        }
        false
    }
}
#[derive(Default)]
pub struct Hover {
    rub: Rub,
    since: Option<Instant>,
    until: Option<Instant>,
    layers: Vec<Layer>,
    dpi: u32,
}
const ICONS: [&[u8]; 4] = [
    include_bytes!(concat!(env!("OUT_DIR"), "/message-question.png")),
    include_bytes!(concat!(env!("OUT_DIR"), "/pet-fish.png")),
    include_bytes!(concat!(env!("OUT_DIR"), "/comment-discussion.png")),
    include_bytes!(concat!(env!("OUT_DIR"), "/ellipsis.png")),
];
impl Hover {
    pub fn active(&self) -> bool {
        self.since.is_some() || self.until.is_some()
    }
    pub fn dismiss(&mut self) {
        for layer in &mut self.layers {
            layer.hide();
        }
        self.since = None;
        self.until = None;
        self.rub = Rub::default();
    }
    pub fn hit(&self, hwnd: HWND) -> Option<usize> {
        self.layers.iter().position(|l| l.hwnd == hwnd)
    }
    pub fn tick(
        &mut self,
        d: &Desktop,
        t: Instant,
        head: [i32; 2],
        height: f32,
        allow_menu: bool,
    ) -> Result<bool> {
        let mut cursor = POINT::default();
        if unsafe { GetCursorPos(&mut cursor) } == 0 {
            self.dismiss();
            return Ok(false);
        }
        let target = unsafe { WindowFromPoint(cursor) };
        let pet = target == d.main.hwnd;
        let hot = self.hit(target);
        let dpi = dpi(d.main.hwnd);
        let px = |n| n * dpi as i32 / 96;
        if pet && cursor.y < head[1] + (height * 0.46) as i32 {
            if self.rub.track(cursor.x, px(6), t) {
                self.dismiss();
                return Ok(true);
            }
        } else {
            self.rub = Rub::default();
        }
        if !allow_menu {
            for layer in &mut self.layers {
                layer.hide();
            }
            self.since = None;
            self.until = None;
            return Ok(false);
        }
        if pet || hot.is_some() {
            let since = self.since.get_or_insert(t);
            if t.saturating_duration_since(*since) >= Duration::from_millis(250) {
                self.until = Some(t + Duration::from_millis(700));
            }
        } else {
            self.since = None;
        }
        let Some(until) = self.until else { return Ok(false) };
        if t >= until {
            self.dismiss();
            return Ok(false);
        }
        let work = work_area(head[0], head[1]);
        let x = (head[0] - px(74)).clamp(work.left, (work.right - px(149)).max(work.left));
        let y = (head[1] - px(54)).max(work.top);
        let refresh = self.dpi != dpi;
        for (i, bytes) in ICONS.iter().enumerate() {
            if self.layers.len() <= i {
                self.layers.push(Layer::new(&d.class, "LitePet · Action")?);
            }
            let layer = &mut self.layers[i];
            let left = x + px(39) * i as i32;
            let top = y + if i == 0 || i == 3 { px(12) } else { 0 } - if hot == Some(i) { px(2) } else { 0 };
            if refresh || !layer.has_pixels() {
                let icon = art::resize(&art::decode(bytes)?, px(32) as u32, px(35) as u32);
                layer.paint(&icon, left, top, None)?;
            } else {
                layer.position(left, top);
            }
        }
        self.dpi = dpi;
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stroking_requires_deliberate_motion_not_jitter() {
        let mut rub = Rub::default();
        let t = Instant::now();
        for x in [100, 103, 101, 102, 103, 99, 101] {
            assert!(!rub.track(x, 6, t));
        }
        for x in [145, 126, 148] {
            assert!(!rub.track(x, 6, t));
        }
        assert!(rub.track(124, 6, t));
        for (i, x) in [0, 20, 0, 20, 0].into_iter().enumerate() {
            assert!(!rub.track(x, 6, t + Duration::from_secs(i as u64)));
        }
    }
}
