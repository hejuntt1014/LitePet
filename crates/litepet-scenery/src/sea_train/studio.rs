//! The studio relights the theme's pictures for the hour, on a thread of its
//! own. Clouds are kept as what reaches them of a high sun, a low sun and the
//! open sky; everything else as it looks at noon, over what shines at night.
//! Leaves and grass turn with the season here, and snow settles. The pictures
//! of the Milky Way are painted by night already and only change their hue.

use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicBool, AtomicUsize, Ordering},
    mpsc,
};

use gpui::RenderImage;
use image::{Frame, ImageFormat, RgbaImage};

use super::{
    almanac::Season,
    hues::Hue,
    koko::outfit,
    sky::{Color, Mood, blend, hex, mix, ramp, smooth},
    story::hash,
};

macro_rules! art {
    ($name:literal) => {
        include_bytes!(concat!("../../../../assets/train/sea/", $name, ".webp"))
    };
    ("star-train", $name:literal) => {
        include_bytes!(concat!("../../../../assets/train/star/", $name, ".webp"))
    };
    ("passenger", $name:literal) => {
        include_bytes!(concat!("../../assets/", $name, ".webp"))
    };
}

#[derive(Clone, Copy)]
enum Kind {
    /// Fades into the haze from this far down.
    Cloud(f32),
    /// With what shines at night in its lower half, at so many pixels to the
    /// metre; mirrored in the sea or not.
    Prop(f32, bool),
    /// One of her outfits, lit softly so that she can always be seen.
    Girl(usize),
    /// Painted by night, at so many pixels to the metre; how far the hour
    /// turns its colours.
    Night(f32, f32),
    /// The full moon, to be shown in its phase.
    Moon,
}

/// The pictures of one of the two lines, and where to find among them what
/// both have.
struct Shelf {
    art: &'static [(&'static [u8], Kind)],
    station: usize,
    islet: usize,
    islets: usize,
    thing: usize,
    train: usize,
    puff: usize,
    girl: usize,
}

const SEA: Shelf = Shelf {
    art: &ART,
    station: 7,
    islet: 10,
    islets: 5,
    thing: 15,
    train: 21,
    puff: 24,
    girl: 25,
};
const STARS: Shelf = Shelf {
    art: &STARLIT,
    station: 13,
    islet: 16,
    islets: 6,
    thing: 22,
    train: 28,
    puff: 29,
    girl: 30,
};

/// What only the line along the Milky Way has, in the order of its shelf.
#[derive(Clone, Copy)]
pub(crate) enum Night {
    Sky,
    Sea,
    Bank,
    Whale,
    Moon,
    Sleeper,
    Signal,
    Planet,
    Comet,
    Crane,
    Lantern,
    Sleigh,
    Jelly,
}

