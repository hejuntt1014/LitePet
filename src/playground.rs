//! Desktop pet dynamics. All coordinates, including the mask used for peeking,
//! are physical screen pixels. The renderer owns the transparent HWND.

use litepet_core::{
    art::Book,
    roam::{self, Rng},
    world::{self, Body, Ground, Ledge, Rect},
};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[path = "playground/artwork.rs"]
mod artwork;
#[path = "playground/games.rs"]
mod games;
#[path = "playground/geometry.rs"]
mod geometry;
#[path = "playground/movement.rs"]
mod movement;
#[cfg(windows)]
#[path = "playground/native.rs"]
mod native;
#[path = "playground/peek.rs"]
mod peek;
#[path = "playground/push.rs"]
mod push;
#[cfg(test)]
#[path = "playground/tests.rs"]
mod tests;

use artwork::Metrics;
use games::{Destination, Game, Request, Walk};
use geometry::{Desktop, Scene, Window};
use movement::{Drag, Pointer};
use peek::Hide;
use push::{Contact, Ramp};

type Point = (f32, f32);

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct PlayPrefs {
    pub roam: bool,
    pub windows: bool,
    pub climb: bool,
    pub peek: bool,
    pub taskbar: bool,
    pub chase: bool,
    pub look: bool,
    pub quiet: bool,
    pub push: bool,
    pub prank: bool,
}

impl Default for PlayPrefs {
    fn default() -> Self {
        Self {
            roam: true,
            windows: true,
            climb: true,
            peek: true,
            taskbar: true,
            chase: false,
            look: true,
            quiet: true,
            push: false,
            prank: false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Placement {
    /// Top-left corner of the complete sprite cell, before clipping.
    pub x: i32,
    pub y: i32,
    /// None leaves the pose to the pet's own routine or idle animator.
    pub pose: Option<&'static str>,
    pub flip: bool,
    pub hold: Option<u32>,
    pub pace: f32,
    pub clip: Option<Rect>,
    pub hidden: bool,
    pub moving: bool,
    /// Single-tick notifications, even while the corresponding pose loops.
    pub bubble: Option<&'static str>,
    pub event: Option<&'static str>,
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            pose: None,
            flip: false,
            hold: None,
            pace: 1.,
            clip: None,
            hidden: false,
            moving: false,
            bubble: None,
            event: None,
        }
    }
}

impl Placement {
    fn pose(&mut self, name: &'static str, flip: bool) {
        self.pose = Some(name);
        self.flip = flip;
    }

    fn run(&mut self, left: bool) {
        self.pose(if left { "left" } else { "right" }, false);
        self.pace = 0.65;
        self.moving = true;
    }
}

#[derive(Clone, Copy, Default, Debug)]
enum Mode {
    #[default]
    Spawn,
    Grounded,
    Held,
    Flying,
    Climbing {
        wall: f32,
        right: bool,
        window: Option<Window>,
    },
    Hanging {
        until: Instant,
    },
    Hiding(Hide),
    Pushing {
        touch: Contact,
        until: Instant,
        carry: f32,
    },
    Ramp(Ramp),
}

#[derive(Default)]
pub struct Playground {
    scene: Scene,
    size: Metrics,
    mode: Mode,
    body: Body,
    ground: Option<Ground>,
    anchor: Option<Window>,
    saved: Option<[i32; 2]>,
    last: Option<Instant>,
    rng: Rng,
    walk: Option<Walk>,
    route: Option<(Destination, f32)>,
    request: Option<Request>,
    active: Option<Request>,
    pause: Option<Instant>,
    cue: Option<(&'static str, Instant)>,
    hide_until: Option<Instant>,
    left: bool,
    sink: f32,
    drag: Option<Drag>,
    pointer: Pointer,
    thrown: bool,
    dizzy: bool,
    through: Option<Ground>,
    floor_only: bool,
    lurk: Option<isize>,
    out: Placement,
}

impl Playground {
    /// Persisted coordinates are read once; later monitor changes are resolved
    /// from the feet so scaling never leaves the pet in midair.
    pub fn reset(&mut self, spot: Option<[i32; 2]>) {
        *self = Self {
            saved: spot,
            ..Self::default()
        };
    }

    pub fn art_changed(&mut self) {
        self.size.invalidate();
    }

    pub fn scene(&self) -> (&[Ledge], Rect, Body, Option<Ground>) {
        (&self.scene.ledges, self.scene.bounds, self.body, self.ground)
    }

    pub fn left(&self) -> bool {
        self.left
    }

    pub fn body_size(&self) -> (f32, f32) {
        (self.size.half, self.size.body)
    }

