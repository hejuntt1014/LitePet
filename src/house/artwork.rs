//! Native raster art. One BGRA texture per source, including whole motion
//! strips. GPUI clips a single cell out of that texture at paint time.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use gpui::{Bounds, EntityId, ObjectFit, Pixels, StyleRefinement, canvas};
use litepet_core::art;
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet, VecDeque},
    rc::{Rc, Weak},
    time::Instant,
};

const MAX_BYTES: usize = 96 * 1024 * 1024;
const MAX_IMAGES: usize = 192;
const WORKERS: usize = 2;

#[derive(Default)]
pub(super) struct Artwork {
    cache: Rc<RefCell<Cache>>,
    clock: Rc<Clock>,
}

enum Phase {
    Empty,
    Loading(HashSet<EntityId>),
    Ready(Arc<RenderImage>),
    Invalid,
}

struct Tile {
    source: Arc<str>,
    id: u64,
    used: Cell<u64>,
    phase: RefCell<Phase>,
}
impl Tile {
    fn bytes(&self) -> usize {
        self.source.len()
            + match &*self.phase.borrow() {
                Phase::Ready(data) => data.as_bytes(0).map_or(0, |b| b.len()),
                _ => 0,
            }
    }
}

#[derive(Default)]
struct Cache {
    images: HashMap<Arc<str>, Rc<Tile>>,
    queued: VecDeque<Weak<Tile>>,
    active: usize,
    serial: u64,
    bytes: usize,
    generation: u64,
    pruning: bool,
}

fn payload(uri: &str) -> Option<&str> {
    let (header, encoded) = uri.split_once(',')?;
    if !matches!(
        header,
        "data:image/png;base64" | "data:image/jpeg;base64" | "data:image/webp;base64"
    ) || encoded.is_empty()
        || encoded.len() > art::MAX_FILE.div_ceil(3) * 4
    {
        return None;
    }
    Some(encoded)
}

fn decode(uri: &str) -> Option<Arc<RenderImage>> {
    let bytes = STANDARD.decode(payload(uri)?).ok()?;
    let mut pixels = art::decode(&bytes).ok()?;
    // GPUI's sprite atlas consumes straight-alpha BGRA.
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])))
}

impl Cache {
    fn touch(&mut self, tile: &Tile) {
        self.serial = self.serial.wrapping_add(1);
        tile.used.set(self.serial);
    }

    fn tile(&mut self, src: &str) -> Option<Rc<Tile>> {
        payload(src)?;
        if let Some(found) = self.images.get(src) {
            return Some(found.clone());
        }
        self.serial = self.serial.wrapping_add(1);
        let tile = Rc::new(Tile {
            source: Arc::from(src),
            id: self.serial,
            used: Cell::new(0),
            phase: RefCell::new(Phase::Empty),
        });
        self.bytes += tile.bytes();
        self.images.insert(tile.source.clone(), tile.clone());
        Some(tile)
    }

    fn over(&self) -> bool {
        self.bytes > MAX_BYTES || self.images.len() > MAX_IMAGES
    }

    fn prune(&mut self) -> Vec<Arc<RenderImage>> {
        let mut candidates: Vec<_> = self
            .images
            .values()
            .filter(|tile| Rc::strong_count(tile) == 1)
            .map(|tile| (tile.used.get(), tile.source.clone()))
            .collect();
        candidates.sort_unstable_by_key(|entry| entry.0);
        let mut retired = Vec::new();
        for (_, src) in candidates {
            if !self.over() {
                break;
            }
            if let Some(tile) = self.images.remove(&src) {
                self.bytes = self.bytes.saturating_sub(tile.bytes());
                if let Phase::Ready(image) = tile.phase.replace(Phase::Empty) {
                    retired.push(image);
                }
            }
        }
        retired
    }

    // GPUI may still reference this frame's atlas entries. Reclaim after
    // paint, never in the middle of a draw or an old entity's callback.
    fn after_paint(shared: &Rc<RefCell<Self>>, window: &Window) {
        let mut cache = shared.borrow_mut();
        if !cache.over() || cache.pruning {
            return;
        }
        cache.pruning = true;
        let shared = Rc::downgrade(shared);
        window.on_next_frame(move |window, cx| {
            let Some(shared) = shared.upgrade() else {
                return;
            };
            let retired = {
                let mut cache = shared.borrow_mut();
                cache.pruning = false;
                cache.prune()
            };
            for image in retired {
                cx.drop_image(image, Some(window));
            }
        });
    }