const STARLIT: [(&[u8], Kind); 31] = [
    (art!("star-train", "sky"), Kind::Night(1., 1.)),
    (art!("star-train", "sea"), Kind::Night(1., 1.)),
    (art!("star-train", "bank"), Kind::Night(1., 1.)),
    (art!("star-train", "whale"), Kind::Night(1., 0.6)),
    (art!("star-train", "moon"), Kind::Moon),
    (art!("star-train", "sleeper"), Kind::Night(1., 0.7)),
    (art!("star-train", "signal"), Kind::Night(1., 0.4)),
    (art!("star-train", "planet"), Kind::Night(1., 0.3)),
    (art!("star-train", "comet"), Kind::Night(1., 0.7)),
    (art!("star-train", "crane"), Kind::Night(1., 0.5)),
    (art!("star-train", "lantern"), Kind::Night(1., 0.2)),
    (art!("star-train", "sleigh"), Kind::Night(1., 0.2)),
    (art!("star-train", "jelly"), Kind::Night(1., 0.6)),
    (art!("star-train", "station0"), Kind::Night(83.2, 0.55)),
    (art!("star-train", "station1"), Kind::Night(83.2, 0.55)),
    (art!("star-train", "station2"), Kind::Night(83.2, 0.55)),
    (art!("star-train", "isle0"), Kind::Night(50., 0.6)),
    (art!("star-train", "isle1"), Kind::Night(50., 0.6)),
    (art!("star-train", "isle2"), Kind::Night(50., 0.6)),
    (art!("star-train", "isle3"), Kind::Night(50., 0.6)),
    (art!("star-train", "isle4"), Kind::Night(50., 0.6)),
    (art!("star-train", "isle5"), Kind::Night(50., 0.6)),
    (art!("passenger", "thing0"), Kind::Prop(82.5, false)),
    (art!("passenger", "thing1"), Kind::Prop(82.5, false)),
    (art!("passenger", "thing2"), Kind::Prop(82.5, false)),
    (art!("passenger", "thing3"), Kind::Prop(82.5, false)),
    (art!("passenger", "thing4"), Kind::Prop(82.5, false)),
    (art!("passenger", "thing5"), Kind::Prop(82.5, false)),
    (art!("star-train", "tram"), Kind::Night(82., 0.35)),
    (art!("star-train", "star"), Kind::Night(108., 0.)),
    (art!("star-train", "koko-night"), Kind::Night(1., 0.12)),
];

const ART: [(&[u8], Kind); 29] = [
    (art!("tower0"), Kind::Cloud(0.8)),
    (art!("tower1"), Kind::Cloud(0.8)),
    (art!("bank0"), Kind::Cloud(0.42)),
    (art!("bank1"), Kind::Cloud(0.42)),
    (art!("puffy0"), Kind::Cloud(1.)),
    (art!("puffy1"), Kind::Cloud(1.)),
    (art!("puffy2"), Kind::Cloud(1.)),
    (art!("station0"), Kind::Prop(60., true)),
    (art!("station1"), Kind::Prop(60., true)),
    (art!("station2"), Kind::Prop(60., true)),
    (art!("islet0"), Kind::Prop(60., true)),
    (art!("islet1"), Kind::Prop(60., true)),
    (art!("islet2"), Kind::Prop(60., true)),
    (art!("islet3"), Kind::Prop(60., true)),
    (art!("islet4"), Kind::Prop(60., true)),
    (art!("passenger", "thing0"), Kind::Prop(82.5, false)),
    (art!("passenger", "thing1"), Kind::Prop(82.5, false)),
    (art!("passenger", "thing2"), Kind::Prop(82.5, false)),
    (art!("passenger", "thing3"), Kind::Prop(82.5, false)),
    (art!("passenger", "thing4"), Kind::Prop(82.5, false)),
    (art!("passenger", "thing5"), Kind::Prop(82.5, false)),
    (art!("train"), Kind::Prop(60., true)),
    (art!("pole"), Kind::Prop(60., true)),
    (art!("track"), Kind::Prop(60., false)),
    (art!("puff"), Kind::Prop(82.5, false)),
    (art!("koko-spring"), Kind::Girl(0)),
    (art!("koko-summer"), Kind::Girl(1)),
    (art!("koko-autumn"), Kind::Girl(2)),
    (art!("koko-winter"), Kind::Girl(3)),
];

/// A picture in the present light.
pub(crate) struct Piece {
    /// Each half the size of the one before, for where it is drawn small.
    images: Vec<Arc<RenderImage>>,
    /// Upside down, as the water shows it.
    pub mirror: Option<Arc<RenderImage>>,
    /// Metres for things, pixels for clouds and the girl.
    pub size: (f32, f32),
}

impl Piece {
    fn new(w: usize, h: usize, bgra: Vec<u8>, mirror: Option<Arc<RenderImage>>, size: (f32, f32)) -> Self {
        let mut images = Vec::new();
        let mut level = (w, h, bgra);
        while level.0.max(level.1) > 60 {
            let next = halved(&level.2, level.0, level.1);
            images.push(picture(level.0, level.1, level.2));
            level = next;
        }
        images.push(picture(level.0, level.1, level.2));
        Self { images, mirror, size }
    }

