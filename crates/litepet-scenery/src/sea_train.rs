//! The sea and star lines share the same stations, passengers and timetable.
mod almanac;
mod climate;
mod figures;
mod galaxy;
mod hues;
mod journey;
mod koko;
mod life;
mod poster;
mod scene;
mod sky;
pub use sky::{PhotoLight, photo_light};
mod story;
mod studio;
#[cfg(test)]
mod tests;
mod weather;

use crate::{ambience::Rng, paint::Painter};
use almanac::{Air, Feast};
pub(crate) use climate::{Climate, Line};
use gpui::{Hsla, RenderImage, Rgba, Window};
use hues::Hue;
use journey::{Journey, Stage};
use life::{Firework, Fluff, Gull, Islet, Plane, Rider, Ripple, Wear};
use sky::{Color, Mood};
use std::sync::Arc;
use story::{Story, hash};
use studio::{Light, Set, Studio};

type Point = (f32, f32);
const METRE: f32 = 30.;
const STEP: f32 = 1500.;
const RAINBOW: f32 = 26.;

fn rgba([r, g, b]: Color, a: f32) -> Hsla {
    Rgba {
        r,
        g,
        b,
        a: a.clamp(0., 1.),
    }
    .into()
}

/// Where things stand this frame.
#[derive(Clone, Copy)]
struct Place {
    /// The middle of the platform she waits on, and how wide the part of
    /// the picture around it is that everything is composed in.
    x: f32,
    stage: f32,
    /// The water under the platform's edge, and under the rails.
    foot: f32,
    rail: f32,
    horizon: f32,
    f: f32,
    left: f32,
    right: f32,
}

pub(crate) struct Sim {
    dark: bool,
    starlit: bool,
    heavens: galaxy::Heavens,
    rng: Rng,
    dt: f32,
    t: f32,
    size: Point,
    pub(crate) panel_right: Option<f32>,
    studio: Studio,
    set: Option<Set>,
    cover: Option<Arc<RenderImage>>,
    asked: Option<(Air, f32)>,
    graded: Option<(Hue, f32)>,
    story: Story,
    reached: usize,
    departure: f32,
    odo: f32,
    journey: Option<Journey>,
    haze: f32,
    climate: Climate,
    minute: i64,
    goal: Air,
    air: Air,
    snow: f32,
    feast: Option<Feast>,
    moon: f32,
    flash: f32,
    mood: Mood,
    cleared: f32,
    riders: Vec<Rider>,
    passing: Vec<Islet>,
    next_islet: f32,
    gulls: Vec<Gull>,
    next_gull: f32,
    fireworks: Vec<Firework>,
    planes: Vec<Plane>,
    ripples: Vec<Ripple>,
    fluffs: Vec<Fluff>,
    greeted: f32,
    landed: f32,
    alone: f32,
    signal: f32,
    pointer: Option<Point>,
    tab_bottom: f32,
}

impl Sim {
    pub(crate) fn new(size: Point, line: Line, climate: Climate) -> Self {
        let now = chrono::Utc::now().timestamp();
        let air = climate.apply(Air::at(Some(now)));
        let starlit = line == Line::Stars;
        Self {
            dark: starlit || air.is_dark(),
            starlit,
            heavens: galaxy::Heavens::default(),
            rng: Rng::seeded(),
            dt: 0.,
            t: 0.,
            size,
            panel_right: None,
            studio: Studio::new(starlit),
            set: None,
            cover: Some(poster::image(line)),
            asked: None,
            graded: None,
            story: Story::new(starlit),
            reached: 0,
            departure: 4.5,
            odo: 0.,
            journey: None,
            haze: 1.,
            climate,
            minute: now / 60,
            goal: air,
            air,
            snow: air.snow(),
            feast: Air::feast(Some(now)),
            moon: Air::moon(Some(now)),
            flash: 0.,
            mood: if starlit {
                Mood::starlit(&air)
            } else {
                Mood::at(&air)
            },
            cleared: RAINBOW,
            riders: Vec::new(),
            passing: Vec::new(),
            next_islet: 500.,
            gulls: Vec::new(),
            next_gull: 6.,
            fireworks: Vec::new(),
            planes: Vec::new(),
            ripples: Vec::new(),
            fluffs: Vec::new(),
            greeted: 9.,
            landed: 9.,
            alone: 0.,
            signal: 0.,
            pointer: None,
            tab_bottom: 0.,
        }
    }

    pub(crate) fn tick(
        &mut self,
        size: Point,
        elapsed: f32,
        climate: Climate,
        animated: bool,
        busy: bool,
        pointer: Option<Point>,
    ) {
        self.size = size;
        let now = chrono::Utc::now().timestamp();
        if self.minute != now / 60 || climate != self.climate {
            self.climate = climate;
            self.minute = now / 60;
            self.goal = climate.apply(Air::at(Some(now)));
            self.feast = Air::feast(Some(now));
            self.moon = Air::moon(Some(now));
        }
        self.dt = if animated { elapsed.clamp(0., 0.12) } else { 0. };
        self.t += self.dt;
        self.change_light(animated);
        if animated {
            self.greeted += self.dt;
            self.landed += self.dt;
            self.alone += self.dt;
            self.travel(busy);
            self.live(pointer);
        } else {
            self.pointer = None;
        }
    }

