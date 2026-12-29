use super::{geometry::inset, *};

pub(super) struct Drag {
    /// Fractions of the cell width and foot height keep the same point
    /// under the pointer while crossing a per-monitor DPI boundary.
    grip: Point,
    start: Instant,
    samples: Vec<(f64, f32, f32)>,
}

#[derive(Default)]
pub(super) struct Pointer {
    pub at: Option<Point>,
    pub still: Option<Instant>,
    pub carried: Option<Point>,
    away: Option<Instant>,
    fired: bool,
    pub greeted: bool,
}

impl Playground {
    /// Capture the grab offset instead of snapping the pet to the cursor.
    pub fn drag_begin(&mut self, x: i32, y: i32) {
        let now = Instant::now();
        self.route = None;
        self.request = None;
        self.active = None;
        self.walk = None;
        self.cue = None;
        self.anchor = None;
        self.lurk = None;
        self.through = None;
        self.ground = None;
        self.pointer.carried = None;
        self.dizzy = false;
        self.thrown = false;
        self.mode = Mode::Held;
        self.body.vx = 0.;
        self.body.vy = 0.;
        self.body.y += self.sink;
        self.sink = 0.;
        let (x, y) = (x as f32, y as f32);
        self.drag = Some(Drag {
            grip: (
                (self.body.x - x) / self.size.width.max(1.),
                (self.body.y - y) / self.size.foot.max(1.),
            ),
            start: now,
            samples: vec![(0., x, y)],
        });
    }

    pub fn drag_move(&mut self, x: i32, y: i32) {
        self.drag_to((x as f32, y as f32), Instant::now());
    }

    pub(super) fn drag_to(&mut self, point: Point, now: Instant) {
        let Some(drag) = &mut self.drag else { return };
        let t = now.saturating_duration_since(drag.start).as_secs_f64();
        let (x, y) = point;
        // Keep a release sample, including one after the pointer stopped.
        // Thin high polling-rate mice without shortening the fling interval.
        if drag.samples.len() > 1 && t - drag.samples.last().unwrap().0 < 0.002 {
            drag.samples.pop();
        }
        drag.samples.retain(|s| t - s.0 <= 0.1);
        drag.samples.push((t, x, y));
        self.position_held();
    }

    pub(super) fn position_held(&mut self) {
        let Some(drag) = &self.drag else { return };
        let Some(&(_, mx, my)) = drag.samples.last() else {
            return;
        };
        let (x, y) = (
            mx + drag.grip.0 * self.size.width,
            my + drag.grip.1 * self.size.foot,
        );
        let w = self.scene.nearest((mx, my)).1.work;
        if w.width() > 0. {
            let pad = self.size.half * 0.4;
            let shares_border = self.scene.displays.iter().any(|d| {
                let other = d.work;
                my >= other.top
                    && my < other.bottom
                    && (w.left == other.right && x < w.left + pad
                        || w.right == other.left && x > w.right - pad)
            });
            self.place((
                if shares_border {
                    x
                } else {
                    inset(x, w.left, w.right, pad)
                },
                y.clamp((w.top + self.size.click_height()).min(w.bottom), w.bottom),
            ));
        } else {
            self.place((x, y));
        }
    }

    pub fn drag_end(&mut self, x: i32, y: i32) {
        self.drop_at((x as f32, y as f32), Instant::now());
    }

    pub(super) fn drop_at(&mut self, p: Point, now: Instant) {
        self.drag_to(p, now);
        let Some(drag) = self.drag.take() else {
            return;
        };
        let (vx, vy) = world::fling(&drag.samples, 0.09);
        let speed = vx.hypot(vy);
        let scale = self.size.scale;
        let factor = if speed < 80. * scale {
            0.
        } else {
            (4200. * scale / speed.max(1.)).min(1.)
        };
        self.fall();
        self.body.vx = vx * factor;
        self.body.vy = vy * factor;
        self.thrown = speed > 700. * scale;
        self.last = Some(now);
        self.pointer.still = Some(now);
    }

    pub(super) fn fall(&mut self) {
        self.ground = None;
        self.anchor = None;
        self.walk = None;
        self.active = None;
        self.cue = None;
        self.lurk = None;
        self.through = None;
        self.mode = Mode::Flying;
        self.body.vx = 0.;
        self.body.vy = 0.;
    }

    pub(super) fn leave_window(&mut self, id: isize) {
        self.fall();
        // Discard this surface immediately. A live HWND can disappear or
        // move a few frames before the next z-order snapshot.
        self.through = Some(Ground::Window(id));
    }

    pub(super) fn launch(&mut self, to: Point, lurk: Option<isize>) {
        let from = self.pos();
        let g = world::GRAVITY * self.size.scale;
        let lift = (50. * self.size.scale)
            .min((from.1.min(to.1) - self.current_work().top - self.size.click_height()).max(2.));
        let (vx, vy, _) = world::hop(from, to, g, lift);
        self.through = self.ground.filter(|_| to.1 > from.1 + 1.);
        self.ground = None;
        self.anchor = None;
        self.walk = None;
        self.mode = Mode::Flying;
        self.lurk = lurk;
        self.body.vx = vx;
        self.body.vy = vy;
        if vx.abs() > 1. {
            self.left = vx < 0.;
        }
    }

