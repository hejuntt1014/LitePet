//! Per-member bodies use the same ledges, gravity and screen coordinates as
//! the owner. Return feet offsets so the host can keep small layered windows.
use super::{
    Household, Member, Stage as Age,
    care::{Activity, Kind},
};
use image::{Rgba, RgbaImage};
use litepet_core::world::{self, Body, Ground, Ledge, Rect};
use std::{collections::HashMap, path::Path};

pub struct Frame {
    pub id: String,
    pub image: RgbaImage,
    pub dx: f32,
    pub dy: f32,
    pub width: f32,
}

#[derive(Clone, Default, Debug)]
pub(super) struct Stage {
    scene: Scene,
    actors: HashMap<String, Actor>,
    directives: HashMap<String, Direct>,
    last_width: f32,
}

#[derive(Clone, Default, Debug)]
struct Scene {
    ledges: Vec<Ledge>,
    bounds: Rect,
    owner: Body,
    ground: Option<Ground>,
}

#[derive(Clone, Default, Debug)]
struct Actor {
    body: Body,
    ground: Option<Ground>,
    anchor: Option<f32>,
    aiming: Option<Ground>,
    positioned: bool,
    dragged: bool,
    left: bool,
    walking: bool,
    stride: f32,
    pat: Option<(u64, bool)>,
    approach_until: u64,
}

#[derive(Clone, Debug)]
struct Direct {
    dx: f32,
    dy: f32,
    left: bool,
    elapsed: u64,
    pose: String,
}

struct Place {
    x: f32,
    y: f32,
    width: f32,
    ground: Option<Ground>,
}

impl Stage {
    pub fn remove(&mut self, id: &str) {
        self.actors.remove(id);
        self.directives.remove(id);
    }

    pub fn pat(&mut self, id: &str, now: u64, friendly: bool) {
        self.actors.entry(id.into()).or_default().pat = Some((now, friendly));
    }
}

impl Member {
    fn size(&self, width: f32) -> f32 {
        width * if self.stage == Age::Adult { 0.47 } else { 0.34 }
    }

    fn shyness(&self) -> u32 {
        self.wish
            .as_ref()
            .map_or(3, |w| w.temperament.warm_after())
            .saturating_sub(self.trust_owner)
    }
}

impl Scene {
    fn valid(&self) -> bool {
        self.bounds.width() > 0. && self.bounds.height() > 0.
    }

    fn station(&self, f: &Member, lane: usize, width: f32, paired: bool, playing: bool) -> Place {
        let side = f.size(width);
        let shy = if paired || !self.valid() {
            0.
        } else {
            f.shyness() as f32 * 0.08
        };
        let gap = width * 0.315 + side * (0.38 + shy + if playing { 0.8 } else { 0. }) + 3.;
        let step = width * 0.51;
        let owner = self.owner;
        let ledge = self
            .ledges
            .iter()
            .find(|l| Some(l.ground) == self.ground && owner.x >= l.left && owner.x < l.right);
        let (left, right, y) = if let Some(l) = ledge {
            (l.left, l.right, l.y)
        } else if self.valid() {
            (self.bounds.left, self.bounds.right, owner.y)
        } else {
            (-1e8, 1e8, owner.y)
        };
        let lo = left + 0.40 * side;
        let hi = (right - 0.40 * side).max(lo);
        let count = |distance: f32| {
            if distance < gap {
                0
            } else {
                1 + ((distance - gap) / step) as usize
            }
        };
        let (r, l) = (count(hi - owner.x), count(owner.x - lo));
        let both = r.min(l);
        let (sign, slot) = if lane < 2 * both {
            (if lane.is_multiple_of(2) { 1. } else { -1. }, lane / 2)
        } else {
            (
                if r > l || (r == l && hi - owner.x >= owner.x - lo) {
                    1.
                } else {
                    -1.
                },
                lane - both,
            )
        };
        Place {
            x: (owner.x + sign * (gap + slot as f32 * step)).clamp(lo, hi),
            y,
            width: side,
            ground: self.ground,
        }
    }
}

impl Actor {
    fn place(&mut self, target: &Place, scene: &Scene) {
        self.positioned = true;
        self.body = Body {
            x: target.x,
            y: target.y,
            ..Default::default()
        };
        self.ground = target.ground;
        self.aiming = None;
        self.anchor = None;
        self.left = self.body.x > scene.owner.x;
    }

