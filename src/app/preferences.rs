use super::*;
impl App {
    pub(super) fn send_frame(&self) {
        if let Some(panel) = &self.panel {
            self.send(
                "frame",
                json!({
                    "maximized":panel.maximized(),
                    "compact":self.vault.prefs.window.compact
                }),
            );
        }
    }
    pub(super) fn desk_request(&mut self, request: crate::wallpaper::Request) -> Result<()> {
        use crate::wallpaper::Request;
        let mut opts = self.vault.prefs.wallpaper.clone();
        if !opts.running() || !opts.organizer {
            return Ok(());
        }
        match request {
            Request::Panel(weather) => {
                self.wall_tab = Some(if weather { "weather" } else { "organizer" });
                return self.open_page("wallpaper");
            }
            Request::StylesChanged => {
                self.changed |= self.panel.as_ref().is_some_and(|p| p.page == "wallpaper");
                return Ok(());
            }
            Request::Disable => opts.organizer = false,
            Request::Weather(msg) => {
                let w = &mut opts.weather;
                if let Some(mode) = msg["mode"].as_str() {
                    w.mode = mode.into();
                    if mode == "live" && w.place.is_none() {
                        w.auto_locate = true;
                    }
                }
                if let Some(season) = msg["season"].as_str() {
                    w.season = season.into();
                }
                if let Some(time) = msg["time"].as_str() {
                    w.time = time.into();
                }
            }
        }
        self.set_wallpaper(opts)?;
        if self.wall_tab.is_some() {
            self.open_page("wallpaper")?
        }
        Ok(())
    }
    fn panel_air(&self) -> Value {
        let p = &self.vault.prefs;
        if p.wallpaper.sync_weather && matches!(p.theme.as_str(), "sea-train" | "sea-train-night") {
            self.wallpaper.air().clone()
        } else {
            Value::Null
        }
    }
    pub(super) fn update_weather(&mut self, now: Instant, force: bool) {
        let settings = &self.vault.prefs.wallpaper;
        let active = settings.running() && !self.desktop.power.paused();
        if !self.weather.tick(&settings.weather, active, now) && !force {
            return;
        }
        let forecast = self.weather.status(&settings.weather);
        let season = self.wallpaper.season().to_owned();
        self.wallpaper.set_conditions(settings, &forecast);
        if self.panel.as_ref().is_some_and(|p| p.ready)
            && matches!(self.vault.prefs.theme.as_str(), "sea-train" | "sea-train-night")
        {
            if force || season != self.wallpaper.season() {
                self.apply_theme();
            } else {
                self.send("atmosphere", self.panel_air());
            }
        }
        self.changed = true;
    }
    pub(super) fn toggle_wallpaper(&mut self, enabled: bool) -> Result<()> {
        let mut opts = self.vault.prefs.wallpaper.clone();
        opts.enabled = enabled;
        self.set_wallpaper(opts)
    }
    pub(super) fn set_wallpaper(&mut self, options: crate::wallpaper::Options) -> Result<()> {
        options.validate()?;
        let previous = std::mem::replace(&mut self.vault.prefs.wallpaper, options);
        if let Err(err) = self.vault.save() {
            self.vault.prefs.wallpaper = previous;
            return Err(err);
        }
        let prefs = &self.vault.prefs.wallpaper;
        if previous.experimental_wgpu != prefs.experimental_wgpu {
            self.wallpaper.reset_renderer();
        }
        let sync = previous.sync_weather != prefs.sync_weather;
        if previous.groups != prefs.groups || previous.widgets != prefs.widgets {
            // Do not reload the main window's artwork for a group adjustment.
            self.wallpaper
                .set_conditions(prefs, &self.weather.status(&prefs.weather));
        }
        let preview = prefs.weather.uses_forecast()
            && (prefs.weather.place.is_some() || prefs.weather.locate_by_ip())
            && (previous.weather.place != prefs.weather.place
                || !previous.weather.uses_forecast()
                || previous.weather.locate_by_ip() != prefs.weather.locate_by_ip())
            && !prefs.enabled;
        if self.vault.prefs.wallpaper.running() {
            self.wallpaper.refresh();
        } else {
            self.wallpaper.stop();
        }
        self.update_weather(Instant::now(), sync);
        if preview {
            self.weather.refresh();
            self.update_weather(Instant::now(), false);
        }
        self.changed = true;
        Ok(())
    }
    pub(super) fn apply_theme(&self) {
        let p = &self.vault.prefs;
        if let Some(panel) = &self.panel {
            native::frame::dark_border(panel.hwnd(), crate::themes::is_dark(&p.theme));
        }
        let atmosphere = self.panel_air();
        self.send(
            "theme",
            json!({
                "theme":p.theme,
                "effects":p.effects,
                "transparency":p.transparency,
                "assets":crate::themes::palette(&p.theme),
                "atmosphere":atmosphere
            }),
        );
    }
    pub(super) fn set_theme(&mut self, msg: &Value) -> Result<()> {
        let theme = msg["theme"]
            .as_str()
            .filter(|name| crate::themes::valid(name))
            .context("请选择已安装的主题")?;
        let previous = self.vault.prefs.clone();
        if let Some(value) = msg["transparency"].as_u64() {
            self.vault.prefs.transparency = value.min(55) as u8;
        }
        self.vault.prefs.theme = theme.into();
        self.vault.prefs.effects = msg["effects"].as_bool().unwrap_or(true);
        if let Err(error) = self.vault.save() {
            self.vault.prefs = previous;
            self.apply_theme();
            return Err(error);
        }
        if previous.theme == theme && previous.effects == self.vault.prefs.effects {
            // Opacity changes need no scene textures or new animation clock.
            self.send("transparency", json!(self.vault.prefs.transparency));
        } else {
            self.apply_theme();
        }
        self.changed = true;
        Ok(())
    }
    pub(super) fn option(&mut self, msg: &Value) -> Result<()> {
        let key = msg["key"].as_str().context("请选择桌面选项")?;
        let value = &msg["value"];
        let enabled = value.as_bool().unwrap_or_default();
        match key {
            "show" => self.visible(enabled),
            "size" => {
                // Coalesce writes while dragging, as for Ctrl+wheel on the pet.
                self.vault.prefs.size = value.as_u64().unwrap_or(178).clamp(64, 480) as u32;
                self.changed();
                return Ok(());
            }
            "classic_art" => {
                ensure!(!self.drawing && !self.studio.busy(), "请等待当前绘图完成");
                self.pet.switch_art(enabled)?;
                self.stop_play();
                self.refresh_book()?;
            }
            "hd" => {
                self.vault.prefs.hd = enabled;
                self.update_quality();
            }
            "bubble" => {
                self.vault.prefs.bubble = enabled;
                if !enabled {
                    self.motion.silence();
                }
            }
            _ => {
                let mut config = json!(self.vault.prefs.play);
                ensure!(config[key].is_boolean() && value.is_boolean(), "未知桌面选项");
                config[key] = value.clone();
                self.stop_play();
                self.vault.prefs.play = serde_json::from_value(config)?;
                self.pet.soul.senses.prefs.quiet = self.vault.prefs.play.quiet;
            }
        }
        self.changed();
        self.flush()
    }
}