    /// The picture to draw `wide` pixels of the screen across.
    pub fn image(&self, wide: f32) -> &Arc<RenderImage> {
        let enough = |image: &&Arc<RenderImage>| f32::from(i32::from(image.size(0).width) as u16) >= wide;
        self.images.iter().rev().find(enough).unwrap_or(&self.images[0])
    }
}

pub(crate) struct Set {
    /// The glow of the milky way, on nights that have one.
    pub river: Option<Piece>,
    pieces: Vec<Piece>,
    shelf: &'static Shelf,
}

/// What the pictures are to be lit and coloured by.
#[derive(Clone, Copy)]
pub(crate) struct Light {
    pub mood: Mood,
    pub season: Season,
    /// How thick the snow lies.
    pub snow: f32,
    pub hue: Hue,
    /// Where the moon is in its month.
    pub moon: f32,
}

impl Set {
    /// Whether these are the pictures of the line along the Milky Way.
    pub fn starry(&self) -> bool {
        self.shelf.islets == STARS.islets
    }
    pub fn night(&self, which: Night) -> &Piece {
        &self.pieces[which as usize]
    }
    pub fn tower(&self, which: usize) -> &Piece {
        &self.pieces[which % 2]
    }
    pub fn bank(&self, which: usize) -> &Piece {
        &self.pieces[2 + which % 2]
    }
    pub fn puffy(&self, which: usize) -> &Piece {
        &self.pieces[4 + which % 3]
    }
    pub fn station(&self, which: usize) -> &Piece {
        &self.pieces[self.shelf.station + which % 3]
    }
    pub fn islet(&self, which: usize) -> &Piece {
        &self.pieces[self.shelf.islet + which % self.shelf.islets]
    }
    pub fn thing(&self, which: usize) -> &Piece {
        &self.pieces[self.shelf.thing + which % 6]
    }
    pub fn train(&self) -> &Piece {
        &self.pieces[self.shelf.train]
    }
    pub fn pole(&self) -> &Piece {
        &self.pieces[22]
    }
    pub fn track(&self) -> &Piece {
        &self.pieces[23]
    }
    pub fn puff(&self) -> &Piece {
        &self.pieces[self.shelf.puff]
    }
    /// Her, in what she has on today.
    pub fn girl(&self) -> Option<&Piece> {
        self.pieces.get(self.shelf.girl)
    }
    pub fn into_images(self) -> impl Iterator<Item = Arc<RenderImage>> {
        self.pieces
            .into_iter()
            .chain(self.river)
            .flat_map(|piece| piece.images.into_iter().chain(piece.mirror))
    }
}

pub(crate) struct Studio {
    asks: mpsc::Sender<Light>,
    done: mpsc::Receiver<Set>,
    cancelled: Arc<AtomicBool>,
    pub busy: bool,
}

impl Drop for Studio {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

impl Studio {
    pub fn new(starlit: bool) -> Self {
        let shelf: &Shelf = if starlit { &STARS } else { &SEA };
        let (asks, inbox) = mpsc::channel::<Light>();
        let (out, done) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = cancelled.clone();
        let run = move || {
            // During weather changes, adjacent lighting passes share the
            // decoded source. The steady animation only needs its final
            // textures, not a second full-size copy of every image.
            let mut sources = vec![OnceLock::new(); shelf.art.len()];
            let mut next = inbox.recv().ok();
            while let Some(light) = next {
                let set = relight(shelf, &sources, &light, &stop);
                if stop.load(Ordering::Acquire) || out.send(set).is_err() {
                    break;
                }
                next = match inbox.recv_timeout(std::time::Duration::from_secs(2)) {
                    Ok(light) => Some(light),
                    Err(mpsc::RecvTimeoutError::Disconnected) => None,
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        for slot in &mut sources {
                            slot.take();
                        }
                        inbox.recv().ok()
                    }
                };
            }
        };
        if let Err(error) = std::thread::Builder::new().name("sea-train".into()).spawn(run) {
            eprintln!("sea-train: {error}");
        }
        Self {
            asks,
            done,
            cancelled,
            busy: false,
        }
    }