    fn pump(shared: &Rc<RefCell<Self>>, window: &Window, cx: &mut App) {
        loop {
            let (tile, generation) = {
                let mut cache = shared.borrow_mut();
                if cache.active >= WORKERS {
                    return;
                }
                let Some(task) = cache.queued.pop_front() else {
                    return;
                };
                let Some(tile) = task.upgrade() else { continue };
                cache.active += 1;
                (tile, cache.generation)
            };
            let data = tile.source.clone();
            let task = cx.background_spawn(async move { decode(&data) });
            let shared = Rc::downgrade(shared);
            window
                .spawn(cx, async move |cx| {
                    let result = task.await;
                    let _ = cx.update(move |window, cx| {
                        let Some(shared) = shared.upgrade() else {
                            return;
                        };
                        let waiting = {
                            let mut cache = shared.borrow_mut();
                            if cache.generation != generation {
                                return;
                            }
                            cache.active -= 1;
                            let phase = match result {
                                Some(image) => {
                                    cache.bytes += image.as_bytes(0).map_or(0, |b| b.len());
                                    Phase::Ready(image)
                                }
                                None => Phase::Invalid,
                            };
                            tile.phase.replace(phase)
                        };
                        if let Phase::Loading(views) = waiting {
                            for view in views {
                                cx.notify(view);
                            }
                        }
                        Self::after_paint(&shared, window);
                        Self::pump(&shared, window, cx);
                    });
                })
                .detach();
        }
    }

    fn get(
        shared: &Rc<RefCell<Self>>,
        tile: &Rc<Tile>,
        window: &Window,
        cx: &mut App,
    ) -> Option<Arc<RenderImage>> {
        shared.borrow_mut().touch(tile);
        {
            let mut state = tile.phase.borrow_mut();
            match &mut *state {
                Phase::Ready(data) => return Some(data.clone()),
                Phase::Invalid => return None,
                Phase::Loading(views) => {
                    views.insert(window.current_view());
                    return None;
                }
                Phase::Empty => *state = Phase::Loading(HashSet::from([window.current_view()])),
            }
        }
        shared.borrow_mut().queued.push_back(Rc::downgrade(tile));
        Self::pump(shared, window, cx);
        None
    }
}

struct Clock {
    start: Instant,
    due: RefCell<HashMap<EntityId, Instant>>,
}
impl Default for Clock {
    fn default() -> Self {
        Self {
            start: Instant::now(),
            due: RefCell::default(),
        }
    }
}

impl Clock {
    fn phase(&self, now: Instant, period: u64, count: usize) -> (usize, Instant) {
        let period = period.clamp(1, 60_000);
        let elapsed = now.saturating_duration_since(self.start).as_millis() as u64;
        let step = elapsed / period;
        let index = (step % count.max(1) as u64) as usize;
        (index, self.start + Duration::from_millis((step + 1) * period))
    }

    // At most one useful wakeup per view. If several controls tick at
    // different rates, the next paint computes their next common deadline.
    fn arm(self: &Rc<Self>, when: Instant, window: &Window, app: Option<&mut App>) {
        let owner = window.current_view();
        {
            let mut pending = self.due.borrow_mut();
            if pending.get(&owner).is_some_and(|old| *old <= when) {
                return;
            }
            pending.insert(owner, when);
        }
        let weak = Rc::downgrade(self);
        let register = move |window: &Window, cx: &mut App| {
            let Some(clock) = weak.upgrade() else { return };
            if clock.due.borrow().get(&owner) != Some(&when) {
                return;
            }
            if !window.is_visible() {
                clock.due.borrow_mut().remove(&owner);
                return;
            }
            let wait = cx
                .background_executor()
                .timer(when.saturating_duration_since(Instant::now()));
            window
                .spawn(cx, async move |cx| {
                    wait.await;
                    let Some(clock) = weak.upgrade() else { return };
                    let _ = cx.update(move |window, cx| {
                        if clock.due.borrow().get(&owner) == Some(&when) {
                            clock.due.borrow_mut().remove(&owner);
                            if window.is_visible() {
                                cx.notify(owner);
                            }
                        }
                    });
                })
                .detach();
        };
        if let Some(cx) = app {
            register(window, cx);
        } else {
            window.on_next_frame(move |w, cx| register(w, cx));
        }
    }
}

#[derive(Clone)]
struct Raster {
    cache: Rc<RefCell<Cache>>,
    tile: Rc<Tile>,
    width: f32,
    height: f32,
    frames: usize,
    index: usize,
    cover: Option<f32>,
}

