use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Window {
    pub id: isize,
    pub pid: u32,
    pub rect: Rect,
    pub maximized: bool,
}

impl Window {
    pub fn edge(self, left: bool) -> f32 {
        if left { self.rect.left } else { self.rect.right }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Display {
    pub work: Rect,
    pub full: Rect,
}

#[derive(Default)]
pub(super) struct Survey {
    pub displays: Vec<Display>,
    pub windows: Vec<Window>,
    pub foreground: Option<Rect>,
}

/// Desktop calls stay at this boundary. Simulations and tests have no access
/// to the real mouse or other applications.
pub(super) trait Desktop {
    fn survey(&mut self, windows: bool) -> Survey;
    fn cursor(&mut self) -> Option<Point>;
    fn frame(&mut self, win: Window) -> Option<Rect>;
    fn slide(&mut self, win: Window, seam: Rect, dx: i32) -> bool;
    fn carry(&mut self, from: Point, to: Point) -> bool;
}

#[derive(Default)]
pub(super) struct Scene {
    pub displays: Vec<Display>,
    pub windows: Vec<Window>,
    pub ledges: Vec<Ledge>,
    pub bounds: Rect,
    foreground: Option<Rect>,
    last_scan: Option<Instant>,
    with_windows: bool,
}

fn covers(a: Rect, b: Rect) -> bool {
    a.left <= b.left && a.top <= b.top && a.right >= b.right && a.bottom >= b.bottom
}

pub(super) fn inset(x: f32, l: f32, r: f32, pad: f32) -> f32 {
    if r - l < pad * 2. {
        (l + r) * 0.5
    } else {
        x.clamp(l + pad, r - pad)
    }
}

impl Scene {
    pub fn surfaces(&self, floor_only: bool) -> &[Ledge] {
        if floor_only {
            &self.ledges[..self.displays.len()]
        } else {
            &self.ledges
        }
    }

    pub fn scan(
        &mut self,
        desktop: &mut impl Desktop,
        now: Instant,
        size: Metrics,
        windows: bool,
        force: bool,
    ) -> bool {
        if !force
            && self.with_windows == windows
            && self.last_scan.is_some_and(|at| {
                now.saturating_duration_since(at) < Duration::from_millis(if windows { 300 } else { 500 })
            })
        {
            return false;
        }
        let Survey {
            mut displays,
            windows: wins,
            foreground,
        } = desktop.survey(windows);
        self.last_scan = Some(now);
        self.with_windows = windows;
        self.foreground = foreground;
        displays.retain(|d| {
            d.work.width() > 0. && d.work.height() > 0. && d.full.width() > 0. && d.full.height() > 0.
        });
        if displays.is_empty() {
            // Some drivers report no display during a mode switch. Retain
            // the previous world until Win32 supplies a complete snapshot.
            if !self.displays.is_empty() {
                return false;
            }
            let area = Rect {
                left: 0.,
                top: 0.,
                right: 1024.,
                bottom: 720.,
            };
            displays.push(Display {
                work: area,
                full: area,
            });
        }
        if !force && self.displays == displays && self.windows == wins {
            return false;
        }
        self.displays = displays;
        self.windows = wins;
        self.bounds = self
            .displays
            .iter()
            .skip(1)
            .fold(self.displays[0].work, |a, d| Rect {
                left: a.left.min(d.work.left),
                top: a.top.min(d.work.top),
                right: a.right.max(d.work.right),
                bottom: a.bottom.max(d.work.bottom),
            });
        let works: Vec<_> = self.displays.iter().map(|d| d.work).collect();
        self.ledges = world::floors(&works);
        if !self.windows.is_empty() {
            self.rebuild_windows(size);
        }
        true
    }

    fn rebuild_windows(&mut self, size: Metrics) {
        let rects: Vec<_> = self.windows.iter().map(|w| (w.id, w.rect)).collect();
        // Split a spanning window into one physical ledge per monitor. This
        // also avoids inventing a surface across an empty monitor gap.
        for display in &self.displays {
            let work = display.work;
            for mut ledge in world::window_ledges(&rects, &[display.full], size.half * 2.) {
                ledge.left = ledge.left.max(work.left);
                ledge.right = ledge.right.min(work.right);
                if ledge.y < work.top + size.click_height()
                    || ledge.y >= work.bottom - 3.
                    || ledge.right - ledge.left < size.half * 2.
                    || self
                        .windows
                        .iter()
                        .any(|w| w.maximized && ledge.ground == Ground::Window(w.id))
                {
                    continue;
                }
                self.ledges.push(ledge);
            }
        }
    }

    pub fn fullscreen(&self, body: Body, size: Metrics) -> bool {
        self.foreground.is_some_and(|rect| {
            let (_, display) = self.nearest((body.x, body.y - size.body * 0.5));
            covers(rect, display.full)
        })
    }

    pub fn nearest(&self, p: Point) -> (usize, Display) {
        let distance = |r: Rect| {
            let dx = p.0 - p.0.clamp(r.left, r.right - 0.01);
            let dy = p.1 - p.1.clamp(r.top, r.bottom - 0.01);
            dx * dx + dy * dy
        };
        self.displays
            .iter()
            .copied()
            .enumerate()
            .min_by(|(_, a), (_, b)| distance(a.full).total_cmp(&distance(b.full)))
            .unwrap_or_default()
    }

    pub fn window(&self, id: isize) -> Option<Window> {
        self.windows.iter().find(|w| w.id == id).copied()
    }

    pub fn support(&self, ground: Ground, x: f32, y: f32) -> Option<Ledge> {
        self.ledges
            .iter()
            .filter(|l| l.ground == ground && l.left - 1. <= x && x < l.right + 1.)
            .min_by(|a, b| (a.y - y).abs().total_cmp(&(b.y - y).abs()))
            .copied()
    }

    pub fn exposed(&self, win: Window, seam: Rect) -> bool {
        self.windows.iter().take_while(|w| w.id != win.id).all(|w| {
            let r = w.rect;
            seam.right <= r.left || seam.left >= r.right || seam.bottom <= r.top || seam.top >= r.bottom
        })
    }
}

impl Playground {
    pub(crate) fn current_work(&self) -> Rect {
        self.scene.nearest((self.body.x, self.body.y - 1.)).1.work
    }

    pub(super) fn spawn(&mut self, now: Instant) {
        let home = self.scene.displays[0].work;
        let default = (home.right - self.size.width * 1.25, home.bottom);
        let (x, y) = self.saved.take().map_or(default, |[x, y]| {
            (x as f32 + self.size.width * 0.5, y as f32 + self.size.foot)
        });
        let (i, display) = self.scene.nearest((x, y - 1.));
        let w = display.work;
        let x = inset(x, w.left, w.right, self.size.half);
        let y = y.clamp((w.top + self.size.body).min(w.bottom), w.bottom);
        self.place((x, y));
        if let Some(ledge) =
            world::ledge_under(self.scene.surfaces(self.floor_only), x, y, 6. * self.size.scale)
            && (ledge.y - y).abs() < 6. * self.size.scale
        {
            self.land(ledge, now);
        } else if y >= w.bottom - 1. {
            self.land(self.scene.ledges[i], now);
        } else {
            self.fall();
        }
    }

    pub(super) fn ensure_visible(&mut self) {
        let w = self.current_work();
        let (x, y) = self.pos();
        let click = self.size.click_height();
        if x >= w.left && x < w.right && y >= w.top + click && y <= w.bottom + 1. {
            return;
        }
        let x = inset(x, w.left, w.right, self.size.half);
        let y = y.clamp((w.top + self.size.body).min(w.bottom), w.bottom);
        self.place((x, y));
        self.fall();
    }

    /// Use the actual on-screen window position while it is being dragged.
    /// Z-order scans are slower, so compare clipping only to a fresh anchor.
    pub(super) fn follow(&mut self, desktop: &mut impl Desktop) -> bool {
        match self.ground {
            Some(Ground::Window(id)) => self.ride(desktop, id),
            Some(Ground::Floor(_)) => {
                // Windows may enumerate monitors in a different order after
                // docking. Rebind by physical location, even for stacked screens.
                let (i, _) = self.scene.nearest((self.body.x, self.body.y - 1.));
                let floor = self.scene.ledges[i];
                if self.body.x < floor.left || self.body.x >= floor.right || self.body.y < floor.y - 1. {
                    self.fall();
                    return false;
                }
                self.body.y = floor.y;
                self.ground = Some(floor.ground);
                true
            }
            None => {
                self.fall();
                false
            }
        }
    }

    fn ride(&mut self, desktop: &mut impl Desktop, id: isize) -> bool {
        let Some(anchor) = self.anchor else {
            self.fall();
            return false;
        };
        let Some(rect) = desktop.frame(anchor) else {
            self.out.bubble = Some("哎呀！");
            self.out.event = Some("dropped");
            self.leave_window(id);
            return false;
        };
        let dx = rect.left - anchor.rect.left;
        let x = self.body.x + dx;
        let work = self.scene.nearest((x, rect.top)).1.work;
        let hidden = rect.top < work.top + self.size.click_height()
            || rect.top >= work.bottom
            || x < work.left
            || x >= work.right
            || x < rect.left
            || x >= rect.right;
        let current = self.scene.window(id);
        let covered = current.is_none_or(|w| {
            w.pid != anchor.pid
                || (w.rect == rect && self.scene.support(Ground::Window(id), x, rect.top).is_none())
        });
        if hidden || covered {
            self.leave_window(id);
            return false;
        }
        self.anchor = Some(Window { rect, ..anchor });
        self.place((x, rect.top));
        if let Some(walk) = self.walk.as_mut() {
            walk.to += dx;
        }
        true
    }

    pub(super) fn span(&self) -> Option<(f32, f32)> {
        let ground = self.ground?;
        let l = self.scene.support(ground, self.body.x, self.body.y)?;
        let pad = self.size.half.min((l.right - l.left) * 0.5);
        Some((l.left + pad, (l.right - pad).max(l.left + pad)))
    }
}