    pub fn ask(&mut self, light: Light) {
        self.busy = self.asks.send(light).is_ok();
    }

    pub fn take(&mut self) -> Option<Set> {
        match self.done.try_recv() {
            Ok(set) => {
                self.busy = false;
                Some(set)
            }
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.busy = false;
                None
            }
        }
    }
}

fn relight(shelf: &'static Shelf, sources: &[OnceLock<RgbaImage>], light: &Light, stop: &AtomicBool) -> Set {
    let next = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism()
        .map_or(2, |n| n.get() / 2)
        .clamp(1, 4);
    let mut pieces: Vec<(usize, Piece)> = std::thread::scope(|scope| {
        let work = || {
            let mut mine = Vec::new();
            loop {
                if stop.load(Ordering::Acquire) {
                    break mine;
                }
                let index = next.fetch_add(1, Ordering::Relaxed);
                let Some(source) = sources.get(index) else {
                    break mine;
                };
                if matches!(shelf.art[index].1, Kind::Girl(which) if which != outfit(light.season)) {
                    continue;
                }
                let image = source.get_or_init(|| {
                    image::load_from_memory_with_format(shelf.art[index].0, ImageFormat::WebP)
                        .expect("bundled train artwork")
                        .into_rgba8()
                });
                mine.push((index, develop(image, shelf.art[index].1, light)));
            }
        };
        let hands: Vec<_> = (0..workers).map(|_| scope.spawn(work)).collect();
        hands
            .into_iter()
            .flat_map(|hand| hand.join().expect("a picture relit"))
            .collect()
    });
    pieces.sort_by_key(|(index, _)| *index);
    let shown = if shelf.islets == SEA.islets {
        smooth(0.6, 1., light.mood.stars) * mix(0.5, 1., light.season.summer)
    } else {
        0.
    };
    Set {
        shelf,
        river: (shown > 0.02).then(|| river(shown)),
        pieces: pieces.into_iter().map(|(_, piece)| piece).collect(),
    }
}

/// Around what there is to see, the clear pixels take on its colour: drawn
/// between two pixels, black ones would leave a dark outline.
fn spread(w: usize, bgra: &mut [u8]) {
    let clear = |p: &[u8]| p == [0; 4];
    let line = w * 4;
    for step in [4, line] {
        for at in (0..bgra.len().saturating_sub(step)).step_by(4) {
            let next = at + step;
            if step == 4 && next % line == 0 {
                continue;
            }
            let (one, other) = (clear(&bgra[at..at + 4]), clear(&bgra[next..next + 4]));
            let (from, to) = match (one, other) {
                (true, false) if bgra[next + 3] > 0 => (next, at),
                (false, true) if bgra[at + 3] > 0 => (at, next),
                _ => continue,
            };
            bgra.copy_within(from..from + 3, to);
        }
    }
}

/// Half as large.
fn halved(bgra: &[u8], w: usize, h: usize) -> (usize, usize, Vec<u8>) {
    let (half, tall) = (w.div_ceil(2), h.div_ceil(2));
    let mut out = Vec::with_capacity(half * tall * 4);
    for row in 0..tall {
        let lines = [row * 2, (row * 2 + 1).min(h - 1)];
        for column in 0..half {
            let across = [column * 2, (column * 2 + 1).min(w - 1)];
            let mut sum = [0u32; 4];
            for (y, x) in lines.into_iter().flat_map(|y| across.map(|x| (y, x))) {
                let p = &bgra[(y * w + x) * 4..][..4];
                let a = u32::from(p[3]);
                (0..3).for_each(|i| sum[i] += u32::from(p[i]) * a);
                sum[3] += a;
            }
            let part = |i: usize| ((sum[i] + sum[3] / 2) / sum[3].max(1)) as u8;
            out.extend_from_slice(&[part(0), part(1), part(2), ((sum[3] + 2) / 4) as u8]);
        }
    }
    (half, tall, out)
}

