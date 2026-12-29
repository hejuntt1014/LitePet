//! 小可酱: waits on the platform, waves, walks to the tram, looks out of its
//! window. What she has on goes by the season, what she does by the weather,
//! the hour and whoever is about.

use crate::paint::Painter;

use super::{
    METRE, Place, Point, Sim,
    almanac::Season,
    journey::{ALIGHTING, BOARDING, COMING, Stage},
    scene::salt,
    sky::{hex, mix},
    studio::Set,
};
use crate::ambience::brush::{Bounds, rect, strokes};

fn zeds(window: &mut Painter, (x, y): Point, t: f32, color: [f32; 3]) {
    for index in 0..3 {
        let u = (t * 0.28 + index as f32 / 3.).fract();
        let r = 2.2 + 2.8 * u;
        let at = (x + u * 15. + (u * 5.).sin() * 2.5, y - u * 24.);
        let line = [
            (at.0 - r, at.1 - r),
            (at.0 + r, at.1 - r),
            (at.0 - r, at.1 + r),
            (at.0 + r, at.1 + r),
        ];
        strokes(
            window,
            [&line[..]],
            1.4,
            super::rgba(color, 0.9 * (u * std::f32::consts::PI).sin()),
        );
    }
}

/// The cells of her sheet, and how large they are shown.
const CELL: (f32, f32) = (232., 292.);
const SCALE: f32 = 0.38;
pub(super) const HALF_WIDTH: f32 = CELL.0 * SCALE * 0.5;
/// From the soles up to the edge she sits on, in cell pixels.
const LEGS: f32 = 79.;

type Pose = (usize, usize);
const SITTING: Pose = (0, 0);
const GAZING: Pose = (0, 1);
const GLAD: Pose = (0, 2);
const DOZING: Pose = (0, 3);
const LOOKOUT: Pose = (1, 0);
const UMBRELLA: Pose = (1, 1);
const STARTLED: Pose = (1, 2);
const AT_WINDOW: Pose = (1, 3);
const WAVING: [Pose; 2] = [(2, 0), (2, 1)];
/// Walking to the left, and to the right.
const WALKING: [[Pose; 2]; 2] = [[(2, 2), (2, 3)], [(3, 0), (3, 1)]];
const BLINK: Pose = (3, 2);
const BLINK_UNDER_UMBRELLA: Pose = (3, 3);

/// Which of her four outfits it is the weather for.
pub(super) fn outfit(season: Season) -> usize {
    let shares = [season.spring, season.summer, season.autumn, season.winter];
    (0..4)
        .max_by(|a, b| shares[*a].total_cmp(&shares[*b]))
        .unwrap_or_default()
}

impl Sim {
    /// Where she sits, or would.
    pub(super) fn girl_at(&self, place: &Place) -> Point {
        let station = match &self.journey {
            Some(journey) => match journey.stage {
                Stage::Coming | Stage::Boarding => journey.from,
                _ => journey.from + 1,
            },
            _ => self.reached,
        };
        let m = METRE * place.f;
        let yard = self.yard(station);
        (
            place.x + self.offset(station, place.f) + (yard.seat - yard.middle) * m,
            place.foot - 1.2 * m,
        )
    }

    /// Waving, to and fro.
    fn wave(&self) -> Pose {
        WAVING[(self.t * 5.) as usize % 2]
    }

    /// What she does with nothing going on.
    fn pastime(&self) -> Pose {
        let blinks = self.t % 4.3 > 4.15 || self.t % 11. > 10.86;
        let weather = self.air.weather;
        match () {
            () if self.thunder().is_some_and(|since| since < 1.5) => STARTLED,
            () if weather.rain > 0.3 => {
                if blinks {
                    BLINK_UNDER_UMBRELLA
                } else {
                    UMBRELLA
                }
            }
            () if self.landed < 4. => GLAD,
            () if !self.fireworks.is_empty() => GAZING,
            () if self.sleepy() => DOZING,
            () if blinks => BLINK,
            // Now and then something in the sky takes her eye.
            () if salt((self.t / 5.) as usize, 141)
                < if weather.snow > 0.3 || self.mood.stars > 0.6 {
                    0.42
                } else {
                    0.2
                } =>
            {
                GAZING
            }
            () => SITTING,
        }
    }

    fn sleepy(&self) -> bool {
        self.dozing() || (self.air.hour > 23.5 && self.alone > 12.)
    }