    /// Stable location excludes the temporary seat offset drawn below a ledge.
    pub fn spot(&self) -> [i32; 2] {
        [
            (self.body.x - self.size.width * 0.5).round() as i32,
            (self.body.y - self.size.foot).round() as i32,
        ]
    }

    pub fn arrived(&self) -> bool {
        self.route.is_none() && self.walk.is_none_or(|walk| !walk.travel())
    }

    pub fn busy(&self) -> bool {
        !matches!(self.mode, Mode::Spawn | Mode::Grounded)
            || self.walk.is_some()
            || self.route.is_some()
            || self.request.is_some()
            || self.cue.is_some()
    }

    /// Manual previews may run a passive behavior once while its automatic
    /// switch is off. Moving the pointer or another window always needs opt-in.
    pub fn action(&mut self, id: &str, prefs: &PlayPrefs) -> bool {
        let Some(game) = Game::parse(id) else {
            return false;
        };
        if !game.allowed(prefs, true) {
            return false;
        }
        match game {
            Game::Reset => self.reset(None),
            Game::Stop => {
                self.request = None;
                self.hide_until = None;
                self.cancel();
            }
            _ => self.request = Some(Request { game, manual: true }),
        }
        true
    }

    /// AI and habit requests never interrupt a drag, a routine or the owner.
    pub fn try_action(&mut self, id: &str, prefs: &PlayPrefs) -> bool {
        let Some(game) = Game::parse(id) else {
            return false;
        };
        if self.busy() || !game.allowed(prefs, false) {
            return false;
        }
        self.request = Some(Request { game, manual: false });
        true
    }

    #[cfg(windows)]
    pub fn tick(
        &mut self,
        now: Instant,
        prefs: &PlayPrefs,
        book: &Book,
        width: i32,
        height: i32,
        busy: bool,
    ) -> Placement {
        self.step(&mut native::Windows, now, prefs, book, (width, height), busy)
    }

    fn step(
        &mut self,
        desktop: &mut impl Desktop,
        now: Instant,
        prefs: &PlayPrefs,
        book: &Book,
        size: (i32, i32),
        busy: bool,
    ) -> Placement {
        let dt = self
            .last
            .replace(now)
            .map_or(0., |t| now.saturating_duration_since(t).as_secs_f32())
            .min(0.16);
        let before = self.pos();
        let last_sink = self.sink;
        self.out = Placement::default();
        let changed = self.size.update(book, size);
        self.sync_scene(desktop, now, prefs, changed);
        self.interrupt_if_needed(prefs, now);
        let hide = !matches!(self.mode, Mode::Held)
            && (self.hide_until.is_some_and(|t| now < t)
                || prefs.quiet && self.scene.fullscreen(self.body, self.size));
        if hide {
            self.out.hidden = true;
            if matches!(self.mode, Mode::Pushing { .. } | Mode::Ramp(_)) || self.walk.is_some() {
                self.cancel();
            }
        } else {
            self.observe_cursor(desktop, now, prefs, busy);
            self.advance(desktop, now, prefs, busy, dt);
        }
        self.placement(before, last_sink, dt)
    }

    fn sync_scene(&mut self, desktop: &mut impl Desktop, now: Instant, prefs: &PlayPrefs, changed: bool) {
        let requested_window = [self.active, self.request]
            .into_iter()
            .flatten()
            .any(|r| r.game.needs_window());
        let need_windows = prefs.windows
            || prefs.peek
            || prefs.climb
            || prefs.push
            || requested_window
            || self.anchor.is_some();
        self.floor_only = !prefs.windows && !requested_window;
        let opening = self.request.is_some() && !matches!(self.mode, Mode::Flying | Mode::Held);
        let refreshed = self
            .scene
            .scan(desktop, now, self.size, need_windows, changed || opening);
        if matches!(self.mode, Mode::Spawn) {
            self.spawn(now);
        } else if refreshed && matches!(self.mode, Mode::Held) {
            self.position_held();
        } else if refreshed && !matches!(self.mode, Mode::Hiding(_)) {
            self.ensure_visible();
        }
    }

    fn interrupt_if_needed(&mut self, prefs: &PlayPrefs, now: Instant) {
        if self.active.is_some_and(|r| !r.game.allowed(prefs, r.manual))
            || self.request.is_some_and(|r| r.manual) && !matches!(self.mode, Mode::Flying | Mode::Held)
        {
            self.cancel();
        }
        if self.request.is_some_and(|r| r.game == Game::Quiet) {
            self.request = None;
            self.hide_until = Some(now + Duration::from_millis(2500));
        }
    }