    /// Finish the pending lighting pass before testing for further changes.
    /// A new forecast can arrive while a static preview is still developing.
    pub(crate) fn collect(&mut self, window: &mut Window) {
        self.collect_images(|im| {
            let _ = window.drop_image(im);
        });
    }
    pub(crate) fn collect_images(&mut self, mut drop_old: impl FnMut(Arc<RenderImage>)) {
        while let Some(next) = self.studio.take() {
            if let Some(cover) = self.cover.take() {
                drop_old(cover);
                self.haze = 0.13;
            }
            if let Some(old) = self.set.replace(next) {
                for image in old.into_images() {
                    drop_old(image);
                }
            }
        }
    }

    pub(crate) fn frame(&mut self, window: &mut Painter, animated: bool) {
        if let Some(cover) = &self.cover {
            poster::show(cover, self.size, window);
            return;
        }
        if self.set.is_some() {
            self.haze = if animated {
                (self.haze - self.dt * 2.5).max(0.)
            } else {
                0.
            };
        }
        self.paint_back(window);
        if self.haze < 0.02 {
            self.paint_fluffs(window);
        }
    }

    pub(crate) fn pending(&self) -> bool {
        self.studio.busy
    }
    pub(crate) fn into_images(self) -> impl Iterator<Item = Arc<RenderImage>> {
        self.set.into_iter().flat_map(Set::into_images).chain(self.cover)
    }
    fn dozing(&self) -> bool {
        self.alone > 75.
    }
    /// How far off a station is out of sight.
    fn span(&self) -> f32 {
        self.size.0 + 900.
    }

    fn natural_scale(&self) -> f32 {
        ((self.size.1 - 106. - self.tab_bottom) / 775.).clamp(0.55, 1.45)
    }

    fn place(&self) -> Place {
        let right = self.size.0;
        let left = 0.;
        let stage = ((right - left) * 0.54)
            .max(520.)
            .min((right - left).max(260.) * 0.86);
        let scale = self.natural_scale();
        let (x, f, foot) = if let Some(panel) = self.panel_right {
            let (x, f) = self.home_station((1. - panel) * right, scale);
            let bottom = if self.starlit { 116. } else { 56. };
            (x, f, self.size.1 - bottom * scale)
        } else {
            let foot = self.size.1 - 106.;
            let foot = if self.starlit { foot - 74. * scale } else { foot };
            (right - stage * 0.5, scale, foot)
        };
        let (float, rail, horizon) = if self.starlit {
            ((self.t * 0.55).sin() * 2.2 * f, 45., 196.)
        } else {
            (0., 36., 218.)
        };
        Place {
            x,
            stage,
            foot: foot + float,
            rail: foot - rail * f,
            horizon: foot - horizon * scale,
            f,
            left,
            right,
        }
    }

    /// How far a station stands from the middle of the view.
    fn offset(&self, station: usize, f: f32) -> f32 {
        let step = if self.panel_right.is_some() {
            // Keep neighbouring stops off the exposed strip. A trip that has
            // already started braking retains its distance after a resize.
            self.journey
                .as_ref()
                .filter(|j| j.gap > 0.)
                .map_or_else(|| self.span(), |j| self.span().min(j.gap))
        } else {
            STEP * f
        };
        match &self.journey {
            Some(journey) => journey.offset(station, step),
            _ => (station as f32 - self.reached as f32) * step,
        }
    }

    fn travel(&mut self, busy: bool) {
        if self.journey.is_none() && (self.t >= self.departure || (busy && self.landed > 2.)) {
            self.reached = self.story.depart();
            self.journey = Some(Journey::new(self.reached));
            self.alone = 0.;
            self.next_islet = 360.;
            self.riders = self.story.turns[self.reached]
                .works
                .iter()
                .enumerate()
                .map(|(i, &thing)| Rider {
                    thing,
                    born: self.t + 1.5 + i as f32 * 0.55,
                })
                .collect();
        }
        let mut moved = 0.;
        if let Some(mut train) = self.journey.take() {
            let riding = train.stage == Stage::Riding;
            if riding && train.t >= 6.5 && !busy {
                self.story.running = false;
            }
            let red = riding && busy && train.t > 12.;
            self.signal += (if red { 1. } else { 0. } - self.signal) * (1. - (-self.dt * 3.).exp());
            if red {
                train.speed *= (-self.dt * 2.4).exp();
                moved = train.speed * self.dt;
                train.gone += moved;
                train.gap = train.gap.max(train.gone + self.span());
            } else {
                moved = train.tick(self.dt, self.span(), self.natural_scale(), !self.story.running);
            }
            if train.stage == Stage::Over {
                self.reached = train.from + 1;
                self.riders.clear();
                self.departure = self.t + 9. + self.rng.next() * 6.;
                self.complete();
            } else {
                self.journey = Some(train);
            }
        }
        self.odo += moved;
        self.passing
            .iter_mut()
            .for_each(|islet| islet.x -= moved * islet.near);
        self.passing
            .retain(|islet| islet.x > -500. && islet.x < self.size.0 * 2.);
        self.next_islet -= moved;
        let riding = self
            .journey
            .as_ref()
            .is_some_and(|journey| journey.stage == Stage::Riding);
        if riding && self.next_islet <= 0. && self.story.running {
            let seed = hash(self.odo.to_bits().into());
            let latest = self.riders.last().filter(|rider| self.t - rider.born < 4.);
            let (which, near) = match latest {
                Some(rider) => (rider.thing.islet(seed), 0.62),
                // Now and then a planet out there, or a jellyfish.
                None if self.starlit && seed % 3 == 0 => (6 + (seed / 3 % 2) as usize, 0.52),
                None => {
                    // Not the same one twice running.
                    let last = self.passing.last().map_or(9, |islet| islet.which);
                    let which = (seed % 5) as usize;
                    (
                        if which == last { (which + 1) % 5 } else { which },
                        0.3 + self.rng.next() * 0.2,
                    )
                }
            };
            self.passing.push(Islet {
                which,
                x: self.size.0 + 60.,
                near,
            });
            self.next_islet = 900. + self.rng.next() * 900.;
        }
    }