    pub(super) fn paint_girl(&self, place: &Place, set: &Set, window: &mut Painter) {
        let (x, y) = self.girl_at(place);
        let m = METRE * place.f;
        let door = (
            place.x + if self.starlit { -3.46 } else { 4.92 - 5.2 } * m,
            y - 0.95 * m,
        );
        let standing = (x, y - if self.starlit { 0.12 } else { 0.35 } * m);
        let walk = |to_right: bool, u: f32| {
            let hop = (u * 5. * std::f32::consts::PI).sin().abs() * 3. * place.f;
            (WALKING[usize::from(to_right)][(u * 5.) as usize % 2], hop)
        };
        let (at, pose) = match self.journey.as_ref() {
            Some(journey) => match journey.stage {
                Stage::Coming if journey.t < COMING * 0.5 => (None, LOOKOUT),
                Stage::Coming => (Some(standing), self.wave()),
                Stage::Boarding => {
                    let u = journey.t / (BOARDING * 0.72);
                    if u > 1. {
                        return;
                    }
                    let (pose, hop) = walk(door.0 > standing.0, u);
                    (
                        Some((mix(standing.0, door.0, u), mix(standing.1, door.1, u) - hop)),
                        pose,
                    )
                }
                Stage::Riding | Stage::Over => return,
                Stage::Alighting => {
                    let u = (journey.t / ALIGHTING - 0.2) / 0.8;
                    if u < 0. {
                        return;
                    }
                    let (pose, hop) = walk(door.0 < standing.0, u);
                    (
                        Some((mix(door.0, standing.0, u), mix(door.1, standing.1, u) - hop)),
                        pose,
                    )
                }
                Stage::Leaving if journey.t < 2. => (Some(standing), self.wave()),
                Stage::Leaving => (None, GLAD),
            },
            None if self.greeted < 2. => {
                let hop = (self.greeted * 7.5).sin().abs() * 9. * (1. - self.greeted / 2.) * place.f;
                (Some((standing.0, standing.1 - hop)), self.wave())
            }
            None => (None, self.pastime()),
        };
        // Sitting, the seat is what stays put; she breathes a little.
        let k = SCALE * place.f;
        let feet = at.unwrap_or((x, y + LEGS * k));
        let breath = if at.is_none() {
            1. + 0.007 * (self.t * if pose == DOZING { 1.3 } else { 2. }).sin()
        } else {
            1.
        };
        let everywhere = rect(0., 0., self.size.0, self.size.1);
        self.pose(set, feet, pose, (k, k * breath), LEGS, everywhere, window);
        if pose == DOZING {
            zeds(
                window,
                (x + 20. * place.f, y - 62. * place.f),
                self.t,
                if self.dark { hex(0xdfe6ff) } else { hex(0x5f8fb4) },
            );
        }
    }

    /// Her at the tram's window, `sill` in the middle of its lower edge.
    pub(super) fn paint_passenger(&self, sill: Point, pane: Bounds, set: &Set, window: &mut Painter) {
        let k = 0.235 * self.place().f;
        let sway = (self.t * 2.1).sin() * 0.7;
        self.pose(
            set,
            (sill.0 + sway, sill.1 + 7. * k),
            AT_WINDOW,
            (k, k),
            0.,
            pane,
            window,
        );
    }

    /// One cell of her sheet with its soles at `feet`, seen through `pane`;
    /// it stretches from `fixed` cell pixels above them.
    #[allow(clippy::too_many_arguments)]
    fn pose(
        &self,
        set: &Set,
        feet: Point,
        (row, column): Pose,
        (kx, ky): (f32, f32),
        fixed: f32,
        pane: Bounds,
        window: &mut Painter,
    ) {
        let Some(sheet) = set.girl() else { return };
        let ground = feet.1 + fixed * (ky - kx);
        let (left, top) = (
            feet.0 - (column as f32 + 0.5) * CELL.0 * kx,
            ground - ((row as f32 + 1.) * CELL.1 - 4.) * ky,
        );
        let cell = rect(
            left + column as f32 * CELL.0 * kx + 0.5,
            top + row as f32 * CELL.1 * ky + 0.5,
            CELL.0 * kx - 1.,
            CELL.1 * ky - 1.,
        );
        let clip = cell.intersect(&pane);
        let image = sheet.image(sheet.size.0 * kx * window.scale_factor()).clone();
        window.draw_image(clip, rect(left, top, sheet.size.0 * kx, sheet.size.1 * ky), image);
    }

    /// Seconds since the last lightning, while there is a storm.
    fn thunder(&self) -> Option<f32> {
        (self.air.weather.storm > 0.3)
            .then(|| self.since_struck())
            .filter(|since| *since > 0.12)
    }
}
