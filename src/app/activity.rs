use super::*;
use litepet_core::life::TREATS;

/// Mirror dispatch precedence: a disabled routine still shadows a drawing
/// with the same name. The habit remains intact when its target disappears.
pub(super) fn habit_unavailable(
    id: &str,
    book: &art::Book,
    routines: &behavior::Catalog,
    evolution: &evolution::Evolution,
    members: usize,
) -> Option<&'static str> {
    if id.starts_with("game:") {
        return None;
    }
    let routine = routines.get(id);
    if let Some(item) = routine {
        if routines.is_disabled(id) {
            return Some("组合动作已停用。");
        }
        if members < 2 && item.needs_group() {
            return Some("需要至少两只小伙伴出场。");
        }
    } else if !book.0.contains_key(id) {
        return Some("当前造型没有这个动作，请更换动作或暂停习惯。");
    }
    if members == 0
        && (evolution.needs_companion(id)
            || routine.is_some_and(|item| {
                item.needs_companion
                    || item
                        .owner_drawings()
                        .into_iter()
                        .any(|pose| evolution.needs_companion(pose))
            }))
    {
        return Some("需要小伙伴出场。");
    }
    None
}

impl App {
    pub(super) fn find_treat(&mut self, chance: f64) {
        if self.rng.unit() < chance && self.pet.soul.vitals.may_find(now()) {
            let kind = Treat::roll(self.rng.unit());
            if self.pet.soul.vitals.earn(kind) {
                self.toast(&format!("找到了一份{} {}", kind.name().0, kind.emoji()));
                self.changed();
            }
        }
    }
    pub(super) fn care(&mut self, action: &str) -> Result<()> {
        self.care_with_treat(action, None)
    }
    pub(super) fn care_with_treat(&mut self, action: &str, choice: Option<&str>) -> Result<()> {
        let treat = choice
            .map(|key| {
                TREATS
                    .into_iter()
                    .find(|t| t.key() == key)
                    .context("找不到这种零食")
            })
            .transpose()?;
        let ts = now();
        let s = &mut self.pet.soul;
        if action != "sleep" {
            s.wake();
        }
        let (event, id, message) = match action {
            "feed" => match if let Some(t) = treat {
                s.vitals.feed_treat(t)
            } else {
                s.vitals.feed()
            } {
                Fed::Ate(t) => (Some(On::Fed), "eat", format!("{}！好好吃呀～", t.name().0)),
                Fed::Full => (None, "wave", "肚子已经圆滚滚啦～".into()),
                Fed::NoSnacks if treat.is_some() => (None, "waiting", "这份零食吃完啦～".into()),
                Fed::NoSnacks => (None, "waiting", "零食吃完啦，摸摸头或完成专注可以再找到。".into()),
            },
            "pat" => {
                let counted = s.vitals.pat(ts);
                let catch = if s.persona.catchphrase.is_empty() {
                    "蹭蹭～".to_owned()
                } else {
                    s.persona.catchphrase.clone()
                };
                if counted {
                    self.find_treat(0.28)
                }
                (Some(On::Pat), "wave", catch)
            }
            "poke" => match s.vitals.poke(ts) {
                Poked::Giggle => (Some(On::Poke), "jump", "痒痒的！".into()),
                Poked::Annoyed => (Some(On::Poke), "failed", "让我歇一会儿嘛。".into()),
            },
            "sleep" => {
                s.asleep = !s.asleep;
                s.manual_sleep = s.asleep;
                if s.asleep {
                    self.interrupt_background();
                    self.stop_play();
                    (None, "yawn", "我先眯一会儿，想我的时候叫我。".into())
                } else {
                    (None, "stretch", "睡醒啦～".into())
                }
            }
            _ => bail!("没有这个互动"),
        };
        let id = self.pet.book.actual(id).to_string();
        self.emote(&id, 1850);
        self.say(&message, "home");
        if let Some(on) = event {
            self.sensors.note(on.label(false), false, ts);
            self.habit(Some(on));
        }
        self.changed();
        Ok(())
    }
    pub(super) fn sleep_tick(&mut self) {
        let hour = Local::now().hour();
        let busy = self.pending.is_some_and(|(_, s)| !s.background()) || self.games.playing();
        if self
            .pet
            .soul
            .update_sleep(self.sensors.idle, !(5..23).contains(&hour), busy)
        {
            if self.pet.soul.asleep {
                self.interrupt_background();
                self.stop_play();
            } else {
                self.emote("stretch", 1800);
            }
            self.changed();
        }
    }
    pub(super) fn observe(&mut self, effect: senses::Effect) {
        if effect.love > 0. {
            self.pet.soul.vitals.love(effect.love);
            self.pet.soul.vitals.earn(Treat::roll(self.rng.unit()));
            self.changed();
        }
        let visible = self.vault.prefs.show && !self.sensors.quiet;
        if visible && !effect.pose.is_empty() && !self.pet.soul.asleep {
            self.emote(effect.pose, 2100);
        }
        if !effect.say.is_empty() && (effect.urgent || (!self.pet.soul.asleep && !self.quiet())) {
            if visible && self.vault.prefs.bubble {
                self.say(&effect.say, "time");
            } else if effect.urgent {
                self.desktop.notify_line(&effect.say);
            }
        }
        if effect.urgent {
            if !effect.say.is_empty() {
                self.toast(&effect.say);
            }
            self.changed();
        }
        if effect.on.is_some() {
            self.habit(effect.on);
        }
    }
    pub(super) fn habit(&mut self, event: Option<On>) -> bool {
        if !self.vault.prefs.habits || !self.vault.prefs.show || self.desktop.power.paused() {
            return false;
        }
        if !event.is_some_and(On::personal) && (self.pet.soul.asleep || self.quiet() || self.games.playing())
        {
            return false;
        }
        if self.motion.performing() || (event.is_none() && self.motion.ground.busy()) {
            return false;
        }
        let s = &mut self.pet.soul;
        let members = s.household.visible().len();
        let moment = Moment {
            now: Local::now(),
            idle: self.sensors.idle,
            feeling: s.vitals.feeling(),
            event,
        };
        let eligible = |r: &MoveRule| {
            let matches = match r.kind() {
                Some(On::App) => {
                    !r.app.is_empty() && self.sensors.app.to_lowercase().contains(&r.app.to_lowercase())
                }
                Some(On::Battery) => {
                    self.sensors
                        .battery
                        .is_some_and(|p| u32::from(p) <= if r.pct == 0 { 20 } else { r.pct })
                        && !self.sensors.charging
                }
                Some(On::Feel) => !r.feel.is_empty() && r.feel == s.mood_tag,
                _ => true,
            };
            matches
                && habit_unavailable(&r.play, &self.pet.book, &s.routines, &s.evolution, members).is_none()
        };
        if let Some(rule) = s
            .history
            .next_available(&s.rules, moment, eligible, || self.rng.unit() as f32)
            && self.play(&rule.play, false).is_ok()
        {
            if !rule.say.is_empty() {
                self.say(&rule.say, "habits");
            }
            self.sensors.note(
                &format!("已按习惯做了动作 {}，不要重复提醒", rule.play),
                false,
                now(),
            );
            self.changed();
            return true;
        }
        false
    }
    pub(super) fn life(&mut self, time: i64, elapsed: u64) -> Result<()> {
        let date = Local::now().format("%F").to_string();
        if date != self.day {
            self.day = date;
            self.vault.refresh_usage()?;
            self.changed = true;
        }
        let active = self.vault.prefs.show && !self.sensors.quiet && !self.desktop.power.paused();
        if !active {
            self.pet.soul.vitals.updated_at = time;
            return Ok(());
        }
        self.show_timer(time);
        let quiet = self.quiet();
        let s = &mut self.pet.soul;
        let level = s.vitals.level();
        let upgraded = level > self.at_level;
        if upgraded {
            let label = level_name(level).0;
            s.evolution.observe(&json!({}), level, &self.pet.book);
            if self.vault.prefs.memories && !s.senses.prefs.reflection {
                self.pet
                    .log("diary", &format!("今天我们更亲近了一点，到了「{label}」。"))?;
            }
            self.say(&format!("我们的关系到了「{label}」！"), "home");
            self.sensors.note(&format!("好感升级到了{label}"), true, time);
            self.at_level = level;
            self.changed();
        }
        if time % 15 == 0 || self.pet.soul.vitals.updated_at + 15 < time {
            let s = &mut self.pet.soul;
            if s.vitals.advance(time, s.asleep) {
                self.dirty = true;
            }
            if self
                .panel
                .as_ref()
                .is_some_and(|p| matches!(p.page.as_str(), "home" | "household" | "habits"))
            {
                self.changed = true;
            }
        }
        if self.pending.is_none() {
            self.habit(None);
        }
        let s = &mut self.pet.soul;
        let awake = !s.asleep && !quiet;
        let auto = self.vault.prefs.auto_draw
            && self.views.image_ready
            && self.views.chat_ready
            && self.vault.prefs.ai;
        s.household.tick(
            elapsed,
            auto,
            awake,
            self.motion.performing() || self.pending.is_some() || self.games.playing(),
            level >= 2,
            &s.persona.personality,
        );
        if s.household.take_share() && s.vitals.share_treat().is_none() {
            s.household.cancel_share();
        }
        let line = s.household.take_line();
        if let Some(pose) = s.household.take_pose()
            && !self.motion.performing()
        {
            self.emote(&pose, 2100);
        }
        if let Some(line) = line
            && awake
        {
            self.say(&line, "household");
            self.changed();
        }
        if awake && self.sensors.idle < 600 {
            self.active_seconds = self.active_seconds.saturating_add(elapsed);
            self.reflect(time, upgraded)?;
        }
        if time % 20 == 0 {
            self.dirty = true;
        }
        if !self.drawing {
            let manual = self.pet.soul.household.has_manual();
            if (manual || (auto && awake && self.pending.is_none() && !self.studio.busy()))
                && let Some(job) = self.pet.soul.household.next_job_limited(
                    &self.pet.dir,
                    manual || (awake && self.vault.can_report()),
                    manual || self.vault.can_draw(),
                )
            {
                self.dispatch_house(job, manual)?;
            } else if self.vault.can_draw()
                && self.views.image_ready
                && awake
                && !self.studio.busy()
                && !self.pending.is_some_and(|(_, s)| s == Source::Reflection)
                && let Some(task) = self.pet.soul.evolution.next(&self.pet.book)
            {
                self.draw_move(task, true)?;
            }
        }
        if self.pending.is_none()
            && !self.drawing
            && !self.games.busy()
            && !self.games.playing()
            && self.views.chat_ready
            && self.vault.can_report()
            && awake
            && let Some(report) = self.sensors.take_report(&self.pet.soul.senses, time)
        {
            self.turn(report, Source::Observation)?;
        }
        Ok(())
    }
    pub(super) fn game_effects(&mut self, e: games::Effects) -> Result<()> {
        if e.mood > 0. {
            self.pet.soul.vitals.nudge_mood(e.mood);
            self.pet.soul.vitals.love(1.2);
            self.find_treat(0.5);
        }
        if e.changed {
            self.changed();
        }
        if let Some(text) = e.say {
            self.say(&text, "games");
        }
        if let Some(id) = e.movement
            && self.pet.book.0.contains_key(&id)
        {
            self.emote(&id, 1900);
        }
        if let Some(text) = e.toast {
            self.toast(&text);
        }
        if let Some(note) = e.note {
            self.sensors.note(&note, false, now());
        }
        if e.tokens > 0 {
            self.vault.count("tokens", e.tokens.min(i64::MAX as u64) as i64)?;
        }
        Ok(())
    }
    pub(super) fn game_request(&mut self, msg: &Value, suggestion: bool) -> Result<()> {
        if msg["action"] == "game.options" && msg["auto"] == true {
            self.active_seconds = 0;
        }
        let s = &mut self.pet.soul;
        let pet = games::Pet {
            name: &s.persona.name,
            owner: &s.persona.call_user,
            personality: &s.persona.personality,
            mood: s.vitals.mood,
            energy: s.vitals.energy,
            level: s.vitals.level(),
        };
        let vault = &mut self.vault;
        let service = || {
            if suggestion {
                ensure!(vault.can_report(), "已达今日主动调用上限");
            }
            let service = vault.prefs.service(Purpose::Chat)?;
            vault.count(if suggestion { "auto" } else { "chat" }, 1)?;
            Ok(service)
        };
        let effects = if suggestion {
            self.games
                .suggest(&mut s.games, &self.pet.dir, pet, msg, service)?
        } else {
            self.games
                .handle(&mut s.games, &self.pet.dir, pet, msg, service)?
        };
        self.game_effects(effects)
    }
    pub(super) fn treats(&self) -> Value {
        json!(
            TREATS.map(|t| json!({"key":t.key(),"name":t.name().0,"icon":t.emoji(),"count":self.pet.soul.vitals.stash(t)}))
        )
    }
}

