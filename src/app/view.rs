use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};

pub(super) fn clip_uri(clip: &art::Clip) -> Result<String> {
    match hd::bundled_webp(clip) {
        Some(bytes) => Ok(format!("data:image/webp;base64,{}", STANDARD.encode(bytes))),
        None => Ok(store::uri(&art::png(&clip.strip)?)),
    }
}

#[derive(Default)]
pub(super) struct Views {
    pub chat_ready: bool,
    pub image_ready: bool,
    pub chat_source: String,
    pub image_source: String,
    pub idle: String,
    pub sent_art: bool,
}
impl Views {
    pub fn refresh_credentials(&mut self, v: &Vault) {
        self.chat_source = v.prefs.chat.source(Purpose::Chat);
        self.image_source = v.prefs.image.source(Purpose::Image);
        self.chat_ready = v.prefs.service(Purpose::Chat).is_ok();
        self.image_ready = v.prefs.service(Purpose::Image).is_ok();
    }
}
impl App {
    pub fn open_page(&mut self, page: &str) -> Result<()> {
        self.quick = None;
        if let Some(panel) = self.panel.as_mut() {
            panel.navigate(page);
        } else {
            self.views.sent_art = false;
            #[cfg(test)]
            let isolated = crate::wallpaper::fixture::active();
            #[cfg(all(debug_assertions, not(test)))]
            let isolated = self.smoke.is_some();
            #[cfg(not(any(test, debug_assertions)))]
            let isolated = false;
            self.panel = Some(Control::open(
                self.desktop.main.hwnd,
                page,
                &self.vault.prefs.window,
                isolated,
            )?);
        }
        self.changed = true;
        Ok(())
    }
    pub(super) fn send_gallery(&self, page: &str) {
        match page {
            "themes" => self.send("previews", crate::themes::previews()),
            "wallpaper" => self.send("desktopPreviews", crate::themes::desktop_previews()),
            _ => {}
        }
    }
    pub(super) fn reload_preview(&mut self) -> Result<()> {
        self.views.idle = clip_uri(&self.pet.book.0["idle"])?;
        self.views.sent_art = false;
        Ok(())
    }

