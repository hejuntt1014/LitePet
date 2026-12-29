use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Game {
    Roam,
    Windows,
    Hop,
    Climb,
    Hang,
    Peek,
    Taskbar,
    Sit,
    Chase,
    Look,
    Quiet,
    Push,
    Pull,
    Prank,
    Stop,
    Reset,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Request {
    pub game: Game,
    pub manual: bool,
}

impl Game {
    pub fn parse(id: &str) -> Option<Self> {
        Some(match id {
            "roam" => Self::Roam,
            "windows" => Self::Windows,
            "hop" | "jump" => Self::Hop,
            "climb" => Self::Climb,
            "hang" => Self::Hang,
            "peek" => Self::Peek,
            "taskbar" => Self::Taskbar,
            "sit" => Self::Sit,
            "chase" => Self::Chase,
            "look" => Self::Look,
            "quiet" => Self::Quiet,
            "push" => Self::Push,
            "pull" => Self::Pull,
            "prank" => Self::Prank,
            "stop" => Self::Stop,
            "reset" => Self::Reset,
            _ => return None,
        })
    }

    pub fn allowed(self, p: &PlayPrefs, manual: bool) -> bool {
        match self {
            Self::Push | Self::Pull => p.push,
            Self::Prank => p.prank,
            Self::Quiet | Self::Stop | Self::Reset => manual,
            _ if manual => true,
            Self::Roam | Self::Hop => p.roam,
            Self::Windows => p.windows,
            Self::Climb | Self::Hang => p.climb,
            Self::Peek => p.peek,
            Self::Taskbar => p.taskbar,
            Self::Chase => p.chase,
            Self::Look => p.look,
            Self::Sit => true,
        }
    }

    pub fn needs_window(self) -> bool {
        matches!(
            self,
            Self::Windows | Self::Peek | Self::Climb | Self::Push | Self::Pull
        )
    }

    fn unavailable(self) -> &'static str {
        match self {
            Self::Windows => "附近没有能站稳的窗沿～",
            Self::Climb | Self::Hang => "这里没有能爬的墙～",
            Self::Peek => "附近没有能躲的窗口～",
            Self::Taskbar => "等我站上任务栏再试试吧～",
            Self::Push => "附近没有能推的小窗口～",
            Self::Pull => "附近没有需要拉回来的窗口～",
            Self::Prank | Self::Chase => "把鼠标停在我附近吧～",
            Self::Look => "我还没有环顾动作～",
            _ => "这里施展不开啦～",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum After {
    Rest,
    Travel {
        follow_cursor: bool,
    },
    Climb {
        wall: f32,
        right: bool,
        win: Option<Window>,
    },
    Enter(Window),
    Sneak {
        win: Window,
        left: bool,
    },
    Push(Contact),
    Meet {
        mouse: Point,
        prank: bool,
    },
    Carry,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Walk {
    pub to: f32,
    pub then: After,
    stride: f32,
}

impl Walk {
    pub fn new(to: f32, then: After) -> Self {
        Self { to, then, stride: 1. }
    }

    pub fn travel(self) -> bool {
        matches!(self.then, After::Travel { .. })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Destination {
    Left,
    Right,
    Cursor,
    Ahead,
}

impl Playground {
    /// A routine owns its stride until arrival, including when normal
    /// autonomous wandering has been disabled. The caller supplies it once.
    pub fn travel(&mut self, target: &str, stride: f32) {
        let target = match target {
            "left_edge" => Destination::Left,
            "right_edge" => Destination::Right,
            "cursor" => Destination::Cursor,
            "ahead" => Destination::Ahead,
            _ => return,
        };
        self.cancel();
        self.request = None;
        let stride = if stride.is_finite() {
            stride.clamp(0.05, 6.)
        } else {
            1.
        };
        self.route = Some((target, stride));
    }

    pub(super) fn start_route(&mut self, target: Destination, stride: f32) {
        // A queued route starts after landing, when its new walking
        // surface and the pointer's position are both known.
        let Some((l, r)) = self.span() else {
            self.route = Some((target, stride));
            return;
        };
        let x = self.body.x;
        let to = match target {
            Destination::Left => l,
            Destination::Right => r,
            Destination::Cursor => self.cursor_stop(x).unwrap_or(x),
            Destination::Ahead => x + if self.left { -1. } else { 1. } * self.size.half * 6.,
        };
        self.walk = Some(Walk {
            to: to.clamp(l, r),
            then: After::Travel {
                follow_cursor: target == Destination::Cursor,
            },
            stride,
        });
    }

    fn cursor_stop(&self, x: f32) -> Option<f32> {
        let dx = self.pointer.at?.0 - x;
        Some(x + dx.signum() * (dx.abs() - self.size.half).max(0.))
    }

    pub(super) fn start(&mut self, r: Request, now: Instant) {
        if matches!(r.game, Game::Taskbar | Game::Hang) && matches!(self.ground, Some(Ground::Window(_))) {
            self.request = Some(r);
            self.launch((self.body.x, self.current_work().bottom), None);
            return;
        }
        if r.game == Game::Windows && !r.manual && matches!(self.ground, Some(Ground::Window(_))) {
            self.rest(now);
            return;
        }
        self.active = Some(r);
        if self.plan(r.game, true, now) {
            self.out.event = Some("played");
        } else {
            if r.manual {
                self.out.bubble = Some(r.game.unavailable());
            }
            self.rest(now);
        }
    }

    pub(super) fn choose(&mut self, now: Instant, p: &PlayPrefs) {
        let still = self
            .pointer
            .still
            .map_or(0., |t| now.saturating_duration_since(t).as_secs_f32());
        let rested = !self.pointer.greeted && still >= 3.;
        let options = [
            (Game::Roam, 38., p.roam),
            (Game::Windows, 20., p.roam && p.windows),
            (Game::Climb, 9., p.roam && p.climb),
            (Game::Peek, 9., p.roam && p.peek),
            (Game::Taskbar, 4., p.roam && p.taskbar),
            (Game::Sit, 5., p.roam && self.size.sit),
            (Game::Chase, 14., p.chase && rested),
            (Game::Prank, 5., p.prank && rested && still >= 6.),
            (Game::Push, 4., p.roam && p.push),
        ];
        let sum: f32 = options.iter().filter(|o| o.2).map(|o| o.1).sum();
        let mut roll = self.rng.unit() as f32 * sum;
        for (game, weight, enabled) in options {
            if !enabled {
                continue;
            }
            roll -= weight;
            if roll >= 0. {
                continue;
            }
            if !matches!(game, Game::Roam | Game::Sit) {
                self.active = Some(Request { game, manual: false });
            }
            if self.plan(game, false, now) {
                if self.active.is_some() {
                    self.out.event = Some("played");
                }
                return;
            }
            break;
        }
        self.rest(now);
    }

    fn plan(&mut self, game: Game, force: bool, now: Instant) -> bool {
        let Some((l, r)) = self.span() else {
            return false;
        };
        let x = self.body.x;
        match game {
            Game::Roam => {
                let Some(to) = roam::next_stroll(&mut self.rng, l, r, x)
                    .or_else(|| force.then_some(if x - l > r - x { l } else { r }))
                else {
                    return false;
                };
                self.walk = Some(Walk::new(to, After::Rest));
            }
            Game::Hop => self.launch(
                (
                    (x + if self.left { -1. } else { 1. } * self.size.width * 0.7).clamp(l, r),
                    self.body.y,
                ),
                None,
            ),
            Game::Windows => return self.hop_window(force),
            Game::Climb | Game::Hang => return self.choose_wall(l, r, game == Game::Hang, force),
            Game::Peek => return self.choose_peek(l, r, force),
            Game::Taskbar => {
                if !matches!(self.ground, Some(Ground::Floor(_))) {
                    return false;
                }
                self.peek_taskbar(now);
            }
            Game::Sit => {
                self.active = None;
                self.react("sit", now, 4500);
            }
            Game::Chase | Game::Prank => return self.meet(l, r, game == Game::Prank, force),
            Game::Push | Game::Pull => return self.choose_push(l, r, game == Game::Pull, force),
            Game::Look => {
                self.pointer.still = Some(now);
                self.active = None;
                if !self.size.look {
                    return false;
                }
                self.react("look", now, 4000);
            }
            _ => return false,
        }
        true
    }

    fn hop_window(&mut self, force: bool) -> bool {
        let (x, y) = self.pos();
        let s = self.size.scale;
        let current = self.ground;
        let mut options = Vec::new();
        for l in &self.scene.ledges {
            if Some(l.ground) == current || l.right - l.left < self.size.half * 2. {
                continue;
            }
            if matches!(l.ground, Ground::Floor(_)) && !matches!(current, Some(Ground::Window(_))) {
                continue;
            }
            let tx = x.clamp(l.left + self.size.half, l.right - self.size.half);
            let rise = y - l.y;
            if rise.abs() < 20. * s || !force && ((tx - x).abs() > 650. * s || rise > 420. * s) {
                continue;
            }
            let dist = (tx - x).hypot(rise);
            options.push((matches!(l.ground, Ground::Floor(_)), dist, (tx, l.y)));
        }
        if options.is_empty() {
            return false;
        }
        let i = if force {
            options.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
            0
        } else {
            (self.rng.unit() * options.len() as f64) as usize
        };
        self.launch(options[i].2, None);
        true
    }

    fn choose_wall(&mut self, l: f32, r: f32, hang: bool, force: bool) -> bool {
        let (x, y) = self.pos();
        let work = self.current_work();
        let mut walls = Vec::new();
        if !hang {
            for &win in &self.scene.windows {
                if win.maximized
                    || win.rect.bottom < y - 24. * self.size.scale
                    || win.rect.top >= y - self.size.body * 1.25
                {
                    continue;
                }
                for right in [true, false] {
                    let wall = win.edge(right);
                    let to = wall + if right { -self.size.half } else { self.size.half };
                    let seam = Rect {
                        left: wall - 1.,
                        right: wall + 1.,
                        top: win.rect.top,
                        bottom: y.min(win.rect.bottom),
                    };
                    if to >= l && to <= r && self.scene.exposed(win, seam) {
                        walls.push(Walk::new(
                            to,
                            After::Climb {
                                wall,
                                right,
                                win: Some(win),
                            },
                        ));
                    }
                }
            }
        }
        if matches!(self.ground, Some(Ground::Floor(_))) {
            for (wall, right, to) in [(work.left, false, l), (work.right, true, r)] {
                walls.push(Walk::new(
                    to,
                    After::Climb {
                        wall,
                        right,
                        win: None,
                    },
                ));
            }
        }
        walls.retain(|w| force || (w.to - x).abs() < 700. * self.size.scale);
        if walls.is_empty() {
            return false;
        }
        self.walk = if force {
            walls
                .into_iter()
                .min_by(|a, b| (a.to - x).abs().total_cmp(&(b.to - x).abs()))
        } else {
            Some(walls[(self.rng.unit() * walls.len() as f64) as usize])
        };
        true
    }

    pub(super) fn climb(
        &mut self,
        desktop: &mut impl Desktop,
        now: Instant,
        dt: f32,
        mut wall: f32,
        right: bool,
        mut window: Option<Window>,
    ) {
        if let Some(win) = window {
            let Some(rect) = desktop.frame(win) else {
                self.leave_window(win.id);
                return;
            };
            self.body.y += rect.top - win.rect.top;
            let win = Window { rect, ..win };
            wall = win.edge(right);
            window = Some(win);
            self.mode = Mode::Climbing { wall, right, window };
        }
        let d = if right { 1. } else { -1. };
        self.left = !right;
        self.body.x = wall - d * self.size.climb_x;
        self.body.y -= 70. * self.size.scale * dt * self.demo_speed();
        let work = self.current_work();
        if self.body.x < work.left || self.body.x > work.right || self.body.y > work.bottom {
            self.fall();
            return;
        }
        if let Some(win) = window
            && self.body.y <= win.rect.top
        {
            let step = wall + d * (self.size.half + 4.);
            if let Some(l) = self.scene.support(Ground::Window(win.id), step, win.rect.top) {
                self.body.x = step;
                self.land(l, now);
            } else {
                self.fall();
            }
            return;
        }
        if self.body.y - self.size.body <= work.top {
            self.body.y = work.top + self.size.grip;
            self.mode = Mode::Hanging {
                until: now + Duration::from_millis(3500 + (self.rng.unit() * 4000.) as u64),
            };
            self.out
                .pose(if self.size.hang { "hang" } else { "wave" }, !right);
        } else {
            self.out
                .pose(if self.size.climb { "climb" } else { "wave" }, !right);
            self.out.pace = 0.9 / self.demo_speed().sqrt();
        }
    }

    fn demo_speed(&self) -> f32 {
        if self.active.is_some_and(|r| r.manual) {
            2.5
        } else {
            1.
        }
    }

    fn meet(&mut self, l: f32, r: f32, prank: bool, force: bool) -> bool {
        let Some(mouse) = self.pointer.at else {
            return false;
        };
        let (x, y) = self.pos();
        let close = (mouse.0 - x).abs() < self.size.width * 0.7;
        let same_level = mouse.0 >= l
            && mouse.0 <= r
            && mouse.1 >= y - self.size.body * 1.4
            && mouse.1 <= y + 10. * self.size.scale;
        if (!force && close) || (!same_level && (!force || prank)) {
            return false;
        }
        let side = if mouse.0 > x { -1. } else { 1. };
        let to = (mouse.0 + side * (self.size.half + 12. * self.size.scale)).clamp(l, r);
        self.walk = Some(Walk::new(to, After::Meet { mouse, prank }));
        self.pointer.greeted = true;
        true
    }

    fn take_cursor(&mut self, mouse: Point, now: Instant) {
        let Some((l, r)) = self.span() else {
            self.rest(now);
            return;
        };
        if self.pointer.at != Some(mouse)
            || self
                .pointer
                .still
                .is_none_or(|t| now.saturating_duration_since(t) < Duration::from_millis(900))
        {
            self.rest(now);
            self.react("wave", now, 950);
            return;
        }
        let x = self.body.x;
        let dir = if x - l > r - x { -1. } else { 1. };
        let to = (x + dir * 175. * self.size.scale).clamp(l, r);
        self.pointer.carried = Some(mouse);
        self.walk = Some(Walk::new(to, After::Carry));
    }

    fn carry_cursor(&mut self, desktop: &mut impl Desktop, dx: f32, now: Instant) -> bool {
        let Some(from) = self.pointer.carried else {
            return false;
        };
        let w = self.current_work();
        let hand = self.body.y - self.size.body * 0.45;
        let dy = (hand - from.1).clamp(-dx.abs(), dx.abs());
        let to = ((from.0 + dx).round(), (from.1 + dy).round());
        if !w.contains(to.0, to.1) || !desktop.carry(from, to) {
            self.pointer.carried = None;
            return false;
        }
        self.pointer.carried = Some(to);
        self.pointer.still = Some(now);
        self.pointer.at = Some(to);
        self.pointer.greeted = true;
        true
    }

    pub(super) fn walk_step(&mut self, desktop: &mut impl Desktop, now: Instant, dt: f32, walk: Walk) {
        let Some((l, r)) = self.span() else {
            // A live window drag can precede the next monitor snapshot.
            if self.anchor.is_none() {
                self.rest(now);
            }
            return;
        };
        let x = self.body.x;
        let mut to = walk.to;
        let mut speed = roam::WALK_SPEED * self.size.scale * self.demo_speed();
        match walk.then {
            After::Travel { follow_cursor } => {
                if follow_cursor {
                    to = self.cursor_stop(x).unwrap_or(x);
                }
                speed = self.size.half * 2. * walk.stride / 0.8;
            }
            After::Meet { mouse, prank } => {
                if self.pointer.at != Some(mouse) && (prank || !self.active.is_some_and(|r| r.manual)) {
                    self.rest(now);
                    return;
                }
            }
            After::Carry => speed = roam::WALK_SPEED * self.size.scale * 1.6,
            After::Push(contact) if !self.contact_present(desktop, contact) => {
                self.rest(now);
                return;
            }
            _ => {}
        }
        to = to.clamp(l, r);
        let step = speed * dt;
        let dx = (to - x).clamp(-step, step);
        if dx != 0. {
            self.left = dx < 0.;
        }
        if matches!(walk.then, After::Carry) && !self.carry_cursor(desktop, dx, now) {
            self.rest(now);
            return;
        }
        self.body.x = x + dx;
        if (to - self.body.x).abs() <= 0.5 {
            self.walk = None;
            self.body.x = to;
            self.arrive(now, walk.then);
        } else {
            self.out.run(self.left);
            self.out.pace /= self.demo_speed().sqrt();
        }
    }

    fn arrive(&mut self, now: Instant, after: After) {
        match after {
            After::Rest | After::Travel { .. } => self.rest(now),
            After::Climb { wall, right, win } => {
                self.mode = Mode::Climbing {
                    wall,
                    right,
                    window: win,
                };
                self.ground = None;
                self.anchor = None;
            }
            After::Enter(win) => self.enter_window(win, now),
            After::Sneak { win, left } => self.enter_side(win, left, now),
            After::Push(touch) => self.start_push(touch, now),
            After::Meet { mouse, prank: true } => self.take_cursor(mouse, now),
            After::Meet { mouse, prank: false } => {
                self.left = mouse.0 < self.body.x;
                self.rest(now);
                self.react("wave", now, 1500);
            }
            After::Carry => {
                self.pointer.carried = None;
                self.rest(now);
                self.react("wave", now, 1000);
            }
        }
    }
}
