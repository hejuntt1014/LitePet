//! Stations, passengers, and a bounded record of the line's recent stops.
/// Souvenirs carried by the passengers on the roof.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Thing {
    Book,
    Pencil,
    Bolt,
    Letter,
    Star,
    Balloon,
}

impl Thing {
    /// The islet that goes with it: a lighthouse to look out from, a house
    /// being built, a windmill turning, an observatory, the great tree.
    pub fn islet(self, seed: u64) -> usize {
        match self {
            Self::Book => 0,
            Self::Bolt => 1,
            Self::Pencil => 2,
            Self::Star => 3,
            Self::Letter => 4,
            Self::Balloon => (seed % 5) as usize,
        }
    }
}

pub(crate) fn hash(mut n: u64) -> u64 {
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    n ^ (n >> 31)
}

pub(super) struct Turn {
    pub seed: u64,
    pub works: Vec<Thing>,
}

pub(super) struct Story {
    pub key: u64,
    pub title: &'static str,
    pub turns: Vec<Turn>,
    pub base: u64,
    pub running: bool,
}

impl Story {
    pub fn new(starlit: bool) -> Self {
        let title = if starlit { "星夜电车" } else { "海上电车" };
        Self {
            key: if starlit { 42 } else { 89 },
            title,
            turns: Vec::new(),
            base: 0,
            running: false,
        }
    }

    /// Discard distant stations in groups. The station in view and its seed
    /// are retained across the rollover, including its original number.
    pub fn depart(&mut self) -> usize {
        if self.turns.len() >= 48 {
            self.turns.drain(..32);
            self.base += 32;
        }
        let from = self.turns.len();
        let seed = hash(self.key + self.base + from as u64);
        let bags = [
            Thing::Star,
            Thing::Book,
            Thing::Pencil,
            Thing::Bolt,
            Thing::Letter,
            Thing::Balloon,
        ];
        let count = 2 + (seed as usize % 4);
        let works = (0..count)
            .map(|i| bags[(i + (seed >> 4) as usize) % bags.len()])
            .collect();
        self.turns.push(Turn { seed, works });
        self.running = true;
        from
    }
}
