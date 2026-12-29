use super::*;
use native::Player;
use windows_sys::Win32::Foundation::HWND;

fn stickers() -> Value {
    macro_rules! image {
        ($name:literal) => {
            store::uri(include_bytes!(concat!("../../assets/", $name, ".png")))
        };
    }
    json!({"head":image!("head"),"heart":image!("heart"),"paw":image!("paw"),"paws":image!("paws"),
        "silhouette":image!("silhouette"),"sparkles-gold":image!("sparkles-gold"),"sparkles-violet":image!("sparkles-violet")})
}

impl App {
    pub(super) fn anchor(&self) -> Option<[i32; 2]> {
        let (_, h) = self.motion.ground.body_size();
        let p = self.motion.ground.scene().2;
        (self.vault.prefs.show && !self.sensors.quiet && h > 0.)
            .then_some([p.x.round() as i32, (p.y - h).round() as i32])
    }
    pub(super) fn position_game(&mut self) -> Result<()> {
        if !self.games.playing() {
            self.player = None;
            self.changed = true;
            return Ok(());
        }
        let head = self.anchor();
        if let Some(p) = &mut self.player {
            p.follow(head, false);
            if let Some(reply) = self.games.inference_reply() {
                p.panel.send("gameInference", &reply);
            }
        }
        Ok(())
    }
    pub(super) fn focus_game(&mut self) {
        let head = self.anchor();
        if let Some(p) = &mut self.player {
            p.focus(head);
        }
    }
    pub(super) fn open_game(&mut self, msg: &Value) -> Result<()> {
        if self.player.is_some() {
            self.focus_game();
            return Ok(());
        }
        self.game_request(msg, false)?;
        let data = self.games.snapshot(&self.pet.soul.games);
        let game = &data["session"]["game"];
        let w = game["width"].as_u64().context("缺少游戏宽度")?;
        let h = game["height"].as_u64().context("缺少游戏高度")?;
        let mut window = match Player::new(&self.vault.home, w as u32, h as u32) {
            Ok(p) => p,
            Err(e) => {
                self.finish_game()?;
                return Err(e);
            }
        };
        self.quick = None;
        self.stop_play();
        self.motion.silence();
        window.follow(self.anchor(), true);
        self.player = Some(window);
        self.changed = true;
        Ok(())
    }
    pub(super) fn push_game(&mut self) -> Result<()> {
        let Some(p) = &mut self.player else { return Ok(()) };
        let mut state = p.state();
        let s = &self.pet.soul;
        state["player"] = true.into();
        state["page"] = "games".into();
        state["name"] = json!(s.persona.name);
        state["id"] = json!(self.pet.id);
        state["games"] = self.games.snapshot(&s.games);
        state["defaultHead"] = json!(self.pet.id == "xiaoke" && s.evolution.look_name() == "默认造型");
        if !p.stickers_sent {
            state["stickers"] = stickers();
            state["portrait"] = json!(self.pet.portrait);
            p.stickers_sent = true;
        }
        p.panel.send("state", &state);
        Ok(())
    }
    pub(super) fn finish_game(&mut self) -> Result<()> {
        self.player = None;
        let fx = self.games.close();
        self.game_effects(fx)?;
        self.changed();
        self.flush()
    }
    pub(super) fn player_msg(&mut self, hwnd: HWND, msg: &Value) -> Result<()> {
        let head = self.anchor();
        let Some(p) = self.player.as_mut().filter(|p| p.panel.hwnd() == hwnd) else {
            return Ok(());
        };
        match msg["action"].as_str().unwrap_or_default() {
            "ready" => {
                p.panel.ready = true;
                p.stickers_sent = false;
                p.panel.focus();
                self.changed = true;
            }
            "game.infer" => {
                if let Some(reply) = self.games.infer(&self.vault.home.join("cache"), msg) {
                    p.panel.send("gameInference", &reply);
                }
            }
            "game.document" => {
                if let Some(session) = msg["session"].as_str()
                    && let Some(offset) = msg["offset"].as_u64().and_then(|n| usize::try_from(n).ok())
                    && let Some(part) = self.games.page_part(session, offset)
                {
                    p.panel.send("gamePage", &part);
                }
            }
            "player.drag" => p.drag(head),
            "player.collapse" => p.collapse(head),
            "game.close" | "game.mounted" | "game.event" | "game.answer" | "game.resume" => {
                self.game_request(msg, false)?;
                if !self.games.playing() {
                    self.player = None;
                    self.changed = true;
                }
            }
            #[cfg(debug_assertions)]
            "qa" => self.smoke_ack(msg)?,
            _ => {}
        }
        Ok(())
    }
}