fn placement(
    bounds: Bounds<Pixels>,
    image: &RenderImage,
    frames: usize,
    index: usize,
    cover: Option<f32>,
) -> Option<(Bounds<Pixels>, Bounds<Pixels>)> {
    let mut original = image.size(0);
    let width = u32::from(original.width);
    let count = u32::try_from(frames).ok()?;
    if count == 0
        || width < count
        || u32::from(original.height) == 0
        || bounds.size.width <= px(0.)
        || bounds.size.height <= px(0.)
    {
        return None;
    }
    original.width = (width / count).into();
    if let Some(focus) = cover {
        let mut target = ObjectFit::Cover.get_bounds(bounds, original);
        target.origin.y = bounds.origin.y + (bounds.size.height - target.size.height) * focus.clamp(0., 1.);
        return Some((bounds, target));
    }
    let cell = ObjectFit::Contain.get_bounds(bounds, original);
    let mut target = cell;
    target.origin.x -= cell.size.width * ((index % frames) as f32);
    target.size.width = cell.size.width * frames as f32;
    Some((cell, target))
}

impl Raster {
    fn canvas(self, timing: Option<(Rc<Clock>, u64)>) -> AnyElement {
        let (width, height) = (self.width, self.height);
        canvas(
            |_, _, _| (),
            move |bounds, (), window, cx| {
                Cache::after_paint(&self.cache, window);
                if !bounds.intersects(&window.content_mask().bounds) {
                    return;
                }
                let Some(data) = Cache::get(&self.cache, &self.tile, window, cx) else {
                    return;
                };
                let mut index = self.index;
                if let Some((clock, period)) = timing
                    && window.is_visible()
                    && !cx.reduce_motion()
                {
                    let (step, deadline) = clock.phase(Instant::now(), period, self.frames);
                    index = step;
                    clock.arm(deadline, window, Some(cx));
                }
                if let Some((clip, target)) = placement(bounds, &data, self.frames, index, self.cover) {
                    let _ = window.paint_image(clip, target, Default::default(), data, 0, false);
                }
            },
        )
        .w(px(width))
        .h(px(height))
        .flex_none()
        .into_any_element()
    }
}

struct Player {
    raster: Raster,
    clock: Rc<Clock>,
    period: u64,
}

impl Render for Player {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.raster
            .clone()
            .canvas(Some((self.clock.clone(), self.period)))
    }
}

#[derive(IntoElement)]
struct Playing {
    key: SharedString,
    player: Player,
}

impl RenderOnce for Playing {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let style = StyleRefinement::default()
            .w(px(self.player.raster.width))
            .h(px(self.player.raster.height))
            .flex_none();
        // Key the child to its element's lifetime without subscribing the
        // parent to its notifications. Off-screen children stop arming timers.
        let view = window.with_global_id(self.key.into(), |id, window| {
            window.with_element_state(id, |old: Option<Entity<Player>>, _| {
                let entity = old.unwrap_or_else(|| cx.new(|_| self.player));
                (entity.clone(), entity)
            })
        });
        view.cached(style)
    }
}

fn blank(w: f32, h: f32) -> AnyElement {
    div()
        .w(px(w.max(0.)))
        .h(px(h.max(0.)))
        .flex_none()
        .into_any_element()
}

impl House {
    fn raster(&self, src: &str, w: f32, h: f32) -> Option<Raster> {
        if !w.is_finite() || !h.is_finite() || w <= 0. || h <= 0. {
            return None;
        }
        let cache = self.artwork.cache.clone();
        let tile = cache.borrow_mut().tile(src)?;
        Some(Raster {
            tile,
            cache,
            width: w,
            height: h,
            frames: 1,
            index: 0,
            cover: None,
        })
    }