    fn ledge(&self, scene: &Scene) -> Option<Ledge> {
        scene
            .ledges
            .iter()
            .filter(|l| Some(l.ground) == self.ground)
            .min_by(|a, b| {
                let distance = |l: &Ledge| (self.body.x - self.body.x.clamp(l.left, l.right)).abs();
                distance(a).total_cmp(&distance(b))
            })
            .copied()
    }

    fn walk(&mut self, goal: f32, dt: f32, speed: f32) {
        let distance = goal - self.body.x;
        let dx = (distance * (1. - (-7. * dt).exp())).clamp(-dt * speed, dt * speed);
        if distance.abs() > 0.55 {
            self.body.x += dx;
            self.stride += dx.abs();
            self.left = distance < 0.;
            self.walking = true;
        }
    }

    fn step(&mut self, scene: &Scene, target: &Place, dt: f32, paired: bool) {
        if self.dragged {
            return;
        }
        let side = target.width;
        let speed = if paired { side * 5.8 } else { side * 2.2 };
        self.walking = false;
        if !self.positioned || !scene.valid() || self.body.y > scene.bounds.bottom + side {
            self.place(target, scene);
            return;
        }
        let gravity = world::GRAVITY;
        if let Some(ledge) = self.ledge(scene) {
            if matches!(ledge.ground, Ground::Window(_)) {
                let prev = self.anchor.replace(ledge.left).unwrap_or(ledge.left);
                self.body.x += ledge.left - prev;
            }
            self.body.y = ledge.y;
            let toward = target.y - self.body.y;
            if self.body.x < ledge.left || self.body.x > ledge.right {
                self.ground = None;
            } else if target.ground.is_some()
                && target.ground != self.ground
                && (paired
                    || (toward < 0.
                        && toward.abs() < 1.5 * side
                        && (target.x - self.body.x).abs() < 3. * side))
            {
                if self.aiming == target.ground || (toward > 0. && (target.x - self.body.x).abs() < side) {
                    self.place(target, scene);
                } else {
                    (self.body.vx, self.body.vy, _) = world::hop(
                        (self.body.x, self.body.y),
                        (target.x, target.y),
                        gravity,
                        side * 0.45,
                    );
                    self.ground = None;
                    self.aiming = target.ground;
                }
            } else {
                let lo = ledge.left + side * 0.38;
                let hi = (ledge.right - side * 0.38).max(lo);
                let goal = target.x.clamp(lo, hi);
                self.walk(goal, dt, speed);
                if paired || !self.walking {
                    self.left = self.body.x > scene.owner.x;
                }
                if self.ground == target.ground {
                    self.aiming = None;
                }
            }
        } else {
            self.ground = None;
            if let Some(hit) = world::fall(
                &mut self.body,
                dt,
                gravity,
                &scene.ledges,
                scene.bounds,
                side * 0.33,
            ) && self.body.vy == 0.
            {
                self.anchor = None;
                self.ground = Some(hit.ledge.ground);
            }
        }
    }
}

struct Visual<'a> {
    dx: f32,
    dy: f32,
    left: bool,
    pose: &'a str,
    index: u32,
    prop: Option<Frame>,
}

fn prop(f: &Member, ball: bool, x: f32, y: f32, size: f32) -> Frame {
    let label = if ball { "ball" } else { "treat" };
    let mut im = RgbaImage::new(48, 48);
    for (u, v, p) in im.enumerate_pixels_mut() {
        let xf = u as f32 - 23.5;
        let yf = v as f32 - 23.5;
        let r = xf.hypot(yf);
        if r > 21.5 {
            continue;
        }
        let color = if r > 18.5 {
            if ball { [172, 64, 111] } else { [166, 85, 42] }
        } else if (xf + 7.).hypot(yf + 8.) < 4.5 {
            [255, 240, 225]
        } else if ball {
            if (yf + xf.sin() * 2. + xf * 0.55).abs() < 3. {
                [255, 217, 227]
            } else if yf < 9. {
                [240, 125, 164]
            } else {
                [220, 81, 130]
            }
        } else if (xf - 6.).hypot(yf + 4.) < 3. || (xf + 1.).hypot(yf - 9.) < 3. {
            [139, 74, 41]
        } else {
            [250, 185, 97]
        };
        *p = Rgba([color[0], color[1], color[2], ((21.5 - r).min(1.) * 255.) as u8]);
    }
    Frame {
        id: format!("{label}-{}", f.id),
        image: im,
        dx: x,
        dy: y,
        width: size,
    }
}

