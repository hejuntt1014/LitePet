//! Native background views for the Sea Train and Star Train themes.
mod ambience;
pub mod canvas;
mod paint;
mod sea_train;
pub use sea_train::{PhotoLight, photo_light};

use gpui::{
    AnyElement, App, Bounds, ContentMask, Context, Entity, Global, Pixels, StyleRefinement, Subscription,
    Window, WindowId, canvas, div, prelude::*,
};
use paint::{Painter, Projection};
use sea_train::{Climate, Line, Sim};
use serde_json::Value;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

type Slot = (WindowId, bool);
#[derive(Default)]
struct Scenes(HashMap<Slot, Entity<Background>>);
impl Global for Scenes {}

#[derive(Clone, Copy, PartialEq)]
struct Settings {
    line: Line,
    climate: Climate,
    effects: bool,
    interactive: bool,
    busy: bool,
    panel_right: Option<f32>,
    fps: u32,
}

struct Background {
    settings: Settings,
    world: Option<Sim>,
    last: Option<Instant>,
    wake: Option<Instant>,
    target: Option<Instant>,
    frames: u64,
    _visibility: Subscription,
    _close: Subscription,
}

impl Background {
    fn new(key: Slot, settings: Settings, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let weak = cx.weak_entity();
        let visibility = window.observe_window_visibility(move |_, window, cx| {
            let _ = weak.update(cx, |this, cx| {
                this.last = None;
                this.wake = None;
                this.target = None;
                if window.is_visible() {
                    cx.notify();
                }
            });
        });
        let close = cx.on_window_closed(move |cx, id| {
            if id == key.0 {
                cx.default_global::<Scenes>().0.remove(&key);
            }
        });
        cx.on_release(|this, cx| {
            if let Some(world) = this.world.take() {
                let images = world.into_images();
                cx.defer(move |cx| {
                    for image in images {
                        cx.drop_image(image, None);
                    }
                });
            }
        })
        .detach();
        Self {
            settings,
            world: None,
            last: None,
            wake: None,
            target: None,
            frames: 0,
            _visibility: visibility,
            _close: close,
        }
    }

