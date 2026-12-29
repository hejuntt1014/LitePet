//! Coming, boarding, cruising, braking and departing at the next station.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    Coming,
    Boarding,
    Riding,
    Alighting,
    Leaving,
    Over,
}

pub(crate) struct Journey {
    /// The station left behind, counted from the first.
    pub from: usize,
    pub stage: Stage,
    /// Seconds into the stage.
    pub t: f32,
    /// Pixels travelled, and how far off the next station is from the last.
    pub gone: f32,
    pub gap: f32,
    pub speed: f32,
}

pub(crate) const COMING: f32 = 1.8;
pub(crate) const BOARDING: f32 = 1.05;
pub(crate) const ALIGHTING: f32 = 1.2;
pub(crate) const LEAVING: f32 = 2.6;

impl Journey {
    pub fn new(from: usize) -> Self {
        Self {
            from,
            stage: Stage::Coming,
            t: 0.,
            gone: 0.,
            gap: 0.,
            speed: 0.,
        }
    }

    /// Moves on; says how far the world went by. `span` is how far off a
    /// station is out of sight, `f` the scale of the scene.
    pub fn tick(&mut self, dt: f32, span: f32, f: f32, arrived: bool) -> f32 {
        self.t += dt;
        let next = |journey: &mut Self, stage| {
            journey.stage = stage;
            journey.t = 0.;
        };
        match self.stage {
            Stage::Coming if self.t > COMING => next(self, Stage::Boarding),
            Stage::Boarding if self.t > BOARDING => next(self, Stage::Riding),
            Stage::Alighting if self.t > ALIGHTING => next(self, Stage::Leaving),
            Stage::Leaving if self.t > LEAVING => next(self, Stage::Over),
            Stage::Riding => {
                if !arrived || self.gap == 0. {
                    self.gap = self.gap.max(self.gone + span);
                }
                let left = self.gap - self.gone;
                let (cruise, brake) = if arrived {
                    (880. * f, 420. * f)
                } else {
                    (380. * f, 200. * f)
                };
                let goal = cruise.min((2. * brake * left).sqrt()).max(8.);
                self.speed = (self.speed + 300. * f * dt).min(goal);
                let step = (self.speed * dt).min(left);
                self.gone += step;
                if left - step < 0.6 {
                    self.gone = self.gap;
                    self.speed = 0.;
                    next(self, Stage::Alighting);
                }
                return step;
            }
            _ => {}
        }
        0.
    }

    /// How far a station stands from where the tram stops.
    pub fn offset(&self, station: usize, step: f32) -> f32 {
        if station <= self.from {
            (station as f32 - self.from as f32) * step - self.gone
        } else {
            (station - self.from - 1) as f32 * step + self.gap.max(step) - self.gone
        }
    }
}
