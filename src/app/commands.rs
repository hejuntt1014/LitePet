use super::*;
use crate::provider::{Auth, Endpoint};
use zeroize::Zeroizing;

fn text<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v[key].as_str().context("缺少必要内容")
}
fn number(v: &Value, key: &str) -> Result<i64> {
    v[key].as_i64().context("请输入数字")
}
fn secret(v: &mut Value, key: &str) -> Zeroizing<String> {
    Zeroizing::new(if let Value::String(s) = v[key].take() {
        s
    } else {
        String::new()
    })
}
fn target(msg: &Value) -> Result<Purpose> {
    match msg["purpose"].as_str() {
        Some("chat") => Ok(Purpose::Chat),
        Some("image") => Ok(Purpose::Image),
        _ => bail!("请选择模型服务"),
    }
}

fn save_habit(rules: &mut Vec<MoveRule>, rule: MoveRule) -> Result<()> {
    ensure!(
        rules.len() < 80 || rules.iter().any(|known| known.id == rule.id),
        "每只宠物最多 80 条习惯"
    );
    litepet_core::rules::apply(rules, vec![rule]);
    Ok(())
}

impl App {
    pub(super) fn command(&mut self, mut msg: Value) -> Result<()> {
        if let Some(id) = msg["petId"].as_str() {
            if id != self.pet.id && msg["action"] == "gallery.activate" {
                return Ok(());
            }
            ensure!(id == self.pet.id, "请刷新当前宠物的资料");
        }
        let id = msg["id"].as_str().unwrap_or_default();
        let action = text(&msg, "action")?;
        match action {
            "ready" => {
                if let Some(p) = &mut self.panel {
                    p.ready = true;
                    self.views.sent_art = false;
                }
                self.send("suspended", json!(self.desktop.power.paused()));
                self.apply_theme();
                self.send_frame();
                self.changed = true;
            }
            "page" => {
                let page = text(&msg, "page")?;
                if let Some(p) = &mut self.panel {
                    p.set_page(page);
                }
                self.changed = true;
            }
            "studio.samples" => {
                if self.panel.as_ref().is_some_and(|p| p.page == "studio") {
                    self.send("styleSamples", crate::studio::style_samples());
                }
            }
            "theme.previews" => {
                if let Some(panel) = &self.panel {
                    self.send_gallery(&panel.page);
                }
            }
            "window.sidebar" => {
                self.vault.prefs.window.compact = msg["compact"] == true;
                self.send_frame();
                self.dirty = true;
            }
            "window.close" => self.event(Event::Close)?,
            a if a.starts_with("window.") => {
                if let Some(p) = &self.panel {
                    native::frame::command(p.hwnd(), a)?;
                }
            }
            "wallpaper.followDefaults" => {
                let ids: Vec<u64> = serde_json::from_value(msg["ids"].take())?;
                self.wallpaper.follow_defaults(&ids)?;
            }
            "wallpaper.set" => self.set_wallpaper(serde_json::from_value(msg["options"].clone())?)?,
            "weather.search" => {
                self.weather.search(text(&msg, "query")?)?;
                self.update_weather(Instant::now(), true);
            }
            "weather.locate" => {
                self.weather.relocate();
                self.update_weather(Instant::now(), true);
            }
            "weather.refresh" => {
                self.weather.refresh();
                self.update_weather(Instant::now(), true);
            }
            "wallpaper.retry" => {
                self.wallpaper.refresh();
                self.changed = true;
            }
            "wallpaper.pause" => {
                self.wallpaper.toggle_pause();
                self.changed = true;
            }
            "theme.set" => self.set_theme(&msg)?,
            "pet.option" => self.option(&msg)?,
            "open" => self.open_page(text(&msg, "page")?)?,
            "quit" => self.alive = false,
            "hidePanel" => self.event(Event::Close)?,
            "licenses" => self.send(
                "licenses",
                json!(format!(
                    "{}\n\n{}",
                    concat!(
                        include_str!("../../LICENSE"),
                        "\n\n",
                        include_str!("../../NOTICE.md"),
                        "\n\n",
                        include_str!("../../assets/buttons/NOTICE"),
                        "\n\n",
                        include_str!("../../assets/buttons/LICENSE-codicon"),
                        "\n\n",
                        include_str!("../../assets/buttons/LICENSE-tabler"),
                        "\n\n",
                        include_str!("../../assets/games/a3/web/THIRD_PARTY.md"),
                        "\n\n",
                        include_str!("../../crates/litepet-scenery/LITE-LICENSE"),
                        "\n\n",
                        include_str!("../../assets/desktop/LICENSE-gpui"),
                        "\n\n",
                        include_str!("../../assets/desktop/LICENSE-components"),
                        "\n\n",
                        include_str!("../../assets/desktop/LICENSE-lucide")
                    ),
                    hd::NOTICES
                )),
            ),
            "player.focus" => self.focus_game(),
            "show" => self.visible(msg["show"] == true),
            "reset" => self.reset_position(),
            "care" => self.care_with_treat(id, msg["treat"].as_str())?,
            "preview" => {
                let c = self.pet.book.0.get(id).context("没有这个动作")?;
                self.send(
                    "preview",
                    json!({"id":id,"src":super::view::clip_uri(c)?,"frames":c.len()}),
                );
            }
            "play" => {
                if let Some(member) = msg["member"].as_str() {
                    self.pet.soul.household.bind(member);
                }
                if !self.vault.prefs.show {
                    self.visible(true);
                }
                self.play(id, true)?;
            }
            "desktop" => {
                self.stop_play();
                self.visible(true);
                self.pet.soul.wake();
                ensure!(
                    self.motion.ground.action(id, &self.vault.prefs.play),
                    "请在「设置 → 桌面」中允许这项互动"
                );
            }
            "chat" => self.turn(agent::chat_message(text(&msg, "text")?)?, Source::Owner)?,
            "stop" => {
                self.stop_turn();
                self.stop_play();
            }
            "file.cancel" => {
                self.offer = None;
                self.changed = true;
            }
            "file.send" => {
                ensure!(
                    self.offer.as_ref().is_some_and(|(n, _)| n == id),
                    "请重新拖入文件"
                );
                ensure!(
                    self.pending.is_none() || self.background_turn(),
                    "等待本次对话结束"
                );
                self.vault.prefs.service(Purpose::Chat)?;
                let (_, offer) = self.offer.take().unwrap();
                self.attachment(agent::FileInput::Drop(offer, text(&msg, "task")?.into()))?;
            }
            "paste" => self.attachment(agent::FileInput::Paste(text(&msg, "text")?.into()))?,
            "memory.add" => {
                let fact = clip(text(&msg, "text")?, 180);
                ensure!(!fact.is_empty(), "请输入要记住的内容");
                self.pet.log("memory", &fact)?;
                self.send(
                    "formSaved",
                    json!({"form":"memory","text":msg["text"],"pet":self.pet.id}),
                );
                self.changed = true;
            }
            "memory.forget" => {
                self.pet.forget(number(&msg, "row")?)?;
                self.changed = true;
            }
            "memory.erase" | "chat.erase" => {
                self.stop_turn();
                if action == "memory.erase" {
                    self.pet.reset_memory()?;
                } else {
                    self.pet.clear_chat()?;
                }
                self.transcript.clear();
                self.chat_error.clear();
                self.changed = true;
            }
            "persona" => {
                let mut p = serde_json::from_value::<litepet_core::life::Persona>(msg["persona"].clone())?;
                p.name = clip(&p.name, 48);
                p.call_user = clip(&p.call_user, 32);
                p.catchphrase = clip(&p.catchphrase, 120);
                p.notes = clip(&p.notes, 1000);
                p.personality = clip(&p.personality, 160);
                ensure!(!p.name.is_empty(), "请填写宠物名字");
                self.pet.soul.persona = p;
                self.vault.card(&self.pet)?;
                self.changed();
                self.flush()?;
                self.toast("已保存宠物资料");
            }
            "rule.add" => {
                let rule = MoveRule::from_brain(&msg["rule"], now()).context("请指定动作和触发条件")?;
                ensure!(
                    rule.kind().is_some_and(litepet_core::habits::supported)
                        && (rule.kind() != Some(On::Time) || rule.at_minute().is_some()),
                    "触发时间无效"
                );
                ensure!(
                    self.pet.book.0.contains_key(&rule.play)
                        || self.pet.soul.routines.get(&rule.play).is_some(),
                    "未找到动作"
                );
                save_habit(&mut self.pet.soul.rules, rule)?;
                self.changed();
            }
            "rule.off" | "rule.delete" => {
                if action == "rule.delete" {
                    let s = &mut self.pet.soul;
                    if let Some(rule) = s.rules.iter().find(|r| r.id == id) {
                        s.planning.reviewed.insert(rule.play.clone());
                    }
                    s.rules.retain(|r| r.id != id);
                } else if let Some(rule) = self.pet.soul.rules.iter_mut().find(|r| r.id == id) {
                    rule.off = msg["off"] == true;
                }
                self.changed();
            }
            "routine.off" | "routine.delete" => {
                self.stop_play();
                if action == "routine.off" {
                    self.pet.soul.routines.set_enabled(id, msg["off"] != true);
                } else {
                    self.pet.soul.routines.forget(id);
                }
                self.changed();
            }
            "focus" => self.toggle_focus(),
            "countdown" => {
                let min = number(&msg, "minutes")?.clamp(1, 1440) as u32;
                let fx = self.pet.soul.senses.countdown(min, now());
                self.observe(fx);
                self.changed();
            }
            "remind" => {
                self.pet
                    .soul
                    .senses
                    .add(text(&msg, "text")?, number(&msg, "at")?, now())?;
                self.send(
                    "formSaved",
                    json!({"form":"remind","text":msg["text"],"pet":self.pet.id}),
                );
                self.changed();
            }
            "remind.remove" => {
                self.pet.soul.senses.remove(id);
                self.changed();
            }
            "model.save" => self.save_models(&mut msg)?,
            "model.clear" => {
                let purpose = target(&msg)?;
                let endpoint =
                    serde_json::from_value::<Endpoint>(msg["endpoint"].clone())?.normalized(purpose)?;
                endpoint.store_key(purpose, "")?;
                self.refresh_services(
                    purpose == Purpose::Chat && endpoint.base == self.vault.prefs.chat.base,
                );
                self.send("modelCleared", json!({"purpose":msg["purpose"]}));
                self.toast("已清除本机保存的密钥");
            }
            "model.test" => {
                if let Err(e) = self.test_model(&mut msg) {
                    self.send(
                        "tested",
                        json!({
                            "ok":false,"purpose":msg["purpose"],"testId":msg["testId"],"text":e.to_string()
                        }),
                    );
                }
            }
            "startup.status" => {
                let status = match self.login_shortcut().and_then(|shortcut| shortcut.status()) {
                    Ok((enabled, moved)) => json!({"enabled":enabled,"moved":moved}),
                    Err(e) => json!({"error":e.to_string()}),
                };
                self.send("startupStatus", status);
            }
            "settings" => self.preferences(&msg)?,
            a if a.starts_with("gallery.") => self.gallery(&msg)?,
            a if a.starts_with("studio.") => self.studio_action(&msg)?,
            a if a.starts_with("evo.") => self.evolve(&msg)?,
            "game.open" => self.open_game(&msg)?,
            "game.event" | "game.answer" | "game.mounted" | "game.resume" | "game.close" => {}
            a if a.starts_with("game.") => self.game_request(&msg, false)?,
            a if a.starts_with("house.") => {
                self.pet.soul.household.command_at(&self.pet.dir, &msg)?;
                self.changed();
            }
            #[cfg(debug_assertions)]
            "qa" => self.smoke_ack(&msg)?,
            #[cfg(not(debug_assertions))]
            "qa" => {}
            _ => bail!("未知操作"),
        }
        Ok(())
    }
    fn refresh_services(&mut self, chat_changed: bool) {
        if chat_changed {
            self.games.revoke_questions();
            self.stop_turn();
            self.sensors = Default::default();
            self.offer = None;
            self.active_seconds = 0;
            if self
                .pet
                .soul
                .check_screenshot_destination(&self.vault.prefs.chat.base)
            {
                self.changed();
            }
        }
        self.views.refresh_credentials(&self.vault);
        self.changed = true;
    }
    fn save_models(&mut self, msg: &mut Value) -> Result<()> {
        let mut next = self.vault.prefs.clone();
        let new_key = msg["chatKey"].as_str().is_some_and(|s| !s.trim().is_empty());
        next.configure(msg, true)?;
        let chat_changed = new_key || next.chat != self.vault.prefs.chat || next.ai != self.vault.prefs.ai;
        self.vault.prefs = next;
        self.refresh_services(chat_changed);
        self.flush()?;
        self.send("saved", json!("model"));
        self.toast("已保存模型设置");
        Ok(())
    }
    fn test_model(&mut self, msg: &mut Value) -> Result<()> {
        ensure!(!self.testing, "正在测试连接");
        let purpose = target(msg)?;
        let chat = serde_json::from_value::<Endpoint>(msg["chat"].clone())?;
        let ep = if purpose == Purpose::Image {
            serde_json::from_value::<Endpoint>(msg["image"].clone())?
        } else {
            chat.clone()
        };
        let key = secret(
            msg,
            if purpose == Purpose::Chat || ep.auth == Auth::Chat {
                "chatKey"
            } else {
                "imageKey"
            },
        );
        let service = ep.connect(purpose, &chat, &key)?;
        let test_id = msg["testId"].as_u64().unwrap_or_default();
        self.testing = true;
        self.changed = true;
        self.work(
            move || service.test(purpose),
            move |app, result| {
                app.testing = false;
                app.changed = true;
                let ok = result.is_ok();
                let text = result.unwrap_or_else(|e| e.to_string());
                app.send(
                    "tested",
                    json!({"ok":ok,"testId":test_id,"purpose":if purpose==Purpose::Chat{"chat"}else{"image"},"text":text}),
                );
                Ok(())
            },
        );
        Ok(())
    }
    fn login_shortcut(&self) -> Result<crate::launch::Shortcut> {
        #[cfg(debug_assertions)]
        if self.smoke.is_some() {
            return crate::launch::Shortcut::in_folder(&self.vault.home.join("login-test"));
        }
        crate::launch::Shortcut::current_user()
    }