pub(super) fn picture(w: usize, h: usize, mut bgra: Vec<u8>) -> Arc<RenderImage> {
    spread(w, &mut bgra);
    let image = RgbaImage::from_raw(w as u32, h as u32, bgra).expect("the buffer matches the picture's size");
    Arc::new(RenderImage::new([Frame::new(image)]))
}

pub(super) fn put(out: &mut Vec<u8>, c: Color, alpha: u8) {
    let byte = |v: f32| (v.clamp(0., 1.) * 255. + 0.5) as u8;
    out.extend_from_slice(&[byte(c[2]), byte(c[1]), byte(c[0]), alpha]);
}

/// A cloud in the light of the hour, fading into the haze from `haze` down.
pub(super) fn clouded(source: &RgbaImage, haze: f32, mood: &Mood) -> Vec<u8> {
    let (w, full, raw) = (source.width() as usize, source.height() as usize, source.as_raw());
    let table = |f: &dyn Fn(f32) -> f32| -> [f32; 256] { std::array::from_fn(|v| f(v as f32 / 255.)) };
    let high = table(&|v| ((v - 0.1) / 0.72).clamp(0., 1.).powf(0.85) * mood.by_high);
    let low = table(&|v| ((v - 0.05) / 0.62).clamp(0., 1.).powf(0.9) * mood.by_low);
    let stops = [(0., mood.shade[0]), (0.5, mood.shade[1]), (1., mood.shade[2])];
    let base: [Color; 256] = std::array::from_fn(|v| ramp(&stops, (v as f32 / 255. * 1.15).min(1.)));
    let horizon = mood.horizon();
    let mut out = Vec::with_capacity(raw.len());
    for (y, line) in raw.chunks_exact(w * 4).enumerate() {
        let fade = ((y as f32 / full as f32 - haze) / (1.001 - haze))
            .clamp(0., 1.)
            .powf(1.5)
            * 0.8;
        for p in line.chunks_exact(4) {
            if p[3] == 0 {
                out.extend_from_slice(&[0; 4]);
                continue;
            }
            let c = blend(base[usize::from(p[2])], mood.high, high[usize::from(p[0])]);
            let c = blend(c, mood.low, low[usize::from(p[1])]);
            put(&mut out, blend(c, horizon, fade), p[3]);
        }
    }
    out
}

