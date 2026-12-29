//! Peeking is a render mask. We never change another window's z-order or
//! obscure its input region with an invisible pet.
use super::{games::After, *};

const DUCK: f32 = 0.45;
const CYCLE: f32 = 2.6;
const ALL: Rect = Rect {
    left: f32::NEG_INFINITY,
    top: f32::NEG_INFINITY,
    right: f32::INFINITY,
    bottom: f32::INFINITY,
};

#[derive(Debug, Clone, Copy)]
enum Spot {
    Taskbar,
    Side { left: bool, drop: f32 },
    Top(f32),
    Bottom(f32),
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Hide {
    pub entry: Point,
    window: Option<Window>,
    started: Instant,
    spot: Spot,
    side_in: bool,
    cycles: u32,
}

fn ease(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn lerp(a: Point, b: Point, t: f32) -> Point {
    let t = t.clamp(0., 1.);
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

fn lean(elapsed: f32) -> f32 {
    let p = (elapsed / CYCLE).fract();
    ease(p / 0.18) * (1. - ease((p - 0.62) / 0.16))
}

impl Playground {
    pub(super) fn choose_peek(&mut self, l: f32, r: f32, force: bool) -> bool {
        let (x, y) = self.pos();
        let s = self.size;
        let work = self.current_work();
        let Some(win) = self
            .scene
            .windows
            .iter()
            .find(|w| {
                !w.maximized
                    && w.rect.width() > s.half * 2.6
                    && w.rect.height() > s.body * 1.05
                    && w.rect.right > work.left
                    && w.rect.left < work.right
                    && w.rect.bottom > work.top
                    && w.rect.top < work.bottom
                    && !(w.rect.left <= work.left
                        && w.rect.right >= work.right
                        && w.rect.top <= work.top
                        && w.rect.bottom >= work.bottom)
            })
            .copied()
        else {
            return false;
        };
        if let Some(ledge) = self
            .scene
            .ledges
            .iter()
            .find(|l| l.ground == Ground::Window(win.id) && l.right > work.left && l.left < work.right)
        {
            let to = ledge.left
                + s.half
                + (ledge.right - ledge.left - 2. * s.half).max(0.) * self.rng.unit() as f32;
            if self.ground == Some(ledge.ground) {
                self.walk = Some(Walk::new(to, After::Enter(win)));
                return true;
            }
            if force
                || ((to - x).abs() < 650. * s.scale
                    && (30. * s.scale..=420. * s.scale).contains(&(y - ledge.y)))
            {
                self.launch((to, ledge.y), Some(win.id));
                return true;
            }
        }
        let middle = y - s.body * 0.5;
        if middle < win.rect.top || middle > win.rect.bottom {
            return false;
        }
        self.walk = [true, false]
            .into_iter()
            .filter_map(|left| {
                let to = win.edge(left) + if left { -1. } else { 1. } * (s.half + 2.);
                (to >= l && to <= r && (force || (to - x).abs() < 700. * s.scale))
                    .then_some(Walk::new(to, After::Sneak { win, left }))
            })
            .min_by(|a, b| (a.to - x).abs().total_cmp(&(b.to - x).abs()));
        self.walk.is_some()
    }

    fn hide(&mut self, now: Instant, window: Option<Window>, spot: Spot, side_in: bool) {
        self.mode = Mode::Hiding(Hide {
            entry: self.pos(),
            window,
            started: now,
            spot,
            side_in,
            cycles: 2 + (self.rng.unit() * 2.) as u32,
        });
    }

    pub(super) fn peek_taskbar(&mut self, now: Instant) {
        self.hide(now, None, Spot::Taskbar, false);
    }

    pub(super) fn enter_side(&mut self, win: Window, left: bool, now: Instant) {
        let low = self.size.body * 1.05;
        let high = win.rect.bottom.min(self.body.y) - win.rect.top;
        let drop = low + (high - low).max(0.) * self.rng.unit() as f32;
        self.hide(now, Some(win), Spot::Side { left, drop }, true);
    }

    pub(super) fn enter_window(&mut self, win: Window, now: Instant) {
        let s = self.size;
        let rect = win.rect;
        let work = self.current_work();
        let start = (rect.left.max(work.left) - rect.left + s.half).min(rect.width());
        let end = rect.right.min(work.right) - rect.left - s.half;
        let along = start + (end - start).max(0.) * self.rng.unit() as f32;
        let mut spots = vec![Spot::Top(along)];
        let space = (rect.bottom.min(work.bottom) - rect.top - s.body).max(0.);
        let drop = s.body + space * self.rng.unit() as f32;
        if rect.left >= work.left + s.half * 1.3 {
            spots.push(Spot::Side { left: true, drop });
        }
        if rect.right <= work.right - s.half * 1.3 {
            spots.push(Spot::Side { left: false, drop });
        }
        if s.hang && rect.bottom + s.body * 1.1 < work.bottom {
            spots.push(Spot::Bottom(along));
        }
        let spot = spots[(self.rng.unit() * spots.len() as f64) as usize];
        self.hide(now, Some(win), spot, false);
    }

    pub(super) fn peek(&mut self, desktop: &mut impl Desktop, now: Instant, mut hide: Hide) {
        let elapsed = now.saturating_duration_since(hide.started).as_secs_f32();
        let duration = hide.cycles as f32 * CYCLE;
        let Some(win) = hide.window else {
            let floor = hide.entry.1;
            if elapsed >= 2. * DUCK + duration {
                self.leave_hide(hide, now);
                return;
            }
            let show = if elapsed < DUCK {
                1. - ease(elapsed / DUCK)
            } else if elapsed >= DUCK + duration {
                ease((elapsed - DUCK - duration) / DUCK)
            } else {
                0.40 * lean(elapsed - DUCK)
            };
            self.body.y = floor + (1. - show) * self.size.body;
            self.out.clip = Some(Rect { bottom: floor, ..ALL });
            self.out.pose("idle", false);
            self.out.hold = Some(0);
            return;
        };
        let Some(rect) = desktop.frame(win) else {
            self.place(hide.entry);
            self.leave_window(win.id);
            self.out.event = Some("dropped");
            return;
        };
        let delta = (rect.left - win.rect.left, rect.top - win.rect.top);
        hide.entry.0 += delta.0;
        if !hide.side_in {
            hide.entry.1 += delta.1;
        }
        let current = Window { rect, ..win };
        hide.window = Some(current);
        self.mode = Mode::Hiding(hide);
        let work = self.scene.nearest(hide.entry).1.work;
        if !work.contains(hide.entry.0, hide.entry.1 - 1.)
            || rect.width() < self.size.half * 2.
            || !hide.side_in
                && (hide.entry.0 >= rect.right || hide.entry.1 < work.top + self.size.click_height())
        {
            self.place(hide.entry);
            self.fall();
            self.ensure_visible();
            return;
        }
        let s = self.size;
        let (hidden, mask) = match hide.spot {
            Spot::Side { left, drop } => {
                let edge = current.edge(left);
                let dx = if left { 1. } else { -1. } * s.width * 0.56;
                let clip = if left {
                    Rect { right: edge, ..ALL }
                } else {
                    Rect { left: edge, ..ALL }
                };
                (
                    (edge + dx, (rect.top + drop).min(rect.bottom).min(work.bottom)),
                    clip,
                )
            }
            Spot::Top(a) => (
                (rect.left + a, rect.top + s.foot + 2.),
                Rect {
                    bottom: rect.top,
                    ..ALL
                },
            ),
            Spot::Bottom(a) => (
                (rect.left + a, rect.bottom - 2.),
                Rect {
                    top: rect.bottom,
                    ..ALL
                },
            ),
            Spot::Taskbar => return,
        };
        let (door, enter, door_mask) = if hide.side_in {
            let inside = (hidden.0, hide.entry.1);
            let t = ((inside.0 - hide.entry.0).abs() / (roam::WALK_SPEED * s.scale)).max(DUCK);
            (inside, t, mask)
        } else {
            (
                (hide.entry.0, rect.top + s.foot + 2.),
                DUCK,
                Rect {
                    bottom: rect.top,
                    ..ALL
                },
            )
        };
        let travel = ((hidden.0 - door.0).hypot(hidden.1 - door.1) / (roam::WALK_SPEED * s.scale * 3.))
            .clamp(0.20, 2.0);
        let total = 2. * (enter + travel) + duration;
        if elapsed >= total {
            self.leave_hide(hide, now);
            return;
        }
        self.out.pose("idle", false);
        self.out.hold = Some(0);
        let phase = elapsed.min(total - elapsed);
        if phase < enter {
            self.place(lerp(hide.entry, door, ease(phase / enter)));
            self.out.clip = Some(door_mask);
            if hide.side_in {
                self.out.hold = None;
                self.out.run((door.0 < hide.entry.0) == (elapsed < enter));
            }
        } else if phase < enter + travel {
            self.place(lerp(door, hidden, (phase - enter) / travel));
            self.out.clip = Some(Rect::default());
        } else {
            let t = elapsed - enter - travel;
            let cycle = (t / CYCLE).floor();
            let share = 0.20 + 0.4 * ((cycle + 1.) * 0.618_034 + hide.entry.0.abs() * 0.013).fract();
            let show = match hide.spot {
                Spot::Side { left, .. } => {
                    let sign = if left { -1. } else { 1. };
                    if s.peek {
                        self.out.pose("peek", left);
                        self.out.hold = None;
                    }
                    (
                        current.edge(left) + sign * s.peek_half * (2. * share - 1.),
                        hidden.1,
                    )
                }
                Spot::Top(_) => (hidden.0, rect.top + s.body * (1. - share)),
                Spot::Bottom(_) => {
                    self.out.pose("hang", false);
                    self.out.hold = None;
                    (hidden.0, rect.bottom + s.grip)
                }
                Spot::Taskbar => return,
            };
            self.place(lerp(hidden, show, lean(t)));
            self.out.clip = Some(mask);
        }
    }

    fn leave_hide(&mut self, hide: Hide, now: Instant) {
        self.restore_hide(hide);
        self.rest(now);
    }

    pub(super) fn restore_hide(&mut self, hide: Hide) {
        self.mode = Mode::Grounded;
        self.place(hide.entry);
        if !hide.side_in && hide.window.is_some() {
            self.anchor = hide.window;
        }
        self.ensure_visible();
    }
}
