//! The two schools in Lite's deep-sea ambience. Keep the simulation in
//! virtual scene coordinates so a thumbnail and a full window move alike.
use super::{
    Bounds,
    art::geometry,
    brush::{disc, shape, stroke},
    weather::noise,
};
use gpui::hsla;
use litepet_scenery::canvas::Canvas as Window;
use std::f32::consts::TAU;

type Point = (f32, f32);

struct Fish {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    size: f32,
    phase: f32,
    near: bool,
    shade: f32,
}

#[derive(Default)]
pub(super) struct School {
    viewport: Point,
    fish: Vec<Fish>,
    forces: Vec<Point>,
    step: u32,
}

impl School {
    fn resize(&mut self, width: f32, height: f32) {
        if self.viewport == (width, height) {
            return;
        }
        self.viewport = (width, height);
        let area = width * height / 1_000_000.;
        let near = (18. * area).clamp(10., 30.) as u32;
        let far = (12. * area).clamp(6., 20.) as u32;
        self.fish.clear();
        for i in 0..near + far {
            let k = i * 9;
            let angle = noise(k) * TAU;
            let near = i < near;
            self.fish.push(Fish {
                x: width * (0.3 + noise(k + 1) * 0.4),
                y: height * (0.25 + noise(k + 2) * 0.4),
                vx: angle.cos(),
                vy: angle.sin() * 0.4,
                size: if near {
                    11. + noise(k + 3) * 5.
                } else {
                    6. + noise(k + 3) * 3.
                },
                phase: noise(k + 4) * TAU,
                near,
                shade: noise(k + 5),
            });
        }
        self.forces.resize(self.fish.len(), (0., 0.));
    }

    fn advance(&mut self, dt: f32, pointer: Option<Point>) {
        let (width, height) = self.viewport;
        let mut remaining = dt * 60.;
        while remaining > 0. {
            let k = remaining.min(1.);
            remaining -= k;
            self.step = self.step.wrapping_add(1);
            for (i, force) in self.forces.iter_mut().enumerate() {
                let seed = self.step.wrapping_mul(101).wrapping_add(i as u32 * 2);
                *force = self.fish[i].force(&self.fish, pointer, width, height, seed);
            }
            for (fish, &(fx, fy)) in self.fish.iter_mut().zip(&self.forces) {
                fish.vx += fx * k;
                fish.vy += fy * k;
                fish.vy *= 0.985f32.powf(k);
                let speed = fish.vx.hypot(fish.vy).max(0.01);
                let pace = if fish.near { 1. } else { 0.6 };
                fish.vx *= speed.clamp(0.7, 2.2) / speed;
                fish.vy *= speed.clamp(0.7, 2.2) / speed;
                fish.x += fish.vx * k * pace;
                fish.y += fish.vy * k * pace;
                fish.phase += (0.15 + speed * 0.08) * k;
            }
        }
    }

    pub(super) fn paint(
        &mut self,
        window: &mut Window,
        bounds: Bounds,
        f: f32,
        dt: f32,
        pointer: Option<Point>,
    ) {
        let (x, y, w, h) = geometry(bounds);
        self.resize(w / f, h / f);
        self.advance(dt, pointer.map(|(x, y)| (x / f, y / f)));
        for fish in &self.fish {
            fish.draw(window, x, y, f);
        }
    }
}

