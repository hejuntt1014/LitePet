use super::{games::After, *};

#[derive(Debug, Clone, Copy)]
pub(super) struct Contact {
    window: Window,
    dir: f32,
    pull: bool,
    stand: Point,
    work: Rect,
}

impl Contact {
    fn seam(self, size: Metrics, dx: f32) -> Rect {
        let r = self.window.rect;
        let edge = self.window.edge(self.dir > 0.);
        Rect {
            left: edge + dx.min(0.) - 1.,
            right: edge + dx.max(0.) + 1.,
            top: (self.stand.1 - size.body).max(r.top),
            bottom: self.stand.1.min(r.bottom),
        }
    }

    fn room(self) -> f32 {
        let w = self.work;
        let r = self.window.rect;
        match (self.pull, self.dir > 0.) {
            (true, true) => r.right - w.right,
            (true, false) => w.left - r.left,
            (false, true) => w.right - r.right,
            (false, false) => r.left - w.left,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Ramp {
    contact: Contact,
    from: Point,
    start: Instant,
    seconds: f32,
}

impl Playground {
    /// Only small, movable windows on this display are eligible. A pull may
    /// return an off-screen edge, but neither direction may make it less visible.
    pub(super) fn choose_push(&mut self, l: f32, r: f32, pull_only: bool, force: bool) -> bool {
        let work = self.current_work();
        let s = self.size;
        let (x, y) = self.pos();
        let mut choices = Vec::new();
        for &window in self.scene.windows.iter().take(8) {
            let rect = window.rect;
            if window.maximized
                || self.ground == Some(Ground::Window(window.id))
                || rect.width() > work.width() * 0.85
                || rect.height() > work.height()
                || rect.width() * rect.height() > work.width() * work.height() * 0.65
                || rect.top < work.top
                || rect.top >= work.bottom
                || rect.bottom <= work.top
            {
                continue;
            }
            let feet = y.clamp(
                (rect.top + s.body * 0.6).min(rect.bottom),
                rect.bottom + s.body * 0.45,
            );
            let rise = (feet - y).abs();
            if !force && rise > 520. * s.scale || feet > work.bottom {
                continue;
            }
            for dir in [-1., 1.] {
                let far = if dir > 0. {
                    rect.right > work.right
                } else {
                    rect.left < work.left
                };
                let pull = far
                    && !self.scene.displays.iter().any(|d| {
                        d.work
                            .contains(if dir > 0. { rect.right - 1. } else { rect.left }, rect.top + 1.)
                    });
                if !pull && (far || pull_only) {
                    continue;
                }
                let at = window.edge(dir > 0.) - dir * if pull { s.pull_x } else { s.push_x };
                if at - s.half < work.left
                    || at + s.half > work.right
                    || !force && (at - x).abs() > 900. * s.scale
                {
                    continue;
                }
                let level = rise < 12. * s.scale;
                let stand = (at, if level { y } else { feet });
                let touch = Contact {
                    window,
                    dir,
                    pull,
                    stand,
                    work,
                };
                let seam = touch.seam(s, 0.);
                let palm = stand.1 - s.body * 0.525;
                if palm < rect.top
                    || palm >= rect.bottom
                    || seam.left < work.left
                    || seam.right > work.right
                    || touch.room() < 1.
                    || !self.scene.exposed(window, seam)
                {
                    continue;
                }
                let start = if level {
                    if at < l || at > r {
                        continue;
                    }
                    at
                } else {
                    (at - dir * rise * 0.9).clamp(l, r)
                };
                choices.push((
                    !pull,
                    (start - x).abs() + rise,
                    Walk::new(start, After::Push(touch)),
                ));
            }
        }
        self.walk = choices
            .into_iter()
            .min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
            .map(|(_, _, walk)| walk);
        self.walk.is_some()
    }

    pub(super) fn contact_present(&self, desktop: &mut impl Desktop, c: Contact) -> bool {
        desktop.frame(c.window) == Some(c.window.rect)
            && self.scene.displays.iter().any(|d| d.work == c.work)
            && self.scene.exposed(c.window, c.seam(self.size, 0.))
    }

    pub(super) fn start_push(&mut self, touch: Contact, now: Instant) {
        let from = self.pos();
        let distance = (from.0 - touch.stand.0).hypot(from.1 - touch.stand.1);
        if distance > 2. * self.size.scale {
            self.mode = Mode::Ramp(Ramp {
                contact: touch,
                from,
                start: now,
                seconds: (distance / (roam::WALK_SPEED * self.size.scale * 1.3)).max(0.2),
            });
            self.ground = None;
            self.anchor = None;
            return;
        }
        self.left = touch.dir < 0.;
        self.place(touch.stand);
        let duration = if touch.pull { 4000 } else { 1300 };
        self.mode = Mode::Pushing {
            touch,
            until: now + Duration::from_millis(duration),
            carry: 0.,
        };
    }

    pub(super) fn ramp(&mut self, desktop: &mut impl Desktop, now: Instant, ramp: Ramp) {
        if !self.contact_present(desktop, ramp.contact) {
            self.fall();
            return;
        }
        let t = (now.saturating_duration_since(ramp.start).as_secs_f32() / ramp.seconds).min(1.);
        let from = ramp.from;
        let to = ramp.contact.stand;
        self.left = to.0 < from.0;
        self.place((from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
        self.out.run(self.left);
        if t >= 1. {
            self.start_push(ramp.contact, now);
        }
    }

    pub(super) fn push(
        &mut self,
        desktop: &mut impl Desktop,
        now: Instant,
        dt: f32,
        mut touch: Contact,
        until: Instant,
        carry: f32,
    ) {
        let size = self.size;
        let room = touch.room();
        let dir = if touch.pull { -touch.dir } else { touch.dir };
        let total = carry + dt * 55. * size.scale;
        let dx = dir * total.trunc().min(room);
        let new_x = touch.stand.0 + dx;
        let safe_span = self
            .span()
            .unwrap_or((touch.work.left + size.half, touch.work.right - size.half));
        let stop = now >= until
            || room < 1.
            || new_x < safe_span.0
            || new_x > safe_span.1
            || !self.contact_present(desktop, touch)
            || dx != 0. && !desktop.slide(touch.window, touch.seam(size, dx), dx as i32);
        if stop {
            if self.ground.is_some() {
                self.mode = Mode::Grounded;
                self.rest(now);
            } else {
                self.fall();
            }
            return;
        }
        touch.stand.0 = new_x;
        touch.window.rect.left += dx;
        touch.window.rect.right += dx;
        self.place(touch.stand);
        self.mode = Mode::Pushing {
            touch,
            until,
            carry: total.fract(),
        };
        if touch.pull && size.pull {
            self.out.pose("pull", self.left);
        } else if size.push {
            self.out.pose("push", self.left);
        } else {
            self.out.run(self.left);
        }
        self.out.pace = 1.4;
    }
}