    fn preferences(&mut self, msg: &Value) -> Result<()> {
        let mut next = self.vault.prefs.clone();
        let raw = &msg["prefs"];
        let mut senses: senses::Prefs = serde_json::from_value(msg["senses"].clone())?;
        next.play = serde_json::from_value(raw["play"].clone())?;
        next.size = number(raw, "size")?.clamp(64, 480) as u32;
        next.art_limit = number(raw, "art_limit")?.clamp(0, 999) as u32;
        next.auto_limit = number(raw, "auto_limit")?.clamp(0, 1000) as u32;
        next.quiet_start = number(raw, "quiet_start")?.clamp(0, 23) as u32;
        next.quiet_end = number(raw, "quiet_end")?.clamp(0, 23) as u32;
        next.hd = raw["hd"] == true;
        next.habits = raw["habits"] == true;
        next.memories = raw["memories"] == true;
        next.auto_draw = raw["auto_draw"] == true;
        ensure!(
            [0, 60, 120, 300, 900, 1800, 3600].contains(&senses.report_secs),
            "请选择有效的自动汇报周期"
        );
        senses.quiet = next.play.quiet;
        senses.screenshot &= senses.window && senses.report_secs != 0;
        if senses.screenshot {
            let destination = msg["chatBase"].as_str().or_else(|| raw["chat"]["base"].as_str());
            ensure!(
                destination == Some(next.chat.base.as_str()),
                "对话服务已变更，请重新确认截图授权"
            );
        }
        senses.focus_minutes = senses.focus_minutes.clamp(1, 240);
        senses.break_minutes = senses.break_minutes.clamp(1, 60);
        let quality = next.hd != self.vault.prefs.hd;
        if self.vault.prefs.play != next.play {
            self.stop_play();
        }
        self.interrupt_background();
        if self.pet.soul.senses.prefs.reflection != senses.reflection {
            self.active_seconds = 0;
        }
        if self.pet.soul.senses.prefs != senses {
            self.sensors = Default::default();
        }
        self.pet.soul.screenshot_base = if senses.screenshot {
            next.chat.base.clone()
        } else {
            String::new()
        };
        self.pet.soul.senses.prefs = senses;
        self.vault.prefs = next;
        if quality {
            self.update_quality();
        }
        self.changed();
        self.flush()?;
        if let Some(enabled) = msg["autostart"].as_bool() {
            self.login_shortcut()?.set(enabled)?;
        }
        self.send("saved", json!("settings"));
        self.toast("设置已保存");
        Ok(())
    }
}

#[cfg(test)]
mod habit_tests {
    use super::*;

    #[test]
    fn a_full_habit_list_can_be_edited_without_making_room_for_a_new_entry() -> Result<()> {
        let mut rules: Vec<_> = (0..80)
            .map(|n| MoveRule {
                id: format!("habit-{n}"),
                play: "wave".into(),
                on: "pat".into(),
                ..Default::default()
            })
            .collect();
        let mut edit = rules[37].clone();
        edit.say = "喝口水吧".into();
        save_habit(&mut rules, edit.clone())?;
        assert_eq!(rules[37], edit);
        edit.id = "new-habit".into();
        assert!(save_habit(&mut rules, edit).is_err());
        assert_eq!(rules.len(), 80);
        Ok(())
    }
}