    pub(super) fn flight(&mut self, now: Instant, mut dt: f32) {
        let g = world::GRAVITY * self.size.scale;
        // Substep to keep high-speed throws and hops stable through a missed
        // paint. A downward hop must pass through its original ledge.
        let all = self.scene.surfaces(self.floor_only);
        let pass = self.through.map(|src| {
            all.iter()
                .copied()
                .filter(|l| l.ground != src)
                .collect::<Vec<_>>()
        });
        let surfaces = pass.as_deref().unwrap_or(all);
        while dt > 0. {
            let step = dt.min(1. / 120.);
            dt -= step;
            let mut bounds = self.scene.bounds;
            bounds.top = (bounds.top + self.size.click_height() - 1.).min(bounds.bottom - 1.);
            let landing = world::fall(&mut self.body, step, g, surfaces, bounds, self.size.half);
            if let Some(hit) = landing {
                if hit.ledge.ground == Ground::Floor(usize::MAX) {
                    self.rescue(now);
                    return;
                }
                self.dizzy |= hit.impact > world::DIZZY_IMPACT * self.size.scale;
                if self.body.vy == 0. {
                    self.land(hit.ledge, now);
                    return;
                }
            }
            // Landing does not fire when entering a shorter monitor below
            // its floor or traversing an unoccupied gap between displays.
            if !self
                .scene
                .displays
                .iter()
                .any(|d| d.work.contains(self.body.x, self.body.y - 0.1))
            {
                self.rescue(now);
                return;
            }
        }
        if self.body.vx.abs() > 2. {
            self.left = self.body.vx < 0.;
        }
        self.out
            .pose(if self.body.vy < 0. { "jump" } else { "fall" }, self.left);
    }

    fn rescue(&mut self, now: Instant) {
        let (i, d) = self.scene.nearest(self.pos());
        let w = d.work;
        let old = self.body.x;
        self.body.x = inset(old, w.left, w.right, self.size.half);
        if self.body.x != old {
            self.body.vx *= -0.4;
        }
        if self.body.y >= w.bottom {
            self.land(self.scene.ledges[i], now);
        } else {
            self.body.y = self.body.y.max((w.top + self.size.click_height()).min(w.bottom));
            self.body.vy = self.body.vy.max(0.);
            self.through = None;
            self.out.pose("fall", self.left);
        }
    }

    pub(super) fn land(&mut self, ledge: Ledge, now: Instant) {
        self.body.x = inset(self.body.x, ledge.left, ledge.right, self.size.half);
        self.body.y = ledge.y;
        self.body.vx = 0.;
        self.body.vy = 0.;
        self.mode = Mode::Grounded;
        self.ground = Some(ledge.ground);
        self.anchor = match ledge.ground {
            Ground::Window(id) => self.scene.window(id),
            _ => None,
        };
        self.through = None;
        self.pause = Some(now + Duration::from_millis(1200));
        if std::mem::take(&mut self.thrown) {
            self.out.event = Some("thrown");
            if !self.dizzy {
                self.react("wave", now, 750);
            }
        }
        if std::mem::take(&mut self.dizzy) && self.lurk.is_none() && self.request.is_none() {
            self.react("dizzy", now, 2300);
            self.out.bubble = Some("头好晕～");
        }
        if let Some(id) = self.lurk.take()
            && let Some(win) = self.anchor.filter(|w| w.id == id)
        {
            self.enter_window(win, now);
        } else {
            self.active = None;
        }
    }

    pub(super) fn observe_cursor(
        &mut self,
        desktop: &mut impl Desktop,
        now: Instant,
        prefs: &PlayPrefs,
        busy: bool,
    ) {
        let Some(p) = desktop.cursor() else {
            self.pointer = Pointer::default();
            return;
        };
        let free = !busy && !self.busy();
        let ptr = &mut self.pointer;
        if ptr.at.is_none_or(|(x, y)| (x - p.0).abs() + (y - p.1).abs() > 3.) {
            ptr.fired = false;
            ptr.greeted = false;
            ptr.still = Some(now);
            ptr.at = Some(p);
        }
        if free
            && !ptr.fired
            && ptr
                .still
                .is_some_and(|at| now.saturating_duration_since(at) >= Duration::from_secs(3))
        {
            ptr.fired = true;
            self.out.event = Some("cursor_rest");
        }
        let distance = (self.body.x - p.0).hypot(self.body.y - self.size.body * 0.5 - p.1);
        if distance >= 220. * self.size.scale {
            ptr.away.get_or_insert(now);
        } else if ptr
            .away
            .take()
            .is_some_and(|at| now.saturating_duration_since(at) >= Duration::from_secs(90))
            && free
            && prefs.chase
        {
            self.react("wave", now, 1400);
        }
    }

    pub(super) fn look_at_cursor(&mut self, now: Instant) {
        if let Some((x, y)) = self.pointer.at {
            let delta = (x - self.body.x, y - self.body.y + self.size.body * 0.72);
            if delta.0.hypot(delta.1) > self.size.half * 0.25
                && self
                    .pointer
                    .still
                    .is_some_and(|at| now.saturating_duration_since(at) < Duration::from_secs(4))
            {
                self.out.pose("look", false);
                self.out.hold = Some(look_frame(delta));
            }
        }
    }
}

/// V2 look cells begin at twelve o'clock and progress clockwise.
pub(super) fn look_frame((x, y): Point) -> u32 {
    ((x.atan2(-y) * 8. / std::f32::consts::PI).round() as i32).rem_euclid(16) as u32
}
