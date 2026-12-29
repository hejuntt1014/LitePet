//! Isolated real-window pass. The QA profile has no saved credentials, startup
//! link, Explorer host, network calls or in-process user input.
use super::game_smoke::GameSmoke;
use super::*;

pub(super) struct Smoke {
    start: Instant,
    list: Vec<Case>,
    index: usize,
    phase: Phase,
    games: GameSmoke,
}

#[derive(Clone, Copy)]
struct Case {
    name: &'static str,
    page: &'static str,
    action: &'static str,
}
enum Phase {
    Start,
    Settling(Instant),
    Waiting,
}

impl Default for Smoke {
    fn default() -> Self {
        let mut list = Vec::new();
        let step = |name, page, action| Case { name, page, action };
        list.push(step("home", "home", ""));
        list.push(step("rapid-navigation", "home", "rapid"));
        list.push(step("pet-on", "home", "click:home.option.show"));
        list.push(step("pet-off", "home", "click:home.option.show"));
        list.push(step("home-more", "home", "scroll"));
        list.push(step("quick-open", "home", "key:ctrl-k"));
        list.push(step("dismiss", "home", "key:escape"));
        list.push(step("question", "home", "question"));
        list.push(step("question-tab", "home", "key:tab"));
        list.push(step("question-enter", "home", "key:enter"));
        for page in [
            "chat",
            "themes",
            "wallpaper",
            "studio",
            "household",
            "memory",
            "time",
            "games",
            "settings",
            "brain",
            "evolution",
            "habits",
            "gallery",
            "persona",
        ] {
            list.push(step(page, page, if page == "chat" { "type" } else { "" }));
            match page {
                "wallpaper" => {
                    list.push(step("preview", "wallpaper", "click:wall-enlarge"));
                    list.push(step("preview-exit", "wallpaper", "key:escape"));
                    if std::env::args().any(|s| s == "--exercise-wallpaper") {
                        list.push(step("wall-on", "wallpaper", "click:wall-power"));
                        list.push(step("wall-pause", "wallpaper", "click:wall-pause"));
                        list.push(step("wall-resume", "wallpaper", "click:wall-pause"));
                        list.push(step("wall-off", "wallpaper", "click:wall-power"));
                    }
                    list.push(step("weather", "wallpaper", "click:wall-pane-weather"));
                    list.push(step("weather-example", "wallpaper", "weather-example"));
                    list.push(step("weather-results","wallpaper","search-sample"));
                    list.push(step("weather-dismiss","wallpaper","key:escape"));
                    list.push(step("organizer", "wallpaper", "click:wall-pane-organizer"));
                }
                "settings" => {
                    list.push(step("settings-more", "settings", "scroll"));
                    list.push(step("settings-start", "settings", "top"));
                    list.push(step("settings-desktop", "settings", "click:settings.tab.desktop"));
                    list.push(step("settings-privacy", "settings", "click:settings.tab.brain"));
                    list.push(step("settings-about", "settings", "click:settings.tab.about"));
                }
                "studio" => list.push(step("studio-more", "studio", "scroll")),
                _ => {}
            }
        }
        list.push(step("chat-draft", "chat", "check"));
        list.push(step("compact", "home", "key:ctrl-b"));
        list.push(step("rail", "home", "key:ctrl-b"));
        list.push(step("small-home", "home", "size:small"));
        list.push(step("small-wallpaper", "wallpaper", ""));
        list.push(step("small-studio", "studio", ""));
        list.push(step("small-settings", "settings", ""));
        list.push(step("wide-wallpaper", "wallpaper", "size:wide"));
        list.push(step("restore", "home", "size:normal"));
        if !std::env::args().any(|s| s == "--quick-smoke") {
            for id in [
                "default",
                "paper",
                "terminal",
                "spring",
                "summer",
                "autumn",
                "winter",
                "frost",
                "kawaii",
                "xiaoke",
                "abyss",
                "cloud-post",
                "sea-train",
                "sea-train-night",
                "star-train",
                "pink",
            ] {
                list.push(step(id, "home", "theme"));
                if id=="frost"{list.push(step("creation","studio",""));}
                if id=="star-train"{list.push(step("night-appearance","themes",""));}
            }
        }
        Self {
            start: Instant::now(),
            index: 0,
            phase: Phase::Start,
            list,
            games: GameSmoke::default(),
        }
    }
}

impl App {
    pub(super) fn smoke_tick(&mut self) -> Result<()> {
        let Some(q) = self.smoke.as_ref() else {
            return Ok(());
        };
        ensure!(
            q.start.elapsed() < Duration::from_secs(320),
            "UI did not finish step {}",
            q.index
        );
        let Some(control) = self.panel.as_ref() else {
            bail!("native window exited during smoke")
        };
        if !control.ready {
            return Ok(());
        }
        let Some(&case) = q.list.get(q.index) else {
            if !std::env::args().any(|s| s == "--panel-only") {
                let mut games = std::mem::take(&mut self.smoke.as_mut().unwrap().games);
                let done = games.step(self)?;
                self.smoke.as_mut().unwrap().games = games;
                if !done {
                    return Ok(());
                }
            }
            ensure!(self.player.is_none() && !self.games.playing(), "game still open");
            ensure!(!self.vault.prefs.show, "desktop pet enabled unexpectedly");
            ensure!(
                self.vault.prefs.theme == "pink",
                "control window failed to persist final theme"
            );
            ensure!(
                self.vault.prefs.wallpaper.enabled && !self.vault.prefs.wallpaper.organizer,
                "preview changed desktop wallpaper"
            );
            println!(
                "LITEPET_SMOKE_OK {} pages and states",
                self.smoke.as_ref().unwrap().index
            );
            self.alive = false;
            return Ok(());
        };
        match q.phase {
            Phase::Start => {
                if control.page != case.page {
                    self.command(json!({"action":"page","page":case.page}))?;
                }
                if case.action == "theme" {
                    self.set_theme(&json!({"theme":case.name,"effects":true}))?;
                }
                let delay = if case.name.ends_with("train") || case.name == "sea-train-night" {
                    3300
                } else if case.action == "theme" {
                    1250
                } else {
                    370
                };
                self.smoke.as_mut().unwrap().phase =
                    Phase::Settling(Instant::now() + Duration::from_millis(delay));
            }
            Phase::Settling(at) if Instant::now() >= at => {
                let data = json!({"index":q.index,"case":case.name,"check":case.action});
                self.smoke.as_mut().unwrap().phase = Phase::Waiting;
                self.send("qa", data);
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn smoke_ack(&mut self, msg: &Value) -> Result<()> {
        let Some(q) = self.smoke.as_mut() else {
            return Ok(());
        };
        if msg["gameSmoke"] == true {
            return q.games.ack(msg, self.player.as_ref());
        }
        let case = q.list[q.index];
        ensure!(
            msg["step"] == q.index && msg["page"] == case.page,
            "unexpected page for {} ({})",
            case.name,
            msg["page"]
        );
        ensure!(msg["error"].is_null(), "{}: {}", case.name, msg["error"]);
        if case.action == "theme" {
            ensure!(msg["theme"] == case.name, "wrong palette for {}", case.name);
        }
        println!("native {} {} {}", q.index, case.name, msg["info"]);
        q.index += 1;
        q.phase = Phase::Start;
        Ok(())
    }
}