impl<'a> Visual<'a> {
    fn action(&mut self, f: &Member, c: &'a Activity, now: u64, width: f32, side: f32) {
        let t = c.progress(now);
        let reach = (4. * t.min(1. - t)).min(1.);
        let sign = if self.dx < 0. { -1. } else { 1. };
        let paw = sign * width * 0.285;
        let near = self.dx - sign * side * 0.34;
        self.left = sign > 0.;
        self.index = (c.elapsed(now) / 210) as u32;
        self.pose = "idle";
        match &c.kind {
            Kind::Play => {
                if let Some(pass) = c.pass(&f.id, now) {
                    self.pose = "move";
                    let radius = (side * 0.115).clamp(7., 25.);
                    let x = paw + (near - paw) * pass;
                    let h = width * 0.28 * (1. - pass).powi(3) + side * 0.20 * pass.powi(4);
                    self.prop = Some(prop(f, true, x, self.dy * pass - h, 2. * radius));
                    if pass > 0.60
                        && let Some(l) = f.lessons.get("paw")
                    {
                        self.pose = "paw";
                        self.index = (((pass - 0.60) / 0.40) * (l.frames / 2) as f32).round() as u32;
                    }
                }
            }
            Kind::Feed | Kind::Share => {
                if t > 0.40 {
                    self.pose = "eat";
                }
                if t < 0.60 {
                    let p = (t / 0.45).min(1.);
                    let y = (self.dy - side * 0.25) * p - width * 0.27 * (1. - p);
                    self.prop = Some(prop(
                        f,
                        false,
                        paw + (near - paw) * p,
                        y,
                        (side * 0.20).clamp(14., 34.),
                    ));
                }
            }
            Kind::Rest => self.pose = "rest",
            Kind::Nuzzle => self.dx -= sign * side * reach * (0.27 + 0.06 * (12. * t).sin()),
            Kind::Hug => {
                let s = (t.min(1. - t) / 0.20).min(1.);
                let u = s * s * (3. - 2. * s);
                self.dx += u * (sign * side * 0.18 - self.dx);
                self.dy += u * (-width * 0.345 + side * 0.36 - self.dy) - 4. * s * (1. - s) * side * 0.38;
            }
            Kind::Welcome | Kind::Call => {
                self.pose = "move";
                self.dx += sign * width * 0.56 * (1. - (t * 3.).min(1.)).powi(2);
                self.dy -= side * 0.35 * (t * std::f32::consts::PI * 3.).sin().abs() * (1. - t);
            }
            Kind::Trick(name, _) => self.pose = name,
        }
    }
}

impl Household {
    pub fn scene(&mut self, ledges: &[Ledge], bounds: Rect, owner: Body, ground: Option<Ground>) {
        let scene = &mut self.live.actors.scene;
        scene.ledges.clear();
        scene.ledges.extend_from_slice(ledges);
        scene.bounds = bounds;
        scene.owner = owner;
        scene.ground = ground;
    }

    pub fn size(&self, id: &str, width: f32) -> Option<f32> {
        self.member(id)
            .ok()
            .filter(|m| m.outside())
            .map(|m| m.size(width))
    }

    pub fn home(&self, id: &str, width: f32) -> Option<[f32; 2]> {
        let lane = self.visible().iter().position(|s| s == id)?;
        let scene = &self.live.actors.scene;
        let p = scene.station(self.member(id).ok()?, lane, width, true, false);
        Some([p.x - scene.owner.x, p.y - scene.owner.y])
    }

    pub fn meet(&mut self, id: &str, width: f32) -> bool {
        let Some([dx, dy]) = self.home(id, width) else {
            return false;
        };
        let side = self.size(id, width).unwrap_or(width * 0.34);
        let owner = self.live.actors.scene.owner;
        let actor = self.live.actors.actors.entry(id.into()).or_default();
        actor.approach_until = self.live.now.saturating_add(450);
        actor.positioned
            && !actor.dragged
            && (actor.body.x - owner.x - dx).hypot(actor.body.y - owner.y - dy) <= side * 0.08 + 1.
    }

    pub fn direct(&mut self, id: &str, pose: &str, dx: f32, dy: f32, facing_left: bool, elapsed_ms: u64) {
        if dx.is_finite() && dy.is_finite() && self.member(id).is_ok_and(Member::outside) {
            self.live
                .actors
                .actors
                .entry(id.into())
                .or_default()
                .approach_until = self.live.now.saturating_add(450);
            self.live.actors.directives.insert(
                id.into(),
                Direct {
                    dx,
                    dy,
                    left: facing_left,
                    elapsed: elapsed_ms,
                    pose: pose.into(),
                },
            );
        }
    }