fn develop(source: &RgbaImage, kind: Kind, light: &Light) -> Piece {
    let mood = &light.mood;
    let (w, full) = (source.width() as usize, source.height() as usize);
    let raw = source.as_raw();
    match kind {
        Kind::Cloud(haze) => {
            let out = clouded(source, haze, mood);
            let mirror = (haze < 1.).then(|| reflect(&out, w, full, mood, 0.9));
            Piece::new(w, full, out, mirror, (w as f32, full as f32))
        }
        Kind::Prop(scale, mirrored) => {
            let h = full / 2;
            // Puffs and what they carry stay as they are.
            let out_of_doors = scale == 60.;
            let mut out = Vec::with_capacity(w * h * 4);
            let (day, lamps) = raw.split_at(w * h * 4);
            // How deep under open sky each column has got.
            let mut under = vec![0f32; w];
            for (index, (p, lamp)) in day.chunks_exact(4).zip(lamps.chunks_exact(4)).enumerate() {
                let (x, y) = (index % w, index / w);
                under[x] = if p[3] < 90 { 0. } else { under[x] + 1. };
                if p[3] == 0 {
                    out.extend_from_slice(&[0; 4]);
                    continue;
                }
                let c = [0, 1, 2].map(|i| f32::from(p[i]) / 255.);
                let shine = f32::from(lamp[0]) / 255. * mood.lamps;
                // Red alone marks what glows in its own colours.
                let own = if lamp[0] > 60 && lamp[1] < lamp[0] / 2 {
                    shine
                } else {
                    0.
                };
                let c = if out_of_doors {
                    turned(c, (x, y), (h - y) as f32 / scale, light)
                } else {
                    c
                };
                let c = if out_of_doors && light.snow > 0.02 {
                    let deep = light.snow * (0.09 + 0.09 * grain(x as f32 / 13., 7.)) * scale;
                    let top = smooth(deep + 1.5, deep - 1.5, under[x]);
                    blend(
                        c,
                        blend([1.; 3], hex(0xc4d8f0), smooth(deep * 0.35, deep, under[x]) * 0.7),
                        top,
                    )
                } else {
                    c
                };
                let shine = shine
                    * if light.snow > 0.5 && under[x] < 3. {
                        0.4
                    } else {
                        1.
                    };
                let shown = if own > 0. {
                    blend(lit(c, mood, 0.), c.map(|v| v * 0.97), own)
                } else {
                    lit(c, mood, shine)
                };
                put(&mut out, shown, p[3]);
            }
            let mirror = mirrored.then(|| reflect(&out, w, h, mood, 0.62));
            Piece::new(w, h, out, mirror, (w as f32 / scale, h as f32 / scale))
        }
        Kind::Girl(_) => {
            let soft = Mood {
                lit: mood.lit.map(|v| mix(1., v, 0.45)),
                dim: mood.dim.map(|v| mix(1., v, 0.4)),
                ..*mood
            };
            let mut out = Vec::with_capacity(raw.len());
            for p in raw.chunks_exact(4) {
                put(
                    &mut out,
                    lit([0, 1, 2].map(|i| f32::from(p[i]) / 255.), &soft, 0.),
                    p[3],
                );
            }
            Piece::new(w, full, out, None, (w as f32, full as f32))
        }
        Kind::Night(scale, much) => {
            let mut out = Vec::with_capacity(raw.len());
            for p in raw.chunks_exact(4) {
                if p[3] == 0 {
                    out.extend_from_slice(&[0; 4]);
                    continue;
                }
                put(
                    &mut out,
                    light.hue.on([0, 1, 2].map(|i| f32::from(p[i]) / 255.), much),
                    p[3],
                );
            }
            Piece::new(w, full, out, None, (w as f32 / scale, full as f32 / scale))
        }
        Kind::Moon => {
            let mut out = Vec::with_capacity(raw.len());
            let side = if light.moon < 0.5 { 1. } else { -1. };
            let edge = (light.moon * std::f32::consts::TAU).cos();
            for (index, p) in raw.chunks_exact(4).enumerate() {
                let (u, v) = (
                    (index % w) as f32 / w as f32 * 2. - 1.,
                    (index / w) as f32 / full as f32 * 2. - 1.,
                );
                // Where day ends on it, a little softly.
                let day = smooth(-0.05, 0.09, u * side - edge * (1. - v * v).max(0.).sqrt());
                let c = [0, 1, 2].map(|i| f32::from(p[i]) / 255.);
                // The night side is only a breath of blue, and shines at its rim.
                let rim = smooth(0.78, 1., (u * u + v * v).sqrt());
                let dark = light.hue.on(
                    blend(blend(hex(0x262a80), c, 0.14), hex(0xa9a6ff), rim * 0.35),
                    1.,
                );
                let solid = mix(0.62 + 0.2 * rim, 1., day);
                put(&mut out, blend(dark, c, day), (f32::from(p[3]) * solid) as u8);
            }
            Piece::new(w, full, out, None, (w as f32, full as f32))
        }
    }
}

