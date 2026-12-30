//! GPUI backgrounds shared by the house and its wallpaper preview. The
//! artwork survives changes to the forecast, effects and viewport size.
mod art;
mod brush;
mod decor;
mod details;
mod glass;
pub(crate) mod gpu;
mod motes;
mod shapes;
mod shoal;
mod weather;

use art::Theme;
use brush::Bounds;
use gpui::{
    AnyElement, App, ContentMask, Context, Entity, Hsla, RenderImage, StyleRefinement, Window, WindowId,
    prelude::*, rgb,
};
use serde_json::Value;
use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};
use weather::Air;

type Slot = (WindowId, bool);
#[derive(Default)]
struct Layers(HashMap<Slot, Entity<Scene>>);
impl gpui::Global for Layers {}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Playback {
    effects: bool,
    interactive: bool,
    busy: bool,
    fps: u64,
}

impl Playback {
    fn from_config(value: &Value, theme: Theme, preview: bool, effects: bool) -> Self {
        Self {
            effects: effects && (preview || theme.animated_panel()),
            interactive: value["interactive"].as_bool().unwrap_or(true),
            busy: !preview && value["busy"].as_bool().unwrap_or(false),
            fps: value["fps"].as_u64().unwrap_or(30).clamp(8, 60),
        }
    }
    fn interval(self, active: bool) -> Duration {
        let rate = if active { self.fps } else { self.fps.min(10) };
        Duration::from_micros(1_000_000 / rate)
    }
}

// Main and preview keep separate simulations but share the same decoded
// image and pending decode. Closing the last view releases its atlas entry.
#[derive(Default)]
struct Plates(HashMap<Theme, gpui::WeakEntity<Plate>>);
impl gpui::Global for Plates {}

struct Plate {
    image: Option<Arc<RenderImage>>,
    full: bool,
    filter: glass::Filter,
}

impl Plate {
    fn acquire(theme: Theme, cx: &mut App) -> Entity<Self> {
        if let Some(plate) = cx
            .try_global::<Plates>()
            .and_then(|p| p.0.get(&theme))
            .and_then(|p| p.upgrade())
        {
            return plate;
        }
        let plate = cx.new(|cx: &mut Context<Plate>| {
            cx.on_release(|this, cx| {
                if let Some(image) = this.filter.toolbar.take() {
                    cx.defer(move |cx| cx.drop_image(image, None));
                }
                if let Some(image) = this.filter.image.take() {
                    cx.defer(move |cx| cx.drop_image(image, None));
                }
                if let Some(image) = this.image.take() {
                    cx.defer(move |cx| cx.drop_image(image, None));
                }
            })
            .detach();
            let renderer = cx.svg_renderer();
            let job = cx
                .background_executor()
                .spawn(async move { theme.decode(renderer) });
            // Navigating away and back while the worker is running must
            // reuse that same job. Only its plate stays alive, never the view.
            let loading = cx.entity();
            cx.spawn(async move |_, cx| {
                if let Some(image) = job.await {
                    loading.update(cx, |this, cx| {
                        if let Some(first) = this.image.replace(image) {
                            cx.defer(move |cx| cx.drop_image(first, None));
                        }
                        this.full = true;
                        if this.filter.requested {
                            this.prepare_glass(cx);
                        }
                        cx.notify();
                    });
                }
            })
            .detach();
            // A small local JPEG covers the first frame while the full plate loads.
            Self {
                image: theme.thumbnail(),
                full: false,
                filter: glass::Filter::default(),
            }
        });
        cx.default_global::<Plates>().0.insert(theme, plate.downgrade());
        plate
    }
}

struct Scene {
    theme: Theme,
    preview: bool,
    playback: Playback,
    air: Air,
    plate: Option<(Entity<Plate>, gpui::Subscription)>,
    clock: FrameClock,
    extent: Option<Bounds>,
    motes: motes::Field,
    _visibility: gpui::Subscription,
    _close: gpui::Subscription,
}

#[derive(Default)]
struct FrameClock {
    last: Option<Instant>,
    target: Option<Instant>,
    wake: Option<Instant>,
}

impl FrameClock {
    fn elapsed(&mut self, start: Instant) -> f32 {
        self.last
            .replace(start)
            .map_or(0., |t| start.saturating_duration_since(t).as_secs_f32().min(0.12))
    }

