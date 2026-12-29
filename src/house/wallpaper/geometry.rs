//! Geometry is expressed in the desktop's logical pixels. Moving the example
//! is local only. A preview resize must never commit a scaled/clipped box.
pub(super) const MIN_WIDTH: u16 = 170;
pub(super) const MIN_HEIGHT: u16 = 90;
pub(super) const MAX_SIZE: u16 = 8192;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy)]
pub(super) struct Stage {
    pub scale: f32,
    pub rect: Rect,
    limits: [f32; 2],
}

#[derive(Clone, Copy)]
pub(super) struct Drag {
    pub stage: Stage,
    pub edge: &'static str,
    start: Rect,
    origin: [f32; 2],
}

impl Stage {
    pub fn project(view: [f32; 2], origin: [f32; 2], dimensions: [u16; 2], editing: bool) -> Self {
        let [w, h] = dimensions.map(f32::from);
        let virtual_width = (w + 42.).max(if editing && view[0] < 360. { 880. } else { 1120. });
        let virtual_height = (h + 38.).max(virtual_width * 0.5);
        let scale = (view[0].max(1.) / virtual_width).min(view[1].max(1.) / virtual_height);
        let limits = view.map(|n| (n / scale).floor().max(1.));
        let rect = Rect {
            x: origin[0].clamp(0., limits[0] - w),
            y: origin[1].clamp(0., limits[1] - h),
            w,
            h,
        };
        Self { scale, rect, limits }
    }
    pub fn drag(self, edge: &'static str, origin: [f32; 2]) -> Drag {
        Drag {
            stage: self,
            start: self.rect,
            edge,
            origin,
        }
    }
}

fn align(value: f32, anchor: f32, step: f32) -> f32 {
    let near = anchor + step;
    if (value - anchor).abs() <= 8. && (value - anchor).abs() <= (value - near).abs() {
        anchor
    } else if (value - near).abs() <= 8. {
        near
    } else {
        value
    }
}

#[derive(Clone, Copy)]
enum Motion {
    Move,
    Lower,
    Upper,
    Hold,
}

fn adjust(start: f32, size: f32, delta: f32, limit: f32, min: u16, motion: Motion, snap: bool) -> (f32, f32) {
    let end = start + size;
    let lower = |x| if snap { align(x, 0., 8.) } else { x };
    let upper = |x| if snap { align(x, limit, -8.) } else { x };
    let (min, max) = (f32::from(min), f32::from(MAX_SIZE));
    match motion {
        Motion::Hold => (start, size),
        Motion::Move => {
            let x = start + delta;
            let a = lower(x);
            let b = upper(x + size) - size;
            let next = if a != x && (b == x || (x - a).abs() < (x - b).abs()) {
                a
            } else {
                b
            };
            (next.clamp(0., limit - size), size)
        }
        Motion::Lower => {
            let next = lower(start + delta).clamp((end - max).max(0.), end - min);
            (next, end - next)
        }
        Motion::Upper => (
            start,
            (upper(end + delta) - start).clamp(min, (limit - start).min(max)),
        ),
    }
}

impl Drag {
    pub fn update(&mut self, position: [f32; 2], snap: bool) {
        if position == self.origin {
            self.stage.rect = self.start;
            return;
        }
        let delta = |i: usize| ((position[i] - self.origin[i]) / self.stage.scale).round();
        let action = |low: char, high: char| {
            if self.edge.is_empty() {
                Motion::Move
            } else if self.edge.contains(low) {
                Motion::Lower
            } else if self.edge.contains(high) {
                Motion::Upper
            } else {
                Motion::Hold
            }
        };
        let r = self.start;
        let [width, height] = self.stage.limits;
        let (x, w) = adjust(r.x, r.w, delta(0), width, MIN_WIDTH, action('w', 'e'), snap);
        let (y, h) = adjust(r.y, r.h, delta(1), height, MIN_HEIGHT, action('n', 's'), snap);
        self.stage.rect = Rect { x, y, w, h };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projection_never_truncates_an_extreme_dimension() {
        for view in [[308., 163.], [1350., 730.], [281., 85.]] {
            for dimensions in [[170, 90], [8192, 90], [170, 8192], [8192, 8192], [286, 236]] {
                let stage = Stage::project(view, [1200., 690.], dimensions, true);
                let r = stage.rect;
                assert_eq!([r.w, r.h], dimensions.map(f32::from));
                assert!((r.x + r.w) * stage.scale <= view[0] + 0.001);
                assert!((r.y + r.h) * stage.scale <= view[1] + 0.001);
                for edge in ["", "n", "e", "s", "w", "nw", "ne", "sw", "se"] {
                    let mut drag = stage.drag(edge, [1., 1.]);
                    for position in [[100000., 100000.], [-100000., -100000.]] {
                        drag.update(position, true);
                        let b = drag.stage.rect;
                        assert!((170.0..=8192.).contains(&b.w));
                        assert!((90.0..=8192.).contains(&b.h));
                        assert!(b.x >= 0. && b.y >= 0.);
                        assert!(b.x + b.w <= stage.limits[0]);
                        assert!(b.y + b.h <= stage.limits[1]);
                        if edge.contains('w') {
                            assert_eq!(b.x + b.w, r.x + r.w);
                        }
                        if edge.contains('n') {
                            assert_eq!(b.y + b.h, r.y + r.h);
                        }
                        if edge.is_empty() {
                            assert_eq!((b.w, b.h), (r.w, r.h));
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn drag_uses_initial_scale_and_can_bypass_snap() {
        let stage = Stage::project([560., 300.], [52., 40.], [286, 236], true);
        let mut drag = stage.drag("", [30., 25.]);
        drag.update([9., 12.], true);
        assert_eq!(
            drag.stage.rect,
            Rect {
                x: 8.,
                y: 8.,
                w: 286.,
                h: 236.
            }
        );
        drag.update([9., 12.], false);
        assert_eq!(
            drag.stage.rect,
            Rect {
                x: 10.,
                y: 14.,
                w: 286.,
                h: 236.
            }
        );
        let mut size = stage.drag("se", [30., 25.]);
        size.update([55., 30.], false);
        assert_eq!(
            size.stage.rect,
            Rect {
                x: 52.,
                y: 40.,
                w: 336.,
                h: 246.
            }
        );
    }
}