impl Fish {
    fn force(&self, school: &[Fish], pointer: Option<Point>, width: f32, height: f32, seed: u32) -> Point {
        let (mut sx, mut sy, mut ax, mut ay, mut cx, mut cy, mut seen) = (0., 0., 0., 0., 0., 0., 0.);
        let room = if self.near { 18. } else { 11. };
        for b in school {
            if self.near != b.near || std::ptr::eq(self, b) {
                continue;
            }
            let (dx, dy) = (b.x - self.x, b.y - self.y);
            let distance = dx.hypot(dy);
            if distance < room && distance > 0.01 {
                sx -= dx / distance * (room - distance) / room;
                sy -= dy / distance * (room - distance) / room;
            }
            if distance < 80. {
                ax += b.vx;
                ay += b.vy;
                cx += b.x;
                cy += b.y;
                seen += 1.;
            }
        }
        let mut fx = sx * 0.1 + (noise(seed) - 0.5) * 0.1;
        let mut fy = sy * 0.1 + (noise(seed.wrapping_add(1)) - 0.5) * 0.1;
        if seen > 0. {
            fx += (ax / seen - self.vx) * 0.03 + (cx / seen - self.x) * 0.0006;
            fy += (ay / seen - self.vy) * 0.03 + (cy / seen - self.y) * 0.0006;
        }
        let margin = 70f32.min(width * 0.25).min(height * 0.25);
        if self.x < margin {
            fx += 0.05;
        } else if self.x > width - margin {
            fx -= 0.05;
        }
        if self.y < margin * 0.6 {
            fy += 0.05;
        } else if self.y > height - margin * 1.6 {
            fy -= 0.05;
        }
        if let Some((x, y)) = pointer.filter(|_| self.near) {
            let (dx, dy) = (self.x - x, self.y - y);
            let d = dx.hypot(dy).max(1.);
            if d < 140. {
                let push = 0.3 * (1. - d / 140.);
                fx += dx / d * push;
                fy += dy / d * push;
            }
        }
        (fx, fy)
    }

    fn draw(&self, window: &mut Window, x: f32, y: f32, f: f32) {
        let length = self.size * f;
        let half = length * 0.22;
        let (sin, cos) = self.vy.atan2(self.vx).sin_cos();
        let wag = self.phase.sin() * half * 0.8;
        let place = |(lx, ly): (f32, f32)| {
            (
                x + self.x * f + lx * cos - ly * sin,
                y + self.y * f + lx * sin + ly * cos,
            )
        };
        let outline = [
            (0.5, 0.),
            (0.32, -0.8),
            (0.05, -1.),
            (-0.25, -0.6),
            (-0.4, -0.18),
            (-0.64, -0.8),
            (-0.55, 0.),
            (-0.64, 0.8),
            (-0.4, 0.18),
            (-0.25, 0.55),
            (0.05, 0.9),
            (0.32, 0.7),
        ]
        .map(|(u, v)| place((u * length, v * half + if u < -0.38 { wag } else { 0. })));
        let body = if self.near {
            hsla(0.48 + self.shade * 0.08, 0.59, 0.69, 0.58)
        } else {
            hsla(0.54, 0.4, 0.55, 0.42)
        };
        shape(window, &outline, body);
        if self.near {
            let (ex, ey) = place((length * 0.32, -half * 0.25));
            disc(window, ex, ey, 0.9 * f, hsla(0.6, 0.5, 0.12, 0.9));
            let shine = [
                place((length * 0.3, -half * 0.05)),
                place((-length * 0.3, -half * 0.05)),
            ];
            stroke(window, &shine, 0.8 * f, hsla(0.5, 0.7, 0.92, 0.55));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_pointer_scatters_only_near_fish_and_pause_stops_motion() {
        let mut school = School::default();
        school.resize(900., 600.);
        let mut control = School::default();
        control.resize(900., 600.);
        let first = &school.fish[0];
        let position = (first.x, first.y);
        let pointer = Some((first.x + 10., first.y));
        school.advance(0., pointer);
        assert_eq!(position, (school.fish[0].x, school.fish[0].y));
        school.advance(0.1, pointer);
        control.advance(0.1, None);
        assert!(school.fish[0].x < control.fish[0].x);
        for (a, b) in school.fish.iter().zip(&control.fish).filter(|(a, _)| !a.near) {
            assert_eq!((a.x, a.y), (b.x, b.y));
        }
    }
}
