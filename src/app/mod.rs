mod activity;
mod brain;
mod commands;
mod events;
#[cfg(debug_assertions)]
mod game_smoke;
mod library;
#[cfg(test)]
mod measurement;
mod motion;
mod player;
mod preferences;
mod reflection;
#[cfg(debug_assertions)]
mod smoke;
#[cfg(test)]
mod tests;
mod view;
use crate::{
    agent::{self, Source},
    behavior, evolution, games, hd, household,
    native::{self, Control, Desktop, Event},
    packages,
    playground::Playground,
    provider::{self, Purpose},
    senses,
    store::{self, Pet, Vault, now},
    studio::Studio,
};
use anyhow::{Context, Result, bail, ensure};
use chrono::{Local, Timelike};
use litepet_core::{
    art,
    brain::clip,
    habits::Moment,
    life::{Fed, Poked, Treat, level_name},
    roam::Rng,
    rules::{MoveRule, On},
};
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::{
    path::PathBuf,
    sync::mpsc::{Receiver, Sender, channel},
    time::{Duration, Instant},
};
use uuid::Uuid;

type Update = Box<dyn FnOnce(&mut App) -> Result<()> + Send>;
pub struct App {
    desktop: Desktop,
    wallpaper: crate::wallpaper::Wallpaper,
    weather: crate::weather::Weather,
    wall_tab: Option<&'static str>,
    panel: Option<Control>,
    player: Option<native::Player>,
    quick: Option<native::Quick>,
    open_paste: bool,
    vault: Vault,
    pet: Pet,
    studio: Studio,
    games: games::Runtime,
    sensors: senses::Runtime,
    motion: motion::Motion,
    tx: Sender<Update>,
    rx: Receiver<Update>,
    views: view::Views,
    pending: Option<(u64, Source)>,
    seq: u64,
    drawing: bool,
    testing: bool,
    turn_live: Option<Arc<AtomicBool>>,
    active_seconds: u64,
    chat_error: String,
    transcript: Vec<Value>,
    offer: Option<(String, senses::DropOffer)>,
    catalog: Vec<packages::Entry>,
    catalog_busy: bool,
    backing_up: bool,
    installing: Option<String>,
    gallery_activation: Option<library::Activation>,
    rng: Rng,
    dirty: bool,
    changed: bool,
    alive: bool,
    last_second: i64,
    last_poll: Instant,
    last_frame: Instant,
    last_flush: Instant,
    day: String,
    at_level: usize,
    #[cfg(debug_assertions)]
    smoke: Option<smoke::Smoke>,
}
impl App {
    pub fn open(home: PathBuf, desktop: Desktop, _smoke: bool) -> Result<Self> {
        let studio = Studio::open(home.join("studio"))?;
        let (vault, pet) = Vault::open(home)?;
        let (tx, rx) = channel();
        let mut app = Self {
            desktop,
            wallpaper: Default::default(),
            weather: Default::default(),
            wall_tab: None,
            panel: None,
            player: None,
            quick: None,
            open_paste: false,
            at_level: pet.soul.vitals.level(),
            vault,
            pet,
            studio,
            games: Default::default(),
            sensors: Default::default(),
            motion: motion::Motion::default(),
            tx,
            rx,
            views: Default::default(),
            pending: None,
            seq: 0,
            drawing: false,
            testing: false,
            turn_live: None,
            active_seconds: 0,
            chat_error: String::new(),
            transcript: vec![],
            offer: None,
            catalog: vec![],
            catalog_busy: false,
            backing_up: false,
            installing: None,
            gallery_activation: None,
            rng: Default::default(),
            dirty: false,
            changed: true,
            alive: true,
            last_second: 0,
            last_poll: Instant::now(),
            last_frame: Instant::now(),
            last_flush: Instant::now(),
            day: Local::now().format("%F").to_string(),
            #[cfg(debug_assertions)]
            smoke: _smoke.then(smoke::Smoke::default),
        };
        #[cfg(debug_assertions)]
        if _smoke {
            app.vault.prefs.ai = false;
            let folder = app.vault.home.join("example-desktop");
            std::fs::create_dir_all(&folder)?;
            app.wallpaper = crate::wallpaper::Wallpaper::isolated(folder);
        }
        app.update_weather(Instant::now(), true);
        app.enter_pet()?;
        if app.vault.recovered {
            app.desktop
                .notify_line("上次使用的宠物暂时无法打开。当前是小可酱，自主绘图已关闭。");
        }
        Ok(app)
    }
    fn enter_pet(&mut self) -> Result<()> {
        self.quick = None;
        self.open_paste = false;
        self.stop_turn();
        self.active_seconds = 0;
        if self
            .pet
            .soul
            .check_screenshot_destination(&self.vault.prefs.chat.base)
        {
            self.changed();
        }
        self.at_level = self.pet.soul.vitals.level();
        self.transcript.clear();
        self.offer = None;
        self.chat_error.clear();
        self.sensors = Default::default();
        self.games.reset();
        self.motion = Default::default();
        self.motion.ground.reset(self.vault.prefs.spot);
        self.update_quality();
        self.views.refresh_credentials(&self.vault);
        self.reload_preview()?;
        self.changed = true;
        if self.vault.prefs.show && !self.pet.soul.asleep {
            self.emote("wave", 2000);
            if !self.habit(Some(On::Start)) && !self.quiet() {
                let message = if now() - self.pet.soul.created < 20 {
                    format!("我是{}！双击找我聊天，右键打开菜单。", self.pet.soul.persona.name)
                } else {
                    format!("{}，今天也一起加油吧～", self.pet.soul.persona.call_user)
                };
                self.say(&message, "home");
            }
        }
        Ok(())
    }
    fn quiet(&self) -> bool {
        self.vault.prefs.sleeping_hours(Local::now().hour()) || self.sensors.quiet
    }
    fn changed(&mut self) {
        self.changed = true;
        self.dirty = true;
    }
    fn flush(&mut self) -> Result<()> {
        self.studio.flush_edits()?;
        if let Some(p) = &self.panel {
            self.vault.prefs.window.record(p.hwnd());
        }
        self.pet.save()?;
        self.pet.soul.evolution.prune(&self.pet.dir);
        self.vault.save()?;
        self.dirty = false;
        self.last_flush = Instant::now();
        Ok(())
    }
    pub fn run(&mut self) -> Result<()> {
        while self.alive && native::process() {
            for event in native::drain() {
                if let Err(e) = self.event(event) {
                    #[cfg(debug_assertions)]
                    if self.smoke.is_some() {
                        return Err(e);
                    }
                    self.error(e);
                }
                if !self.alive {
                    break;
                }
            }
            if !self.alive {
                break;
            }
            while let Ok(update) = self.rx.try_recv() {
                if let Err(e) = update(self) {
                    self.error(e)
                }
            }
            if let Err(e) = self.tick() {
                #[cfg(debug_assertions)]
                if self.smoke.is_some() {
                    return Err(e);
                }
                self.error(e)
            }
            #[cfg(debug_assertions)]
            if self.smoke.is_some() {
                self.smoke_tick()?;
            }
        }
        self.remember_position();
        self.flush()
    }
    fn tick(&mut self) -> Result<()> {
        while let Some(event) = self.panel.as_ref().and_then(Control::poll) {
            self.event(event)?;
            if !self.alive {
                return Ok(());
            }
        }
        let tick = Instant::now();
        let dt = tick.saturating_duration_since(self.last_frame);
        if dt < Duration::from_millis(12) {
            // UI replies must not wait for the low-frequency idle sprite timer.
            return self.publish_changes();
        }
        self.last_frame = tick;
        let time = now();
        let active = self.vault.prefs.show && !self.desktop.power.paused();
        let enabled = active
            && !self.pet.soul.asleep
            && self.vault.can_report()
            && self.views.chat_ready
            && !self.vault.prefs.sleeping_hours(Local::now().hour());
        let effects = if active {
            self.sensors.tick(&mut self.pet.soul.senses, time, enabled)
        } else {
            let mut alarms = Vec::new();
            if self.last_second != time {
                self.sensors.alarms(&mut self.pet.soul.senses, time, &mut alarms);
            }
            alarms
        };
        if self.last_second != time && active && !self.sensors.quiet {
            self.sleep_tick();
        }
        for effect in effects {
            self.observe(effect)
        }
        if self.last_second != time {
            let elapsed = if self.last_second > 0 {
                (time - self.last_second).clamp(0, 5)
            } else {
                0
            };
            self.last_second = time;
            self.life(time, elapsed as u64)?;
        }
        if self.last_poll.elapsed() >= Duration::from_millis(240) {
            self.last_poll = tick;
            self.update_weather(tick, false);
            let effects = self.games.poll(&mut self.pet.soul.games, &self.pet.dir);
            self.game_effects(effects)?;
            if self.studio.poll() {
                self.changed = true;
            }
            let attempts = self.studio.take_attempts();
            if attempts > 0 {
                self.vault.count("draw", attempts.into())?;
            }
            if let Some(hd) = self.motion.hd.as_mut()
                && hd.poll()
            {
                self.motion.refresh();
                self.changed = true;
            }
            if self.dirty && self.last_flush.elapsed() > Duration::from_secs(4) {
                self.flush()?;
            }
        }
        if self.vault.prefs.wallpaper.running() && self.wallpaper.widgets.due(time) {
            let soul = &self.pet.soul;
            let widgets = &self.vault.prefs.wallpaper.widgets;
            let values = self.wallpaper.widgets.values(
                widgets,
                time,
                &soul.persona.name,
                &soul.vitals,
                soul.senses.label(time),
            );
            self.wallpaper.widget_values(values);
        }
        if self.wallpaper.update(
            &self.vault.home,
            &self.vault.prefs.wallpaper,
            &self.vault.prefs.theme,
            tick,
        ) {
            self.changed = true;
        }
        for request in self.wallpaper.take_requests() {
            self.desk_request(request)?;
        }
        self.animate(tick, dt.as_secs_f32().min(0.1))?;
        if self.player.is_some() {
            self.position_game()?;
        }
        if self.quick.is_some() {
            self.quick_tick()?;
        }
        self.publish_changes()
    }
    fn publish_changes(&mut self) -> Result<()> {
        if self.changed {
            self.changed = false;
            if self.panel.as_ref().is_some_and(|p| p.ready) {
                self.push_state()?;
            }
            if self.player.as_ref().is_some_and(|p| p.panel.ready) {
                self.push_game()?;
            }
        }
        Ok(())
    }
    fn error(&mut self, error: anyhow::Error) {
        #[cfg(debug_assertions)]
        eprintln!("{error:#}");
        let msg = clip(&format!("{error:#}"), 240);
        self.send("error", json!(msg));
        self.say(&clip(&msg, 46), "home");
        self.changed = true;
    }
    fn send(&self, event: &str, data: Value) {
        if let Some(p) = &self.panel {
            p.send(event, data)
        }
    }
    fn toast(&self, text: &str) {
        self.send("toast", json!(text))
    }
    fn work<T: Send + 'static>(
        &self,
        job: impl FnOnce() -> Result<T> + Send + 'static,
        finish: impl FnOnce(&mut Self, Result<T>) -> Result<()> + Send + 'static,
    ) {
        let tx = self.tx.clone();
        let hwnd = self.desktop.main.hwnd as isize;
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job))
                .unwrap_or_else(|_| Err(anyhow::anyhow!("后台任务意外中断，请重试")));
            if tx.send(Box::new(move |app| finish(app, result))).is_ok() {
                unsafe {
                    windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(hwnd as _, 0, 0, 0);
                }
            }
        });
    }
}