#[cfg(test)]
mod habit_tests {
    use super::*;
    use litepet_core::{habits::History, life::Feeling};

    #[test]
    fn disabled_and_deleted_routines_do_not_block_the_next_pat_rule() -> Result<()> {
        let book = art::Book::load(include_bytes!("../../assets/xiaoke/spritesheet.webp"))?;
        let evolution = evolution::Evolution::default();
        let mut routines = behavior::Catalog::default();
        let combo = json!({"behaviors":{"hello":{"label":"问好","steps":[{"pose":"wave","ms":600}]}}});
        assert!(routines.apply(&combo, 10));
        let rules = ["hello", "wave"].map(|play| MoveRule {
            id: play.into(),
            play: play.into(),
            on: "pat".into(),
            ..Default::default()
        });
        let moment = || Moment {
            now: Local::now(),
            idle: 0,
            feeling: Feeling::Content,
            event: Some(On::Pat),
        };
        let pick = |history: &mut History, routines: &behavior::Catalog| {
            history
                .next_available(
                    &rules,
                    moment(),
                    |r| habit_unavailable(&r.play, &book, routines, &evolution, 0).is_none(),
                    || 0.,
                )
                .unwrap()
                .play
        };
        for remove in [false, true] {
            let mut history = History::default();
            if remove {
                assert!(routines.forget("hello"))
            } else {
                assert!(routines.set_enabled("hello", false))
            }
            assert_eq!(pick(&mut history, &routines), "wave");
            assert!(!history.recent.contains_key("hello"));
            assert!(!rules[0].off && !rules[0].gone);
            if remove {
                assert!(routines.apply(&combo, 11))
            } else {
                assert!(routines.set_enabled("hello", true))
            }
            assert_eq!(pick(&mut history, &routines), "hello");
        }
        Ok(())
    }

    #[test]
    fn partner_requirements_and_disabled_routine_aliases_follow_the_dispatcher() {
        let book = art::Book::default();
        let evolution = evolution::Evolution::default();
        let mut routines = behavior::Catalog::default();
        let status = |catalog: &behavior::Catalog, id: &str, count| {
            habit_unavailable(id, &book, catalog, &evolution, count)
        };
        assert!(status(&routines, "family.play_all", 1).is_some());
        assert!(status(&routines, "family.play_all", 2).is_none());
        assert!(status(&routines, "offer_paw", 0).is_some());
        assert!(status(&routines, "offer_paw", 1).is_none());
        assert!(routines.set_enabled("companion_greeting", false));
        assert!(status(&routines, "offer_paw", 1).is_some());
        assert!(status(&routines, "game:example", 0).is_none());
    }
}