    // Keep the presentation cadence anchored to the previous target. Rebase
    // after a stall instead of replaying the missed frames in a burst.
    fn plan(&mut self, start: Instant, now: Instant, period: Duration, refresh: Duration) -> Option<Instant> {
        let next = self
            .target
            .map(|last| last + period)
            .filter(|at| *at > now && *at <= start + period + period / 2)
            .unwrap_or(start + period);
        self.target = Some(next);
        let deadline = next - refresh.min(period) / 2;
        if self.wake.is_some_and(|at| at <= deadline) {
            return None;
        }
        self.wake = Some(deadline);
        Some(deadline)
    }

    fn accept(&mut self, deadline: Instant) -> bool {
        if self.wake != Some(deadline) {
            return false;
        }
        self.wake = None;
        true
    }
}

/// First absolute child of a translucent card. No hitbox or layout footprint.
pub(super) fn frost(paper: Hsla, radius: f32) -> AnyElement {
    gpui::canvas(
        |_, _, _| (),
        move |bounds, (), window, cx| glass::paint(window, cx, bounds, paper, radius),
    )
    .absolute()
    .inset_0()
    .size_full()
    .into_any_element()
}

pub(super) fn glass_header(p: super::Palette, radius: f32) -> AnyElement {
    gpui::canvas(
        |_, _, _| (),
        move |bounds, (), window, cx| glass::header(window, cx, bounds, p, radius),
    )
    .absolute()
    .inset_0()
    .size_full()
    .into_any_element()
}

pub(super) fn clear(preview: bool, cx: &mut App) {
    if cx
        .try_global::<Layers>()
        .is_some_and(|cache| cache.0.keys().any(|(_, role)| *role == preview))
    {
        cx.global_mut::<Layers>()
            .0
            .retain(|(_, role), _| *role != preview);
    }
}

pub(super) fn layer(
    theme: &str,
    atmosphere: &Value,
    effects: bool,
    preview: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = Theme::parse(theme);
    let key = (window.window_handle().window_id(), preview);
    let playback = Playback::from_config(atmosphere, theme, preview, effects && !cx.reduce_motion());
    let air = if preview {
        Air::from_config(atmosphere, theme)
    } else {
        Air::default()
    };
    let old = cx
        .try_global::<Layers>()
        .and_then(|cache| cache.0.get(&key))
        .cloned();
    let scene = if let Some(scene) = old.filter(|scene| scene.read(cx).theme == theme) {
        let state = scene.read(cx);
        if state.air != air || state.playback != playback {
            scene.update(cx, |this, cx| {
                this.playback = playback;
                this.air = air;
                this.clock = FrameClock::default();
                // The parent is currently rendering. Invalidate the child's
                // cached tree after this paint, including when no timer is live.
                let weak = cx.weak_entity();
                window.on_next_frame(move |window, cx| {
                    if window.is_visible() {
                        let _ = weak.update(cx, |_, cx| cx.notify());
                    }
                });
            });
        }
        scene
    } else {
        let scene = cx.new(|cx| Scene::new(theme, key, playback, air, window, cx));
        cx.default_global::<Layers>().0.insert(key, scene.clone());
        scene
    };
    scene
        .cached(StyleRefinement::default().absolute().inset_0().size_full())
        .into_any_element()
}

impl Scene {
    fn new(
        theme: Theme,
        key: Slot,
        playback: Playback,
        air: Air,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let preview = key.1;
        let close = cx.on_window_closed(move |cx, id| {
            if key.0 == id {
                cx.default_global::<Layers>().0.remove(&key);
            }
        });
        let visibility = cx.observe_window_visibility(window, |this, visibility, _, cx| {
            this.clock = FrameClock::default();
            if visibility.is_visible() {
                cx.notify();
            }
        });
        let plate = (preview || !theme.is_drawing()).then(|| {
            let plate = Plate::acquire(theme, cx);
            if !preview {
                plate.update(cx, |p, cx| p.prepare_glass(cx));
            }
            let watch = cx.observe(&plate, |_, _, cx| cx.notify());
            (plate, watch)
        });
        Self {
            theme,
            preview,
            playback,
            air,
            plate,
            clock: FrameClock::default(),
            extent: None,
            motes: motes::Field::default(),
            _close: close,
            _visibility: visibility,
        }
    }

