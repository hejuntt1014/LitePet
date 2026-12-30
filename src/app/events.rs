use super::*;
impl App {
    pub(super) fn event(&mut self, event: Event) -> Result<()> {
        match event {
            Event::Wake(page) => self.open_page(page)?,
            Event::Activate => match &self.panel {
                Some(panel) => {
                    panel.focus();
                    self.changed = true;
                }
                None => self.open_page("home")?,
            },
            Event::Power(change) => {
                if self.desktop.power.update(change) {
                    let inactive = self.desktop.power.paused();
                    self.wallpaper.suspend(inactive);
                    self.send("suspended", json!(inactive));
                }
            }
            Event::DisplaysChanged => self.wallpaper.refresh(),
            Event::WindowChanged => {
                if let Some(p) = &self.panel {
                    self.vault.prefs.window.record(p.hwnd());
                    self.send_frame();
                    self.dirty = true;
                    self.changed |= !p.minimized();
                }
            }
            Event::Scale(delta) => {
                self.vault.prefs.size =
                    (self.vault.prefs.size as i32 + delta.signum() * 8).clamp(64, 480) as u32;
                self.changed();
            }
            Event::Resize => {
                if let Some(player) = &self.player {
                    player.panel.resize();
                }
            }
            Event::Player(hwnd, msg) => self.player_msg(hwnd, &msg)?,
            Event::PlayerClose(hwnd) => {
                if self.player.as_ref().is_some_and(|p| p.panel.hwnd() == hwnd) {
                    self.finish_game()?;
                }
            }
            Event::Menu => {
                let action = self.desktop.menu(
                    self.vault.prefs.show,
                    self.pet.soul.asleep,
                    self.pet.soul.senses.timer.is_some(),
                    self.vault.prefs.wallpaper.enabled,
                    self.wallpaper.manual(),
                    self.vault.prefs.wallpaper.running() && self.vault.prefs.wallpaper.organizer,
                );
                match action {
                    1 => self.open_page("home")?,
                    2 => self.quick_open()?,
                    3 => self.open_page("studio")?,
                    4 => self.open_page("household")?,
                    5 => self.open_page("games")?,
                    6 => self.care("pat")?,
                    7 => self.care("feed")?,
                    8 => self.care("sleep")?,
                    9 => self.toggle_focus(),
                    10 => self.reset_position(),
                    11 => self.visible(!self.vault.prefs.show),
                    12 => self.open_page("settings")?,
                    13 => self.alive = false,
                    14 => self.open_page("chat")?,
                    15 => {
                        self.open_paste = true;
                        self.open_page("chat")?;
                    }
                    16 => self.open_page("gallery")?,
                    17 => self.open_page("themes")?,
                    18 => self.open_page("wallpaper")?,
                    19 if self.vault.prefs.wallpaper.enabled => {
                        self.wallpaper.toggle_pause();
                        self.changed = true;
                    }
                    19 | 20 => self.toggle_wallpaper(action == 19)?,
                    21 if self.vault.prefs.wallpaper.running() && self.vault.prefs.wallpaper.organizer => {
                        self.desk_request(crate::wallpaper::Request::Disable)?
                    }
                    21 | 22 => {
                        self.wall_tab = Some(if action == 21 { "organizer" } else { "weather" });
                        self.open_page("wallpaper")?;
                    }
                    _ => {}
                }
            }
            Event::Quit => self.alive = false,
            Event::Close => {
                if self.pending.is_some_and(|(_, s)| s == Source::Attachment) {
                    self.stop_turn();
                }
                if let Some(p) = &self.panel {
                    self.vault.prefs.window.record(p.hwnd());
                }
                self.panel = None;
                self.offer = None;
                self.transcript.clear();
                if self.player.is_none() {
                    let fx = self.games.close();
                    self.game_effects(fx)?;
                }
                self.flush()?;
            }
            Event::Pointer(hwnd, mouse, x, y) => self.pointer(hwnd, mouse, x, y)?,
            Event::Notify => {
                self.desktop.notify();
                self.wallpaper.shell_changed();
            }
            Event::Command(msg) => self.command(msg)?,
            Event::Drop(paths) => {
                self.offer = Some((Uuid::new_v4().to_string(), senses::DropOffer::new(paths)?));
                self.open_page("chat")?;
            }
        }
        Ok(())
    }
    pub(super) fn reset_position(&mut self) {
        self.stop_play();
        self.motion.ground.reset(None);
        self.vault.prefs.spot = None;
        self.motion.spot = None;
        self.visible(true);
    }
    pub(super) fn visible(&mut self, show: bool) {
        if !show {
            self.quick = None;
            self.interrupt_background();
            self.stop_play();
            self.sensors = Default::default();
            self.remember_position();
        }
        if self.vault.prefs.show != show {
            self.vault.prefs.show = show;
            self.update_quality();
            if !show {
                self.motion.silence();
            }
        }
        self.changed();
    }
    pub(super) fn quick_open(&mut self) -> Result<()> {
        if let Some(q) = &self.quick {
            q.focus();
            return Ok(());
        }
        let Some(anchor) = self.anchor() else {
            return self.open_page("chat");
        };
        self.stop_play();
        self.motion.silence();
        self.motion.hover.dismiss();
        let busy = self.pending.is_some() && !self.background_turn();
        self.quick = Some(native::Quick::open(
            &self.vault.home,
            anchor,
            &self.pet.soul.persona.name,
            self.views.chat_ready,
            busy,
        )?);
        Ok(())
    }
    pub(super) fn quick_tick(&mut self) -> Result<()> {
        let Some(anchor) = self.anchor() else {
            self.quick = None;
            return Ok(());
        };
        let busy = self.pending.is_some() && !self.background_turn();
        let Some(q) = &mut self.quick else { return Ok(()) };
        q.update(anchor, self.views.chat_ready, busy);
        let Some(action) = q.poll() else { return Ok(()) };
        use native::QuickAction::*;
        match action {
            Send(text) => {
                self.turn(agent::chat_message(&text)?, Source::Owner)?;
                self.quick = None;
                self.say("让我想想～", "chat");
            }
            Close => self.quick = None,
            History => self.open_page("chat")?,
            Settings => self.open_page("settings")?,
        }
        Ok(())
    }
    pub(super) fn toggle_focus(&mut self) {
        let fx = self.pet.soul.senses.toggle(now());
        self.observe(fx);
        self.changed();
    }
}
