use super::*;
use image::RgbaImage;
use std::collections::HashMap;
use windows_sys::Win32::Foundation::HWND;

struct Bubble {
    art: RgbaImage,
    page: String,
    until: Instant,
    fresh: bool,
}
struct Drag {
    target: HWND,
    start: (i32, i32),
    moved: bool,
    offset: (f32, f32),
}
struct Friend {
    layer: native::Layer,
    feet: (f32, f32),
    key: u64,
}

#[derive(Default)]
pub(super) struct Motion {
    pub ground: Playground,
    pub hd: Option<hd::Hd>,
    source: hd::FrameSource,
    runner: Option<behavior::Runner>,
    pub hover: native::Hover,
    friends: HashMap<String, Friend>,
    drag: Option<Drag>,
    tip: Option<Bubble>,
    beat: Option<(String, Instant)>,
    pub spot: Option<[i32; 2]>,
    pose: String,
    since: f32,
    clock: f32,
    prev: Option<(u32, bool, i32)>,
    cache: HashMap<(String, u32, bool), RgbaImage>,
    cache_w: i32,
}
impl Motion {
    pub fn silence(&mut self) {
        self.tip = None;
    }
    pub fn performing(&self) -> bool {
        self.runner.is_some()
    }
    pub fn refresh(&mut self) {
        self.prev = None;
        self.cache.clear()
    }
    fn hide(&mut self, desktop: &mut Desktop, interactive: bool, animating: bool) {
        self.hover.dismiss();
        desktop.main.hide();
        desktop.tip.hide();
        for member in self.friends.values_mut() {
            member.layer.hide();
        }
        desktop.rate(if animating {
            16
        } else if interactive {
            48
        } else {
            180
        });
    }
    fn bubble(&mut self, desktop: &mut Desktop, point: (i32, i32), top: i32, now: Instant) -> Result<()> {
        if self.tip.as_ref().is_some_and(|tip| tip.until <= now) {
            self.tip = None
        }
        if let Some(tip) = &mut self.tip {
            let (cx, bottom) = point;
            let work = native::work_area(cx, bottom - 2);
            let (w, h) = (tip.art.width() as i32, tip.art.height() as i32);
            let x = (cx - w / 2).clamp(work.left, (work.right - w).max(work.left));
            let y = if top - h - 3 < work.top {
                (bottom + 4).min(work.bottom - h)
            } else {
                top - h - 3
            };
            if tip.fresh {
                desktop.tip.paint(&tip.art, x, y, None)?;
                tip.fresh = false;
            } else {
                desktop.tip.position(x, y);
            }
        } else {
            desktop.tip.hide();
        }
        Ok(())
    }
}
impl App {
    pub(super) fn show_timer(&mut self, time: i64) {
        if self.motion.tip.as_ref().is_none_or(|tip| tip.page == "timer")
            && let Some(label) = self.pet.soul.senses.label(time)
        {
            self.say(&label, "timer");
        } else if self.motion.tip.as_ref().is_some_and(|tip| tip.page == "timer")
            && self.pet.soul.senses.timer.is_none()
        {
            self.motion.tip = None;
        }
    }
    pub(super) fn remember_position(&mut self) {
        if self.motion.spot.is_some() {
            self.vault.prefs.spot = self.motion.spot;
        }
    }
    pub(super) fn update_quality(&mut self) {
        self.motion.source = hd::FrameSource::default();
        self.motion.hd = (self.vault.prefs.show && self.vault.prefs.hd)
            .then(|| hd::Hd::start(&self.vault.home.join("cache"), &self.pet.book));
        self.motion.refresh();
    }
    pub(super) fn refresh_book(&mut self) -> Result<()> {
        self.pet.refresh()?;
        self.motion.ground.art_changed();
        self.update_quality();
        self.vault.card(&self.pet)?;
        self.reload_preview()?;
        self.changed();
        Ok(())
    }
    pub(super) fn stop_play(&mut self) {
        self.motion.runner = None;
        self.motion.beat = None;
        self.motion.ground.action("stop", &self.vault.prefs.play);
    }
    pub(super) fn say(&mut self, text: &str, page: &str) {
        if !self.vault.prefs.bubble || text.trim().is_empty() {
            return;
        }
        let mut text = text.trim().replace(['\n', '\r'], " ");
        if text.chars().count() > 64 {
            text = clip(&text, 63) + "…";
        }
        let Ok(art) = native::balloon(&text, native::dpi(self.desktop.main.hwnd)) else {
            return;
        };
        let until = Instant::now() + Duration::from_millis(4400 + (text.chars().count() as u64) * 108);
        self.motion.tip = Some(Bubble {
            art,
            until,
            page: page.into(),
            fresh: true,
        });
    }
    pub(super) fn emote(&mut self, id: &str, ms: u64) {
        if id.is_empty() {
            return;
        }
        self.motion.beat = Some((id.to_owned(), Instant::now() + Duration::from_millis(ms)));
        self.motion.since = 0.;
    }
    pub(super) fn play(&mut self, id: &str, manual: bool) -> Result<()> {
        if id.is_empty() {
            return Ok(());
        }
        if let Some(game) = id.strip_prefix("game:") {
            if let Some(say) = self.games.invite(&self.pet.soul.games, &json!(game)) {
                self.say(&say, "games");
                self.changed = true;
            }
            return Ok(());
        }
        if manual {
            self.pet.soul.asleep = false;
        }
        let soul = &self.pet.soul;
        let partner = soul.household.visible().first().cloned();
        if soul.routines.get(id).is_some() || soul.evolution.has_motion(id) {
            let run = if soul.routines.get(id).is_some() {
                soul.routines.start(id, partner.as_deref())?
            } else {
                soul.routines.start_move(id, partner.as_deref())?
            };
            self.stop_play();
            self.motion.runner = Some(run);
        } else {
            ensure!(
                !soul.evolution.needs_companion(id) || partner.is_some(),
                "请先让小伙伴来到桌面"
            );
            if !manual && self.motion.ground.try_action(id, &self.vault.prefs.play) {
                return Ok(());
            }
            ensure!(self.pet.book.0.contains_key(id), "当前造型还没有这个动作");
            self.emote(id, if manual { 3100 } else { 1900 });
        }
        Ok(())
    }
    pub(super) fn animate(&mut self, t: Instant, dt: f32) -> Result<()> {
        let interactive = self.vault.prefs.wallpaper.interactive && self.wallpaper.accepts_pointer();
        if !self.vault.prefs.show || self.sensors.quiet || self.desktop.power.paused() {
            self.motion
                .hide(&mut self.desktop, interactive, self.wallpaper.native_animating());
            return Ok(());
        }
        let dpi = native::dpi(self.desktop.main.hwnd);
        let width = (self.vault.prefs.size as i32 * dpi as i32 / 96).clamp(54, 960);
        let height = (width * art::H as i32) / art::W as i32;
        let m = &mut self.motion;
        let soul = &mut self.pet.soul;
        let prefs = &self.vault.prefs.play;
        let book = &self.pet.book;
        m.clock += dt;
        if m.beat.as_ref().is_some_and(|(_, end)| *end <= t) {
            m.beat = None;
        }
        let mut routine = behavior::Frame::default();
        if let Some(runner) = m.runner.as_mut() {
            let stage = behavior::Stage {
                playground: &mut m.ground,
                prefs,
                house: &mut soul.household,
                width: width as f32,
                allow_drawing: self.vault.can_draw() && self.views.image_ready,
                evolution: &mut soul.evolution,
                book,
            };
            match runner.play(dt, stage) {
                Ok(Some(frame)) => routine = frame,
                Ok(None) => {
                    m.runner = None;
                    self.dirty = true;
                }
                Err(err) => {
                    m.runner = None;
                    return Err(err);
                }
            }
        }
        let busy = m.hover.active()
            || self.quick.is_some()
            || m.runner.is_some()
            || m.beat.is_some()
            || soul.asleep
            || self.pending.is_some()
            || self.games.playing()
            || m.drag.is_some();
        let place = m.ground.tick(t, prefs, book, width, height, busy);
        if place.hidden || self.sensors.quiet {
            m.hide(&mut self.desktop, interactive, self.wallpaper.native_animating());
            return Ok(());
        }
        let moving = place.moving || busy || m.ground.busy() || !m.friends.is_empty();
        self.desktop.rate(if moving || self.wallpaper.native_animating() {
            16
        } else {
            48
        });
        let pose = if !routine.pose.is_empty() {
            Some(routine.pose.as_str())
        } else {
            place
                .pose
                .or_else(|| m.beat.as_ref().map(|(id, _)| id.as_str()))
                .or(if soul.asleep {
                    Some("sit")
                } else if self.pending.is_some() {
                    Some("think")
                } else {
                    self.sensors.pose()
                })
        }
        .unwrap_or("idle");
        let id = book.actual(pose);
        if id != m.pose {
            m.pose = id.to_string();
            m.since = 0.;
            m.prev = None;
        } else {
            m.since += dt
        }
        let clip = &book.0[id];
        let frame_time = match id {
            "idle" => 0.25,
            "left" | "right" | "climb" => 0.104,
            "typing" | "spin" | "dance" => 0.113,
            "wave" => 0.175,
            _ => 0.162,
        };
        let idx = if soul.asleep && m.beat.is_none() && place.pose.is_none() {
            clip.len() - 1
        } else {
            routine
                .hold
                .or(place.hold)
                .unwrap_or((m.since / (frame_time * place.pace.max(0.1))) as u32)
                % clip.len()
        };
        let flip = routine.left.unwrap_or(place.flip);
        let x = place.x + routine.offset[0].round() as i32;
        let y = place.y + routine.offset[1].round() as i32;
        if !place.moving && !m.ground.busy() && m.drag.is_none() {
            m.spot = Some(m.ground.spot());
        }
        let signature = (idx, flip, width);
        if m.prev != Some(signature) || place.clip.is_some() {
            if m.cache_w != width || m.cache.len() > (14_000_000 / (width * height * 4)).max(6) as usize {
                m.cache.clear();
                m.cache_w = width;
            }
            let frame = m.cache.entry((id.into(), idx, flip)).or_insert_with(|| {
                let original = m.source.frame(m.hd.as_mut(), id, clip, idx, width as u32);
                let mut out = art::resize(&original, width as u32, height as u32);
                if flip {
                    image::imageops::flip_horizontal_in_place(&mut out)
                }
                out
            });
            self.desktop.main.paint(frame, x, y, place.clip)?;
            m.prev = place.clip.is_none().then_some(signature);
        } else {
            self.desktop.main.position(x, y)
        }
        let (ledges, bounds, body, ground) = m.ground.scene();
        let (_, body_height) = m.ground.body_size();
        soul.household.scene(ledges, bounds, body, ground);
        let frames: Vec<household::Frame> = soul.household.frames(
            &self.pet.dir,
            (m.clock * 1000.) as u64,
            width as f32,
            place.moving,
            soul.asleep,
        );
        m.friends.retain(|id, _| frames.iter().any(|f| &f.id == id));
        for frame in frames {
            use std::hash::{DefaultHasher, Hasher};
            let w = frame.width.round().clamp(14., 840.) as u32;
            let h = (w * frame.image.height() / frame.image.width().max(1)).clamp(12, 920);
            let feet = (
                x as f32 + width as f32 * 0.5 + frame.dx,
                body.y + frame.dy + routine.offset[1],
            );
            let left = feet.0.round() as i32 - w as i32 / 2;
            let top = feet.1.round() as i32 - (h * 201 / 208) as i32;
            let friend = match m.friends.entry(frame.id) {
                std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::hash_map::Entry::Vacant(v) => v.insert(Friend {
                    layer: native::Layer::new(&self.desktop.class, "LitePet · Friend")?,
                    feet,
                    key: 0,
                }),
            };
            let mut state = DefaultHasher::new();
            state.write(frame.image.as_raw());
            state.write_u32(w);
            let key = state.finish();
            if key != friend.key {
                friend
                    .layer
                    .paint(&art::resize(&frame.image, w, h), left, top, None)?;
                friend.key = key;
            } else {
                friend.layer.position(left, top)
            }
            friend.feet = feet;
        }
        let top = body.y.round() as i32 - body_height.round() as i32;
        let rub = if m.drag.is_none() && self.quick.is_none() && !place.moving {
            m.hover.tick(
                &self.desktop,
                t,
                [x + width / 2, top],
                body_height,
                m.tip.is_none() && !self.games.playing(),
            )?
        } else {
            m.hover.dismiss();
            false
        };
        m.bubble(&mut self.desktop, (x + width / 2, body.y.round() as i32), top, t)?;
        if rub {
            self.care("pat")?;
        }
        if let Some(text) = place.bubble
            && !self.games.playing()
        {
            self.say(text, "home");
        }
        match place.event {
            Some("thrown") => {
                self.habit(Some(On::Thrown));
            }
            Some("cursor_rest") => {
                self.habit(Some(On::CursorRest));
            }
            Some("played") => self.find_treat(0.25),
            _ => {}
        }
        Ok(())
    }
    pub(super) fn pointer(&mut self, hwnd: HWND, action: native::Mouse, x: i32, y: i32) -> Result<()> {
        use native::Mouse::*;
        if let Some(index) = self.motion.hover.hit(hwnd) {
            if matches!(action, Up) {
                self.motion.hover.dismiss();
                match index {
                    0 => self.quick_open()?,
                    1 => self.care("feed")?,
                    2 => self.open_page("chat")?,
                    _ => self.event(Event::Menu)?,
                }
            }
            return Ok(());
        }
        let friend = self
            .motion
            .friends
            .iter()
            .find(|(_, f)| f.layer.hwnd == hwnd)
            .map(|(id, f)| (id.clone(), f.feet));
        match action {
            Double => {
                self.motion.drag = None;
                if friend.is_some() {
                    self.open_page("household")?;
                } else {
                    self.quick_open()?;
                }
            }
            Down => {
                let offset = friend
                    .map(|(_, p)| (p.0 - x as f32, p.1 - y as f32))
                    .unwrap_or_default();
                self.motion.drag = Some(Drag {
                    target: hwnd,
                    start: (x, y),
                    moved: false,
                    offset,
                });
            }
            Move => {
                if let Some(d) = &mut self.motion.drag
                    && d.target == hwnd
                {
                    if hwnd == self.desktop.tip.hwnd {
                        return Ok(());
                    }
                    if !d.moved && ((d.start.0 - x).abs() + (d.start.1 - y).abs()) > 5 {
                        d.moved = true;
                        if friend.is_none() {
                            self.motion.runner = None;
                            self.motion.ground.drag_begin(d.start.0, d.start.1);
                        }
                    }
                    if d.moved {
                        if let Some((id, _)) = friend {
                            self.pet.soul.household.drag(
                                &id,
                                x as f32 + d.offset.0,
                                y as f32 + d.offset.1,
                                true,
                            );
                        } else {
                            self.motion.ground.drag_move(x, y);
                        }
                    }
                }
            }
            Up => {
                let Some(d) = self.motion.drag.take().filter(|d| d.target == hwnd) else {
                    return Ok(());
                };
                if hwnd == self.desktop.tip.hwnd {
                    if let Some(b) = self.motion.tip.take() {
                        self.open_page(if b.page == "timer" { "time" } else { &b.page })?;
                    }
                } else if let Some((id, _)) = friend {
                    if d.moved {
                        self.pet.soul.household.drag(
                            &id,
                            x as f32 + d.offset.0,
                            y as f32 + d.offset.1,
                            false,
                        );
                    } else {
                        self.pet.soul.household.pat(&id);
                    }
                    self.changed();
                } else if d.moved {
                    self.motion.ground.drag_end(x, y);
                } else {
                    self.care(
                        if y < self.motion.ground.scene().2.y as i32
                            - (self.motion.ground.body_size().1 * 0.54) as i32
                        {
                            "pat"
                        } else {
                            "poke"
                        },
                    )?;
                }
            }
        }
        Ok(())
    }
}