    pub fn drag(&mut self, id: &str, x: f32, y: f32, down: bool) {
        let Ok(f) = self.member(id) else { return };
        if !f.outside() || !x.is_finite() || !y.is_finite() {
            return;
        }
        let width = self.live.actors.last_width;
        let owner = self.live.actors.scene.owner;
        let catch = !down
            && f.shyness() == 0
            && (x - owner.x).abs() < 0.30 * width
            && (y - owner.y + 0.30 * width).abs() < f.size(width);
        let actor = self.live.actors.actors.entry(id.into()).or_default();
        actor.body = Body {
            x,
            y,
            ..Default::default()
        };
        actor.positioned = true;
        actor.dragged = down;
        actor.ground = None;
        actor.aiming = None;
        if down {
            if self
                .live
                .playing
                .as_ref()
                .is_some_and(|a| a.ids.iter().any(|i| i == id))
            {
                self.live.playing = None;
            }
            self.live.actors.directives.remove(id);
        }
        if catch {
            let _ = self.care(id, "hug");
        }
    }

    pub fn frames(
        &mut self,
        dir: &Path,
        time_ms: u64,
        owner_width: f32,
        moving: bool,
        asleep: bool,
    ) -> Vec<Frame> {
        let elapsed = self
            .live
            .last_clock
            .replace(time_ms)
            .map_or(0, |last| time_ms.saturating_sub(last));
        self.live.now = self.live.now.saturating_add(elapsed.min(60000));
        let now = self.live.now;
        let dt = (elapsed as f32 / 1000.).min(0.05);
        self.dispatch();
        let ids = self.visible();
        let mut frames = Vec::with_capacity(ids.len() + 1);
        let stage = &mut self.live.actors;
        stage.last_width = owner_width;
        let scene = &stage.scene;
        for (lane, id) in ids.into_iter().enumerate() {
            let Some(f) = self.members.iter().find(|m| m.id == id) else {
                continue;
            };
            let active = self
                .live
                .playing
                .as_ref()
                .filter(|a| a.counted && a.ids.contains(&id));
            let actor = stage.actors.entry(id.clone()).or_default();
            let paired = active.is_some() || actor.approach_until > now;
            let target = scene.station(
                f,
                lane,
                owner_width,
                paired,
                active.is_some_and(|c| c.kind == Kind::Play),
            );
            actor.step(scene, &target, dt, paired);
            let side = target.width;
            let walk = actor.walking || (moving && !scene.valid());
            let mut v = Visual {
                dx: actor.body.x - scene.owner.x,
                dy: actor.body.y - scene.owner.y,
                left: actor.left,
                pose: if asleep {
                    "rest"
                } else if walk {
                    "move"
                } else {
                    "idle"
                },
                index: if walk && scene.valid() {
                    ((actor.stride / (side * 0.7)).fract() * 6.) as u32
                } else {
                    (now / 180) as u32 + lane as u32
                },
                prop: None,
            };
            if actor.dragged {
                v.pose = "idle";
            } else if let Some(d) = stage.directives.get(&id) {
                v.dx = d.dx;
                v.dy = d.dy;
                v.left = d.left;
                v.pose = &d.pose;
                v.index = (d.elapsed / 160) as u32;
            } else if let Some(c) = active {
                v.action(f, c, now, owner_width, side);
            } else if let Some((at, friendly)) = actor.pat {
                let t = now.saturating_sub(at) as f32 / 1100.;
                if t < 1. {
                    let d = (std::f32::consts::PI * t).sin();
                    v.dx += v.dx.signum() * side * d * if friendly { -0.20 } else { 0.22 };
                    v.dy -= side * d * if friendly { 0.3 } else { 0.08 };
                    v.pose = "idle";
                } else {
                    actor.pat = None;
                }
            }
            if let Some(image) = self.live.artwork.frame(dir, f, v.pose, v.index, v.left) {
                frames.push(Frame {
                    id,
                    image,
                    dx: v.dx,
                    dy: v.dy,
                    width: side,
                });
                if let Some(prop) = v.prop {
                    frames.push(prop)
                }
            }
        }
        stage.directives.clear();
        frames
    }
}