    pub(super) fn snapshot(&self, page: &str) -> Result<Value> {
        let vault = &self.vault;
        let prefs = &vault.prefs;
        let s = &self.pet.soul;
        let vit = &s.vitals;
        let level = vit.level();
        let mut state = json!({
            "version":env!("CARGO_PKG_VERSION"),"classicArt":s.classic_art,
            "page":page,"id":self.pet.id,"name":s.persona.name,"created":s.created,
            "look":s.evolution.look_name(),"persona":s.persona,"vitals":vit,"treats":self.treats(),
            "petCount":vault.gallery.iter().filter(|p|p["hidden"]!=true).count(),"level":level+1,"levelName":level_name(level).0,"nextLevel":vit.next_level_at(),"progress":vit.level_progress(),
            "sleeping":s.asleep,"feeling":match vit.feeling(){
                litepet_core::life::Feeling::Sleepy=>"有点困",litepet_core::life::Feeling::Hungry=>"肚子饿了",
                litepet_core::life::Feeling::Grumpy=>"有点委屈",litepet_core::life::Feeling::Happy=>"开心",
                litepet_core::life::Feeling::Content=>"悠闲"
            },
            "wallpaper":self.wallpaper.status(),
            "prefs":prefs,"senses":s.senses,"autoDraw":prefs.auto_draw,"remaining":vault.remaining(),
            "moves":s.evolution.order(&self.pet.book).iter().filter_map(|id|self.pet.book.0.get(id).map(|c|json!({"id":id,"label":c.label,"frames":c.len()}))).collect::<Vec<_>>(),
            "chatReady":self.views.chat_ready,"imageReady":self.views.image_ready,"drawing":self.drawing,
            "chatSource":self.views.chat_source,"imageSource":self.views.image_source,"usage":vault.usage,
            "testing":self.testing,"busy":self.pending.is_some()&&!self.background_turn(),
            "background":self.background_turn(),"chatError":self.chat_error,
            "hdProgress":self.motion.hd.as_ref().map(hd::Hd::progress),
            "hdError":self.motion.hd.as_ref().and_then(hd::Hd::error),
            "working":self.studio.busy(),"members":s.household.visible().len(),
            "gameBusy":self.games.busy(),"now":now(),
        });
        if !self.views.sent_art {
            state["portrait"] = json!(self.pet.portrait);
            state["idle"] = json!(self.views.idle);
        }
        match page {
            "home" => {
                state["diary"] = json!(self.pet.records("diary", 1)?);
                state["habitCount"] = json!(s.rules.iter().filter(|r| r.live()).count());
                state["memoryCount"] = json!(self.pet.records("memory", 200)?.len());
            }
            "chat" => {
                let mut chat = self.pet.records("chat", 100)?;
                chat.reverse();
                chat.extend(self.transcript.clone());
                chat.sort_by_key(|m| m["at"].as_i64().unwrap_or(0));
                state["chat"] = json!(chat);
                state["drop"] = self.offer.as_ref().map_or(
                    Value::Null,
                    |(nonce, file)| json!({"id":nonce,"names":file.names()}),
                );
                state["idea"] = json!(s.evolution.has_idea());
            }
            "gallery" => {
                state["gallery"] = json!(vault.gallery);
                state["catalogBusy"] = json!(self.catalog_busy);
                state["galleryInstalling"] = json!(self.installing.is_some());
                state["backupBusy"] = json!(self.backing_up);
            }
            "habits" => {
                let members = state["members"].as_u64().unwrap_or_default() as usize;
                for item in state["moves"].as_array_mut().into_iter().flatten() {
                    if item["id"].as_str().is_some_and(|id| s.routines.is_disabled(id)) {
                        item["routineDisabled"] = true.into();
                    }
                }
                state["rules"] = json!(
                    s.rules
                        .iter()
                        .filter(|r| !r.gone)
                        .map(|r| {
                            let name = s
                                .routines
                                .get(&r.play)
                                .map(|b| b.label.as_str())
                                .or_else(|| self.pet.book.0.get(&r.play).map(|c| c.label.as_str()))
                                .unwrap_or(&r.play);
                            let reason = activity::habit_unavailable(
                                &r.play,
                                &self.pet.book,
                                &s.routines,
                                &s.evolution,
                                members,
                            );
                            json!({"rule":r,"line":r.describe(name,false),"unavailable":reason})
                        })
                        .collect::<Vec<_>>()
                );
                state["routines"] = s.routines.snapshot();
            }
            "memory" => {
                state["memories"] = json!(self.pet.records("memory", 200)?);
                state["diary"] = json!(self.pet.records("diary", 90)?);
            }
            "wallpaper" => {
                state["weather"] = self.weather.status(&prefs.wallpaper.weather);
                state["independentBoxes"] = json!(self.wallpaper.independent_styles());
            }
            "studio" => {
                state["studio"] = self.studio.snapshot();
                state["outfitNames"] = json!(s.evolution.outfit_labels());
            }
            "household" => {
                state["household"] = s.household.snapshot(&self.pet.dir);
                state["routines"] = s.routines.snapshot();
            }
            "evolution" => state["evolution"] = s.evolution.snapshot(&self.pet.book),
            "games" => {
                let mut games = self.games.snapshot(&s.games);
                state["floating"] = json!(self.player.is_some());
                state["floatingId"] = games["session"]["game"]["id"].clone();
                games["session"] = Value::Null;
                state["games"] = games;
            }
            _ => {}
        }
        Ok(state)
    }
    pub(super) fn push_state(&mut self) -> Result<()> {
        let Some(panel) = self.panel.as_ref().filter(|p| !p.minimized()) else {
            return Ok(());
        };
        let state = self.snapshot(&panel.page)?;
        panel.send("state", state);
        self.views.sent_art = true;
        if panel.page == "wallpaper"
            && let Some(tab) = self.wall_tab.take()
        {
            self.send("wallpaperTab", json!(tab));
        }
        if self.open_paste && panel.page == "chat" {
            self.open_paste = false;
            self.send("paste", Value::Null);
        }
        Ok(())
    }
}