    fn schedule(&mut self, deadline: Instant, window: &mut Window, cx: &mut Context<Self>) {
        if self.wake.is_some_and(|at| at <= deadline) {
            return;
        }
        self.wake = Some(deadline);
        let refresh = window
            .refresh_interval(cx)
            .unwrap_or(Duration::from_micros(16_667));
        if self.settings.effects && refresh.as_secs_f64() * f64::from(self.settings.fps) >= 0.99 {
            let weak = cx.weak_entity();
            window.on_next_frame(move |window, cx| {
                let _ = weak.update(cx, |this, cx| {
                    if this.wake == Some(deadline) {
                        this.wake = None;
                        if window.is_visible() {
                            cx.notify();
                        }
                    }
                });
            });
            return;
        }
        cx.spawn_in(window, async move |weak, cx| {
            let delay = deadline.saturating_duration_since(Instant::now());
            cx.background_executor().timer(delay).await;
            let _ = weak.update_in(cx, |this, window, cx| {
                if this.wake == Some(deadline) {
                    this.wake = None;
                    if window.is_visible() {
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    fn draw(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(map) = Projection::new(bounds) else {
            return;
        };
        if !window.is_visible() || !window.content_mask().bounds.intersects(&bounds) {
            self.last = None;
            return;
        }
        let start = Instant::now();
        let dt = self
            .last
            .replace(start)
            .map_or(0., |prev| start.saturating_duration_since(prev).as_secs_f32());
        let config = self.settings;
        let size = map.dimensions();
        let pointer = if config.interactive
            && window.is_window_hovered()
            && window.content_mask().bounds.contains(&window.mouse_position())
        {
            map.local(window.mouse_position())
        } else {
            None
        };
        let world = self
            .world
            .get_or_insert_with(|| Sim::new(size, config.line, config.climate));
        world.panel_right = config.panel_right;
        world.collect(window);
        world.tick(size, dt, config.climate, config.effects, config.busy, pointer);
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            world.frame(
                &mut Painter::new(canvas::Canvas::Ui(window, cx), map),
                config.effects,
            );
        });
        self.frames = self.frames.wrapping_add(1);
        let period = if config.effects {
            Duration::from_secs_f64(1. / f64::from(config.fps))
        } else if world.pending() {
            Duration::from_millis(45)
        } else {
            // Still themes only need a new clock sample at the next minute.
            Duration::from_secs(60 - chrono::Utc::now().timestamp().rem_euclid(60) as u64)
        };
        let deadline = if config.effects {
            // Accumulate deadlines against the animation clock, not the
            // previous presentation. A missed vblank must not lower the
            // steady-state frame rate or trigger a catch-up loop.
            let now = Instant::now();
            let next = self
                .target
                .map(|last| last + period)
                .filter(|at| *at > now && *at <= start + period + period / 2)
                .unwrap_or(start + period);
            self.target = Some(next);
            let lead = window
                .refresh_interval(cx)
                .unwrap_or(Duration::from_micros(16_667))
                .min(period)
                / 2;
            next - lead
        } else {
            self.target = None;
            start + period
        };
        self.schedule(deadline, window, cx);
    }
}

impl Render for Background {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let weak = cx.weak_entity();
        canvas(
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

fn panel_right(air: &Value, preview: bool, width: f32) -> Option<f32> {
    if preview {
        return None;
    }
    let ratio = air["panelRight"].as_f64()? as f32;
    (ratio > 0.5 && width * (1. - ratio) >= 128.).then_some(ratio)
}

/// One independent, clipped canvas per window and role. A parent redraw
/// reuses the existing simulation and image atlas.
pub fn layer(
    theme: &str,
    atmosphere: &Value,
    effects: bool,
    preview: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let key = (window.window_handle().window_id(), preview);
    let Some(line) = Line::from_theme(theme) else {
        cx.default_global::<Scenes>().0.remove(&key);
        return div().absolute().inset_0().into_any_element();
    };
    let settings = Settings {
        line,
        climate: Climate::from_value(line, atmosphere),
        effects: effects && !cx.reduce_motion(),
        interactive: atmosphere["interactive"].as_bool().unwrap_or(!preview),
        busy: atmosphere["busy"] == true,
        panel_right: panel_right(atmosphere, preview, f32::from(window.viewport_size().width)),
        fps: atmosphere["fps"]
            .as_u64()
            .unwrap_or(if preview { 24 } else { 30 })
            .clamp(1, 120) as u32,
    };
    let old = cx
        .try_global::<Scenes>()
        .and_then(|scenes| scenes.0.get(&key))
        .cloned();
    let view = if let Some(view) = old.filter(|v| v.read(cx).settings.line == line) {
        if view.read(cx).settings != settings {
            view.update(cx, |this, cx| {
                if this.settings.effects != settings.effects {
                    this.last = None;
                }
                this.wake = None;
                this.target = None;
                this.settings = settings;
                // A notify issued in the parent's render phase can miss the
                // child's cached subtree. Wake it after this paint completes.
                let weak = cx.weak_entity();
                window.on_next_frame(move |_, cx| {
                    let _ = weak.update(cx, |_, cx| cx.notify());
                });
            });
        }
        view
    } else {
        let view = cx.new(|cx| Background::new(key, settings, window, cx));
        cx.default_global::<Scenes>().0.insert(key, view.clone());
        view
    };
    view.cached(StyleRefinement::default().absolute().inset_0().size_full())
        .into_any_element()
}

/// Number of completed scene paints in this window's current layer.
pub fn frames(window: &Window, preview: bool, cx: &App) -> u64 {
    let slot = (window.window_handle().window_id(), preview);
    cx.try_global::<Scenes>()
        .and_then(|scenes| scenes.0.get(&slot))
        .map_or(0, |view| view.read(cx).frames)
}

/// Release the selected layer class on theme exit or when closing a preview.
pub fn clear(preview: bool, cx: &mut App) {
    if cx.try_global::<Scenes>().is_some() {
        cx.global_mut::<Scenes>()
            .0
            .retain(|(_, role), _| *role != preview);
    }
}
/// An independent tram timeline for a native desktop surface.
pub struct Railway {
    sim: Sim,
    line: Line,
}
impl Railway {
    pub fn new(theme: &str, air: &Value, w: f32, h: f32) -> Option<Self> {
        let line = Line::from_theme(theme)?;
        let bounds = gpui::Bounds::new(
            gpui::point(gpui::px(0.), gpui::px(0.)),
            gpui::size(gpui::px(w), gpui::px(h)),
        );
        Some(Self {
            sim: Sim::new(
                Projection::new(bounds)?.dimensions(),
                line,
                Climate::from_value(line, air),
            ),
            line,
        })
    }
    pub fn draw(
        &mut self,
        canvas: canvas::Canvas<'_>,
        bounds: Bounds<Pixels>,
        air: &Value,
        dt: f32,
        animated: bool,
    ) -> bool {
        let Some(map) = Projection::new(bounds) else {
            return false;
        };
        let pointer = map.local(canvas.mouse_position());
        self.sim.collect_images(drop);
        self.sim.tick(
            map.dimensions(),
            dt,
            Climate::from_value(self.line, air),
            animated,
            false,
            pointer,
        );
        self.sim.frame(&mut Painter::new(canvas, map), animated);
        self.sim.pending()
    }
}