/// Smooth noise along a line.
fn grain(x: f32, which: f32) -> f32 {
    let step = x.floor();
    let value = |n: f32| (hash((n + which * 577.) as i64 as u64) >> 40) as f32 / (1u64 << 24) as f32;
    mix(value(step), value(step + 1.), smooth(0., 1., x - step))
}

/// Smooth noise over a plane, for clumps of leaves.
fn clumps(x: f32, y: f32) -> f32 {
    let (row, t) = (y.floor(), smooth(0., 1., y - y.floor()));
    mix(grain(x, 11. + row), grain(x, 12. + row), t)
}

/// The milky way from the lower right to the upper left: a band of glowing
/// dust, violet at its edges and warm in the middle, with a dark lane in it.
fn river(shown: f32) -> Piece {
    const W: usize = 520;
    const H: usize = 300;
    let dust = |x: f32, y: f32| {
        clumps(x, y) * 0.5
            + clumps(x * 2.1 + 7., y * 2.1 + 3.) * 0.3
            + clumps(x * 4.3 + 13., y * 4.3 + 5.) * 0.2
    };
    let long = (W as f32).hypot(H as f32);
    let (along, across) = (
        (W as f32 / long, H as f32 / long),
        (H as f32 / long, -(W as f32) / long),
    );
    let mut out = Vec::with_capacity(W * H * 4);
    for y in 0..H {
        for x in 0..W {
            // From the middle, in heights of the picture.
            let (dx, dy) = (
                (x as f32 - W as f32 / 2.) / H as f32,
                (y as f32 - H as f32 / 2.) / H as f32,
            );
            let (u, v) = (dx * along.0 + dy * along.1, dx * across.0 + dy * across.1);
            let v = v + 0.05 * (u * 4.3).sin();
            let n = smooth(0.25, 0.8, dust(u * 6. + 40., v * 9. + 40.));
            let band = (-(v / 0.2).powi(2)).exp();
            let lane = (-((v - 0.03 - 0.03 * (u * 9.).sin()) / 0.05).powi(2)).exp()
                * smooth(0.35, 0.65, dust(u * 8. + 90., v * 5. + 70.));
            let core = (-(v / 0.09).powi(2)).exp() * n;
            let edges = smooth(0., 0.12, (x.min(W - 1 - x)) as f32 / W as f32)
                * smooth(0., 0.16, (y.min(H - 1 - y)) as f32 / H as f32);
            // Thin low over the sea.
            let high = smooth(0.9, 0.35, y as f32 / H as f32);
            let much = band * (0.3 + 0.75 * n) * (1. - 0.72 * lane) * edges * mix(0.35, 1., high);
            let c = blend(blend(hex(0x6f63d8), hex(0x6fa8ff), n), hex(0xffe2d2), core * 0.75);
            let rough = (hash((y * W + x) as u64) >> 40) as f32 / (1u64 << 24) as f32;
            put(&mut out, c, (much * 0.62 * shown * 255. + rough) as u8);
        }
    }
    Piece::new(W, H, out, None, (W as f32, H as f32))
}