    fn complete(&mut self) {
        self.landed = 0.;
        if self.starlit {
            self.rejoice();
        } else if self.mood.stars > 0.4 {
            let place = self.place();
            for index in 0..4 {
                let x = place.x + self.rng.spread(place.stage * 0.8);
                let y = self.tab_bottom + (0.12 + self.rng.next() * 0.3) * (place.horizon - self.tab_bottom);
                self.fireworks
                    .push(Firework::new((x, y), index as f32 * -0.45, self.rng.next()));
            }
        } else {
            self.gulls
                .extend((0..6).map(|index| Gull::new(index, self.size.0, self.tab_bottom, &mut self.rng)));
        }
    }

    fn change_light(&mut self, animated: bool) {
        let goal = self.goal;
        if self.starlit && (goal.hour - self.air.hour).abs() > 12. {
            self.air.hour += 24. * (goal.hour - self.air.hour).signum();
        }
        let most = self.dt * 5.;
        let ease = |rate: f32| 1. - (-self.dt * rate).exp();
        let rained = self.air.weather.rain;
        self.air.hour += ((goal.hour - self.air.hour) * ease(2.)).clamp(-most, most);
        self.air.season = self.air.season.towards(goal.season, ease(2.));
        self.air.weather = self.air.weather.towards(goal.weather, ease(1.3));
        let settled = (goal.hour - self.air.hour).abs() < 0.02 && self.air.season.apart(goal.season) < 0.02;
        if self.haze >= 1. || !animated {
            self.air = goal;
        } else if settled {
            (self.air.hour, self.air.season) = (goal.hour, goal.season);
        }
        self.cleared += self.dt;
        if rained > 0.4 && self.air.weather.rain <= 0.4 && self.haze < 1. {
            self.cleared = 0.;
        }
        self.dark = self.starlit || self.air.is_dark();
        self.snow = self.air.snow();
        self.flash = self.lightning();
        self.mood = if self.starlit {
            Mood::starlit(&self.air)
        } else {
            Mood::at(&self.air)
        };
        let hue = Hue::at(&self.air);
        let stale = if self.starlit {
            let least = if settled && self.air.weather == goal.weather {
                0.012
            } else {
                0.05
            };
            self.graded.is_none_or(|(last, moon)| {
                hue.apart(&last) > least || (self.moon_shown() - moon).abs() > 0.004
            })
        } else {
            self.asked.is_none_or(|(air, snow)| {
                let least = if settled && self.air.weather == goal.weather {
                    0.03
                } else {
                    0.1
                };
                (air.hour - self.air.hour).abs() > least
                    || (air.weather.gloom() - self.air.weather.gloom()).abs() > least * 0.7
                    || (air.weather.pale() - self.air.weather.pale()).abs() > least
                    || air.season.apart(self.air.season) > least
                    || (snow - self.snow).abs() > least
            })
        };
        if stale && !self.studio.busy {
            self.asked = Some((self.air, self.snow));
            self.graded = Some((hue, self.moon_shown()));
            self.studio.ask(Light {
                mood: self.mood,
                season: self.air.season,
                snow: self.snow,
                hue,
                moon: self.moon_shown(),
            });
        }
    }

    /// What the puffs have on.
    fn wear(&self) -> Option<Wear> {
        let season = self.air.season;
        if self.feast == Some(Feast::Christmas) {
            return Some(Wear::Santa);
        }
        [
            (season.winter, Wear::Knit),
            (season.spring, Wear::Flower),
            (season.autumn, Wear::Leaf),
            (season.summer * (1. - self.mood.stars), Wear::Straw),
        ]
        .into_iter()
        .find(|(much, _)| *much > 0.6)
        .map(|(_, wear)| wear)
    }
}