    fn draw(&mut self, bounds: Bounds, window: &mut Window, cx: &mut Context<Self>) {
        let visible = window.content_mask().bounds.intersect(&bounds);
        if !window.is_visible() || visible.size.width <= gpui::px(0.) || visible.size.height <= gpui::px(0.) {
            self.clock = FrameClock::default();
            return;
        }
        let start = Instant::now();
        self.extent = Some(bounds);
        let dt = if self.playback.effects {
            self.clock.elapsed(start)
        } else {
            0.
        };
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            let plate = self.plate.as_ref().map(|(p, _)| p.read(cx));
            let shaded = self.theme.is_drawing() && plate.is_some_and(|p| !p.full);
            self.theme
                .paint(window, bounds, plate.and_then(|p| p.image.as_ref()), self.preview);
            let mut canvas = litepet_scenery::canvas::Canvas::Ui(window, cx);
            self.air.paint(&mut canvas, bounds);
            if self.playback.effects || self.air.enabled || self.theme == Theme::Abyss {
                self.motes
                    .paint(self.theme, self.air, self.playback, bounds, dt, &mut canvas);
            }
            if self.preview && !shaded {
                art::edge_shade(&mut canvas, bounds, self.theme);
            }
        });
        if !self.playback.effects {
            return;
        }
        let period = self.playback.interval(window.is_window_active());
        let refresh = window
            .refresh_interval(cx)
            .unwrap_or(Duration::from_micros(16_667));
        let Some(deadline) = self.clock.plan(start, Instant::now(), period, refresh) else {
            return;
        };
        cx.spawn_in(window, async move |weak, cx| {
            let delay = deadline.saturating_duration_since(Instant::now());
            cx.background_executor().timer(delay).await;
            let _ = weak.update_in(cx, |this, window, cx| {
                if this.clock.accept(deadline) && this.playback.effects && window.is_visible() {
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

impl Render for Scene {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let weak = cx.weak_entity();
        gpui::canvas(
            |_, _, _| (),
            move |bounds, (), window, cx| {
                let _ = weak.update(cx, |this, cx| this.draw(bounds, window, cx));
            },
        )
        .absolute()
        .inset_0()
        .size_full()
    }
}

fn tint(color: u32, opacity: f32) -> Hsla {
    let mut color: Hsla = rgb(color).into();
    color.a = opacity.clamp(0., 1.);
    color
}

fn wash(window: &mut Window, bounds: Bounds, degrees: f32, from: Hsla, to: Hsla) {
    use gpui::{fill, linear_color_stop, linear_gradient};
    window.paint_quad(fill(
        bounds,
        linear_gradient(degrees, linear_color_stop(from, 0.), linear_color_stop(to, 1.)),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_late_paint_preserves_cadence_but_a_stall_rebases_it() {
        let start = Instant::now();
        let ms = Duration::from_millis;
        let mut clock = FrameClock::default();
        let first = clock.plan(start, start + ms(4), ms(40), ms(16)).unwrap();
        assert_eq!(first, start + ms(32));
        assert!(clock.accept(first));
        let second = clock
            .plan(start + ms(45), start + ms(49), ms(40), ms(16))
            .unwrap();
        assert_eq!(second, start + ms(72));
        assert!(clock.accept(second));
        let rebased = clock
            .plan(start + ms(225), start + ms(229), ms(40), ms(16))
            .unwrap();
        assert_eq!(rebased, start + ms(257));
    }

    #[test]
    fn animation_restart_rejects_the_old_timer_and_duplicates() {
        let start = Instant::now();
        let ms = Duration::from_millis;
        let mut clock = FrameClock::default();
        let stale = clock.plan(start, start, ms(100), ms(16)).unwrap();
        clock = FrameClock::default();
        assert_eq!(clock.elapsed(start + ms(1500)), 0.);
        let new = clock
            .plan(start + ms(1500), start + ms(1503), ms(40), ms(16))
            .unwrap();
        assert!(!clock.accept(stale));
        assert!(
            clock
                .plan(start + ms(1505), start + ms(1506), ms(40), ms(16))
                .is_none()
        );
        assert!(clock.accept(new));
        assert!(!clock.accept(new));
    }

    #[test]
    fn thumbnail_and_background_have_independent_playback_preferences() {
        let config = json!({"interactive":false,"busy":true,"fps":12});
        let preview = Playback::from_config(&config, Theme::Pink, true, true);
        assert!(preview.effects && !preview.interactive && !preview.busy);
        assert_eq!(preview.interval(true), Duration::from_micros(83_333));
        assert_eq!(preview.interval(false), Duration::from_millis(100));
        assert!(!Playback::from_config(&config, Theme::Pink, false, true).effects);
        let main = Playback::from_config(&json!({"busy":true}), Theme::Spring, false, true);
        assert!(main.busy && main.interactive && main.effects);
        assert_eq!(main.interval(true), Duration::from_micros(33_333));
        assert!(!Playback::from_config(&config, Theme::Winter, true, false).effects);
    }
}