/// Grass and leaves in the season's colours; `up` is how many metres above
/// the water. Lawns lie low, trees stand over them.
fn turned(c: Color, (x, y): (usize, usize), up: f32, light: &Light) -> Color {
    let season = light.season;
    let green = smooth(0.015, 0.09, c[1] - c[0].max(c[2]));
    let blush = c[0].min(c[2]) - c[1];
    let l = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
    // The palest petals are hardly pink at all.
    let pink = (smooth(0.04, 0.12, blush) * smooth(0.55, 0.7, c[0]))
        .max(smooth(0.012, 0.045, blush) * smooth(0.7, 0.8, l));
    // Their shadows are mauve; leaves that have turned have none like that.
    let pink = pink
        .max(smooth(0.03, 0.1, blush) * smooth(0.3, 0.42, c[0]) * (season.autumn + season.winter).min(1.));
    if green + pink <= 0. {
        return c;
    }
    let tree = smooth(3.4, 3.8, up).max(pink);
    let (x, y) = (x as f32, y as f32);
    let patch = clumps(x / 58., y / 58.) * 0.6 + clumps(x / 21. + 40., y / 21.) * 0.4;
    let leaf = |dark: u32, middle: u32, bright: u32| {
        ramp(&[(0.12, hex(dark)), (0.5, hex(middle)), (0.88, hex(bright))], l)
    };
    let spring = blend(
        leaf(0x4a8f4a, 0x86cf5c, 0xdaf3a0),
        leaf(0xc97a9e, 0xf9b3ce, 0xfff0f5),
        tree * smooth(0.2, 0.36, patch + pink),
    );
    // What blooms now stays in bloom, clean pink amid the green.
    let summer = blend(c, leaf(0x2f7f45, 0x5fb552, 0xb4e283), 0.35 * (1. - pink));
    let maple = blend(
        leaf(0x8f2f28, 0xe0552f, 0xffb45a),
        leaf(0x9a5a1e, 0xf0a22e, 0xffe07a),
        smooth(0.35, 0.65, patch),
    );
    let autumn = blend(leaf(0x7d8a3a, 0xc3b34e, 0xf2dd8c), maple, tree);
    let bare = leaf(0x6f8f78, 0x9fb59a, 0xd9dfc8);
    let winter = blend(
        bare,
        leaf(0xa3b4cc, 0xe4ebf2, 0xffffff),
        smooth(0.05, 0.6, light.snow),
    );
    let sum = (season.spring + season.summer + season.autumn + season.winter).max(0.01);
    let colour: Color = std::array::from_fn(|i| {
        (spring[i] * season.spring
            + summer[i] * season.summer
            + autumn[i] * season.autumn
            + winter[i] * season.winter)
            / sum
    });
    blend(c, colour, (green + pink).min(1.))
}

pub(super) fn lit(c: Color, mood: &Mood, shine: f32) -> Color {
    let bright = smooth(0.25, 0.75, c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11);
    let tone = blend(mood.dim, mood.lit, bright);
    let shown: Color = std::array::from_fn(|i| c[i] * tone[i]);
    if shine <= 0. {
        return shown;
    }
    let lamp = [0.80, 0.60, 0.30];
    blend(
        shown,
        std::array::from_fn(|i| (c[i] * 0.34 + lamp[i]).min(1.)),
        shine,
    )
}

/// How much of a mirrored picture can be made out.
pub(super) const DEEPEST: f32 = 0.92;

/// Upside down at half the size, taking on the water's colour with depth.
fn reflect(bgra: &[u8], w: usize, h: usize, mood: &Mood, strength: f32) -> Arc<RenderImage> {
    let (half, tall) = (w / 2, h / 2);
    let mut out = Vec::with_capacity(half * tall * 4);
    for row in 0..tall {
        let t = row as f32 / tall as f32;
        let water = blend(mood.deep, mood.near, t);
        let (own, fade) = (
            mix(0.28, 0.6, t),
            strength * mix(1., 0.4, t) * smooth(DEEPEST, 0.55, t),
        );
        let y = (h - 2 - row * 2) * w * 4;
        for column in 0..half {
            let mut sum = [0f32; 4];
            for at in [
                y + column * 8,
                y + column * 8 + 4,
                y + w * 4 + column * 8,
                y + w * 4 + column * 8 + 4,
            ] {
                let p = &bgra[at..at + 4];
                let a = f32::from(p[3]);
                (0..3).for_each(|i| sum[i] += f32::from(p[2 - i]) * a);
                sum[3] += a;
            }
            if sum[3] <= 0. {
                out.extend_from_slice(&[0; 4]);
                continue;
            }
            let c: Color = std::array::from_fn(|i| sum[i] / sum[3] / 255.);
            put(&mut out, blend(c, water, own), (sum[3] / 4. * fade) as u8);
        }
    }
    picture(half, tall, out)
}