    fn placement(&mut self, before: Point, last_sink: f32, dt: f32) -> Placement {
        let sit = self.out.pose == Some("sit");
        let target = if sit { self.seat_depth() } else { 0. };
        if !matches!(self.mode, Mode::Grounded) {
            self.sink = 0.;
        } else if (target - self.sink).abs() < 0.5 {
            self.sink = target;
        } else {
            self.sink += (target - self.sink) * (dt * 9.).min(1.);
        }
        self.out.x = (self.body.x - self.size.width * 0.5).round() as i32;
        self.out.y = (self.body.y + self.sink - self.size.foot).round() as i32;
        self.out.moving |= !self.out.hidden
            && (before != self.pos()
                || (last_sink - self.sink).abs() > 0.01
                || matches!(
                    self.mode,
                    Mode::Flying
                        | Mode::Climbing { .. }
                        | Mode::Held
                        | Mode::Hiding(_)
                        | Mode::Ramp(_)
                        | Mode::Pushing { .. }
                ));
        self.out
    }

    fn advance(&mut self, desktop: &mut impl Desktop, now: Instant, prefs: &PlayPrefs, busy: bool, dt: f32) {
        match self.mode {
            Mode::Spawn => {}
            Mode::Held => self.out.pose("held", false),
            Mode::Flying => self.flight(now, dt),
            Mode::Climbing { wall, right, window } => self.climb(desktop, now, dt, wall, right, window),
            Mode::Hanging { until } => {
                if now >= until {
                    self.fall();
                } else {
                    self.out
                        .pose(if self.size.hang { "hang" } else { "wave" }, self.left);
                }
            }
            Mode::Hiding(hide) => self.peek(desktop, now, hide),
            Mode::Pushing { touch, until, carry } => self.push(desktop, now, dt, touch, until, carry),
            Mode::Ramp(ramp) => self.ramp(desktop, now, ramp),
            Mode::Grounded => {
                if self.follow(desktop) {
                    self.on_ground(desktop, now, prefs, busy, dt);
                }
            }
        }
    }

    fn on_ground(
        &mut self,
        desktop: &mut impl Desktop,
        now: Instant,
        prefs: &PlayPrefs,
        busy: bool,
        dt: f32,
    ) {
        if let Some((target, stride)) = self.route.take() {
            self.cue = None;
            self.start_route(target, stride);
        }
        if let Some(r) = self.request.take()
            && r.game.allowed(prefs, r.manual)
        {
            self.cue = None;
            self.start(r, now);
            if !matches!(self.mode, Mode::Grounded) {
                return;
            }
        }
        if let Some((pose, until)) = self.cue {
            if until > now {
                if pose == "look" {
                    self.look_at_cursor(now)
                } else {
                    self.out.pose(pose, false);
                }
                return;
            }
            self.cue = None;
        }
        if busy && self.active.is_none() && self.arrived() {
            self.walk = None;
            return;
        }
        if self.walk.is_none() && self.pause.is_none_or(|t| t <= now) && !busy && self.active.is_none() {
            self.choose(now, prefs);
            if !matches!(self.mode, Mode::Grounded) {
                return;
            }
        }
        if let Some(walk) = self.walk {
            self.walk_step(desktop, now, dt, walk);
        } else if !busy && self.size.sit && matches!(self.ground, Some(Ground::Window(_))) {
            self.out.pose("sit", false);
        } else if !busy && prefs.look && self.size.look {
            self.look_at_cursor(now);
        }
    }

    fn seat_depth(&self) -> f32 {
        let depth = self.size.seat;
        match self.ground {
            Some(Ground::Window(_)) => depth,
            Some(Ground::Floor(i)) => self
                .scene
                .displays
                .get(i)
                .map_or(0., |d| depth.min((d.full.bottom - d.work.bottom - 1.).max(0.))),
            None => 0.,
        }
    }

    fn pos(&self) -> Point {
        (self.body.x, self.body.y)
    }

    fn place(&mut self, point: Point) {
        self.body.x = point.0;
        self.body.y = point.1;
    }

    fn rest(&mut self, now: Instant) {
        self.walk = None;
        self.active = None;
        self.pause = Some(now + Duration::from_millis(roam::rest_ms(&mut self.rng)));
    }

    fn react(&mut self, pose: &'static str, now: Instant, ms: u64) {
        self.cue = Some((pose, now + Duration::from_millis(ms)));
        self.out.pose(pose, false);
        self.pause = Some(now + Duration::from_millis(ms + 900));
    }

    fn cancel(&mut self) {
        self.route = None;
        self.active = None;
        self.walk = None;
        self.lurk = None;
        self.cue = None;
        self.pointer.carried = None;
        self.pause = self.last.map(|t| t + Duration::from_secs(3));
        match self.mode {
            Mode::Hiding(hide) => {
                self.restore_hide(hide);
            }
            Mode::Climbing { .. } | Mode::Hanging { .. } | Mode::Pushing { .. } | Mode::Ramp(_) => {
                self.fall()
            }
            _ => {}
        }
    }
}