    pub(super) fn picture(&self, src: &str, w: f32, h: f32) -> AnyElement {
        self.sprite(src, 1, 0, w, h)
    }
    pub(super) fn picture_cover(&self, src: &str, w: f32, h: f32) -> AnyElement {
        self.picture_cover_at(src, w, h, 0.5)
    }
    pub(super) fn picture_cover_at(&self, src: &str, w: f32, h: f32, vertical: f32) -> AnyElement {
        let Some(mut raster) = self.raster(src, w, h) else {
            return blank(w, h);
        };
        raster.cover = Some(vertical);
        raster.canvas(None)
    }
    pub(super) fn sprite(&self, src: &str, frames: usize, index: usize, w: f32, h: f32) -> AnyElement {
        let Some(mut raster) = self.raster(src, w, h) else {
            return blank(w, h);
        };
        raster.frames = frames.max(1);
        raster.index = index;
        raster.canvas(None)
    }
    #[track_caller]
    pub(super) fn animated_sprite(
        &self,
        src: &str,
        frames: usize,
        period_ms: u64,
        w: f32,
        h: f32,
    ) -> AnyElement {
        if frames <= 1 || self.suspended {
            return self.sprite(src, frames, 0, w, h);
        }
        let Some(mut raster) = self.raster(src, w, h) else {
            return blank(w, h);
        };
        raster.frames = frames;
        let site = std::panic::Location::caller();
        let key = format!("art-{site}-{}-{frames}-{period_ms}-{w}-{h}", raster.tile.id).into();
        Playing {
            key,
            player: Player {
                raster,
                clock: self.artwork.clock.clone(),
                period: period_ms,
            },
        }
        .into_any_element()
    }
    pub(super) fn frame(&self, period_ms: u64, count: usize, window: &mut Window) -> usize {
        if count <= 1 || self.suspended || !window.is_visible() {
            return 0;
        }
        let clock = &self.artwork.clock;
        let (index, due) = clock.phase(Instant::now(), period_ms, count);
        clock.arm(due, window, None);
        index
    }
    pub(super) fn clear_artwork(&self, window: &mut Window, cx: &mut App) {
        self.artwork.clock.due.borrow_mut().clear();
        let mut cache = self.artwork.cache.borrow_mut();
        cache.generation = cache.generation.wrapping_add(1);
        for (_, tile) in cache.images.drain() {
            if let Phase::Ready(image) = tile.phase.replace(Phase::Invalid) {
                cx.drop_image(image, Some(window));
            }
        }
        cache.queued.clear();
        cache.active = 0;
        cache.bytes = 0;
        cache.pruning = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uri(width: u32, height: u32) -> String {
        let image = image::RgbaImage::from_pixel(width, height, image::Rgba([230, 51, 11, 150]));
        let bytes = art::png(&image).unwrap();
        format!("data:image/png;base64,{}", STANDARD.encode(bytes))
    }

    fn bounds(w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(0.), px(0.)), size(px(w), px(h)))
    }

    #[test]
    fn preserves_resolution_and_straight_alpha_without_fetching_other_sources() {
        let image = decode(&uri(14, 31)).unwrap();
        assert_eq!(image.size(0), size(14u32.into(), 31u32.into()));
        assert_eq!(&image.as_bytes(0).unwrap()[..4], &[11, 51, 230, 150]);
        assert!(decode("https://invalid.example/pet.png").is_none());
        assert!(decode("data:image/svg+xml;base64,AAA=").is_none());
        assert!(decode("data:image/png;base64,bad").is_none());
    }

    #[test]
    fn atlas_cell_has_no_neighbour_bleed_and_cover_respects_vertical_anchor() {
        let image = decode(&uri(384, 208)).unwrap();
        let frame = bounds(400., 208.);
        let (clip, strip) = placement(frame, &image, 2, 3, None).unwrap();
        assert_eq!(clip.size, size(px(192.), px(208.)));
        assert_eq!(clip.origin.x, px(104.));
        assert_eq!(strip.origin.x, px(-88.));
        assert_eq!(strip.size.width, px(384.));
        assert!(placement(frame, &image, 0, 0, None).is_none());
        let portrait = decode(&uri(32, 64)).unwrap();
        let (clip, picture) = placement(bounds(100., 100.), &portrait, 1, 0, Some(0.12)).unwrap();
        assert_eq!(clip, bounds(100., 100.));
        assert_eq!(picture.origin.y, px(-12.));
        assert_eq!(picture.size.height, px(200.));
    }

    #[test]
    fn duplicate_sources_share_an_image_and_lru_returns_retired_textures() {
        let mut cache = Cache::default();
        let src = uri(4, 4);
        let tile = cache.tile(&src).unwrap();
        assert!(Rc::ptr_eq(&tile, &cache.tile(&src).unwrap()));
        let image = decode(&src).unwrap();
        tile.phase.replace(Phase::Ready(image.clone()));
        cache.bytes += 64;
        cache.touch(&tile);
        drop(tile);
        for i in 0..MAX_IMAGES {
            let other = cache
                .tile(&format!(
                    "data:image/webp;base64,{}",
                    STANDARD.encode(i.to_le_bytes())
                ))
                .unwrap();
            cache.touch(&other);
        }
        let removed = cache.prune();
        assert_eq!(removed.len(), 1);
        assert!(Arc::ptr_eq(&removed[0], &image));
        assert_eq!(cache.images.len(), MAX_IMAGES);
        assert_eq!(
            cache.images.values().map(|tile| tile.bytes()).sum::<usize>(),
            cache.bytes
        );
    }

    #[test]
    fn timing_uses_the_next_frame_boundary_even_when_rendering_is_late() {
        let clock = Clock::default();
        for (ms, index, due) in [
            (0, 0, 150),
            (149, 0, 150),
            (150, 1, 300),
            (598, 3, 600),
            (635, 0, 750),
        ] {
            let (step, next) = clock.phase(clock.start + Duration::from_millis(ms), 150, 4);
            assert_eq!(step, index);
            assert_eq!(next - clock.start, Duration::from_millis(due));
        }
    }
}
