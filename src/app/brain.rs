use super::*;

enum Claim<'a> {
    Move,
    Member(&'a household::Job),
}

impl Claim<'_> {
    // A claim is already live when the host receives it. Any failure before
    // the worker starts must also settle that claim and its persisted ticket.
    fn prepare(
        &self,
        pet: &mut Pet,
        vault: &mut Vault,
        manual: bool,
        busy: bool,
    ) -> Result<(provider::Service, Option<Vec<Value>>)> {
        let prepared = (|| -> Result<_> {
            ensure!(!busy, "正在处理其他任务");
            let (purpose, messages, slot) = match self {
                Self::Move => (Purpose::Image, None, !manual),
                Self::Member(j) if j.asset.is_some() => (Purpose::Image, None, !manual && j.slot),
                Self::Member(j) => (Purpose::Chat, Some(agent::wish(pet, &j.prompt)?), false),
            };
            let service = vault.prefs.service(purpose)?;
            pet.save()?;
            if purpose == Purpose::Image {
                vault.count_draw(slot)?;
            } else {
                ensure!(manual || vault.can_report(), "已达今日主动调用上限");
                vault.count(if manual { "chat" } else { "auto" }, 1)?;
            }
            Ok((service, messages))
        })();
        if let Err(e) = &prepared {
            match self {
                Self::Move => pet.soul.evolution.failed(&e.to_string()),
                Self::Member(job) => pet.soul.household.failed(job, &e.to_string()),
            }
            pet.save().with_context(|| format!("{e}，无法保存任务状态"))?;
        }
        prepared
    }
}

impl App {
    pub(super) fn background_turn(&self) -> bool {
        self.pending.is_some_and(|(_, source)| source.background())
    }
    pub(super) fn interrupt_background(&mut self) {
        if self.background_turn() {
            self.stop_turn();
        }
    }
    pub(super) fn stop_turn(&mut self) {
        if let Some(live) = self.turn_live.take() {
            live.store(false, Ordering::Release);
        }
        self.seq += 1;
        self.pending = None;
        self.changed = true;
    }
    pub(super) fn turn(&mut self, message: Value, source: Source) -> Result<()> {
        if source == Source::Owner {
            self.interrupt_background();
        }
        ensure!(self.pending.is_none(), "请等当前回复完成或先停止回复。");
        let service = self.vault.prefs.service(Purpose::Chat)?;
        let turn = agent::assemble(
            &self.pet,
            source,
            message.clone(),
            self.vault.prefs.memories,
            self.vault.can_draw(),
        )?;
        if source == Source::Owner {
            self.pet
                .log("user", message["content"].as_str().context("请输入消息")?)?;
            self.pet.soul.wake();
            self.changed();
        }
        self.ask(
            source,
            turn.started,
            move |_| service.chat(turn.messages),
            move |app, answer| {
                let d = agent::decision(&app.pet, &answer.text, source)?;
                if source == Source::Observation {
                    if !d.reply.emote.is_empty() {
                        app.emote(&d.reply.emote, 1900);
                    }
                    if !d.reply.text.is_empty() {
                        app.transient(&d.reply.text);
                        app.say(&d.reply.text, "chat");
                    }
                    return Ok(());
                }
                app.apply_reply(d)
            },
        )
    }
    pub(super) fn attachment(&mut self, input: agent::FileInput) -> Result<()> {
        self.interrupt_background();
        ensure!(self.pending.is_none(), "请等当前对话结束。");
        ensure!(self.panel.is_some(), "请打开聊天页");
        let service = self.vault.prefs.service(Purpose::Chat)?;
        let run = agent::for_file(&self.pet, input, service)?;
        self.ask(Source::Attachment, now(), run, |app, answer| {
            if app.panel.is_some() {
                app.transient(&answer.text);
                app.toast("已完成分析，请在聊天页查看。");
            }
            Ok(())
        })
    }
    pub(super) fn ask(
        &mut self,
        source: Source,
        started: i64,
        job: impl FnOnce(&AtomicBool) -> Result<provider::Answer> + Send + 'static,
        finish: impl FnOnce(&mut Self, provider::Answer) -> Result<()> + Send + 'static,
    ) -> Result<()> {
        ensure!(self.pending.is_none(), "已有对话正在进行");
        let automatic = source.background();
        if automatic {
            ensure!(self.vault.can_report(), "已达今日主动调用上限");
        }
        self.vault.count(if automatic { "auto" } else { "chat" }, 1)?;
        self.seq += 1;
        let seq = self.seq;
        let live = Arc::new(AtomicBool::new(true));
        self.turn_live = Some(live.clone());
        self.pending = Some((seq, source));
        self.changed = true;
        self.chat_error.clear();
        self.work(
            move || {
                ensure!(live.load(Ordering::Acquire), "已停止回复");
                job(&live)
            },
            move |app, result| {
                let metered = match &result {
                    Ok(a) => app.vault.count("tokens", a.tokens.min(i64::MAX as u64) as i64),
                    Err(_) => Ok(()),
                };
                if app.pending != Some((seq, source)) {
                    return metered;
                }
                app.stop_turn();
                app.sensors.turn_finished(started, now());
                if automatic
                    && (!app.vault.prefs.show || !app.vault.prefs.ai || app.pet.soul.asleep || app.quiet())
                {
                    return metered;
                }
                let dealt = result.and_then(|a| finish(app, a));
                if let Err(e) = dealt {
                    app.chat_error = clip(&e.to_string(), 260);
                    app.changed = true;
                    if source == Source::Attachment {
                        app.toast("处理未完成，请在聊天页查看详情。");
                        return metered;
                    }
                    if !automatic {
                        return Err(e);
                    }
                }
                metered
            },
        );
        Ok(())
    }
    fn transient(&mut self, text: &str) {
        self.transcript
            .push(json!({"kind":"pet","at":now(),"text":clip(text,6400),"transient":true}));
        if self.transcript.len() > 12 {
            self.transcript.remove(0);
        }
    }

    fn apply_reply(&mut self, decision: agent::Decision) -> Result<()> {
        let agent::Decision { raw, reply, reminder } = decision;
        self.changed();
        {
            self.pet.log("pet", &reply.text)?;
            self.pet.soul.vitals.love(0.55);
            if self.vault.prefs.memories {
                for item in reply.remember {
                    self.pet.log("memory", &item)?;
                }
                self.pet.log("diary", &reply.diary)?;
            }
            if let Some((text, at)) = reminder {
                self.pet.soul.senses.add(&text, at, now())?;
                self.toast("提醒已保存");
            }
            self.pet.soul.routines.apply(&raw, now());
            let rules = &mut self.pet.soul.rules;
            if !reply.habits.is_empty() {
                litepet_core::rules::apply(rules, reply.habits);
                self.pet
                    .soul
                    .planning
                    .reviewed
                    .extend(rules.iter().filter(|r| r.gone).map(|r| r.play.clone()));
                rules.retain(|r| !r.gone);
                rules.truncate(80);
                self.toast("已更新动作习惯");
            }
            if !raw["game_make"].is_null()
                && self.pet.soul.games.auto_ready()
                && self.vault.can_report()
                && !self.quiet()
            {
                self.game_request(&raw["game_make"], true)?;
            }
        }
        self.pet.soul.vitals.nudge_mood(reply.mood);
        if let Some(tag) = raw["feel"].as_str() {
            let tag = litepet_core::rules::feeling(tag);
            if tag != self.pet.soul.mood_tag {
                self.pet.soul.mood_tag = tag;
                self.habit(Some(On::Feel));
            }
        }
        if raw["companion"].is_object()
            && let Err(e) = self.pet.soul.household.answer(&raw["companion"])
        {
            self.toast(&e.to_string());
        }
        let level = self.pet.soul.vitals.level();
        if self.pet.soul.evolution.observe(&raw, level, &self.pet.book) {
            self.stop_play();
            self.refresh_book()?;
        }
        if !reply.emote.is_empty() {
            let _ = self.play(&reply.emote, false);
        }
        let invite = if !self.quiet() {
            self.games.invite(&self.pet.soul.games, &raw["game"])
        } else {
            None
        };
        if let Some(text) = invite {
            self.say(&text, "games");
        } else if !reply.text.is_empty() {
            self.say(&reply.text, "chat");
        }
        self.flush()
    }

    pub(super) fn draw_move(&mut self, task: evolution::Task, automatic: bool) -> Result<()> {
        self.changed();
        let (service, _) = Claim::Move.prepare(&mut self.pet, &mut self.vault, !automatic, self.drawing)?;
        self.drawing = true;
        self.work(
            move || task.draw(&service),
            move |app, result| {
                app.drawing = false;
                app.changed();
                match result.and_then(|d| app.pet.soul.evolution.apply(&app.pet.dir, d)) {
                    Ok(id) => {
                        app.refresh_book()?;
                        if !id.is_empty() {
                            app.emote(&id, 3400);
                        }
                        app.sensors.note("学会了一个新动作", false, now());
                    }
                    Err(e) => {
                        app.pet.soul.evolution.failed(&e.to_string());
                        return Err(e);
                    }
                }
                app.flush()
            },
        );
        Ok(())
    }

    pub(super) fn dispatch_house(&mut self, job: household::Job, manual: bool) -> Result<()> {
        self.changed();
        let (service, messages) =
            Claim::Member(&job).prepare(&mut self.pet, &mut self.vault, manual, self.drawing)?;
        self.drawing = true;
        if let Some(messages) = messages {
            self.work(
                move || service.chat(messages),
                move |app, result| {
                    app.drawing = false;
                    app.changed();
                    let house = &mut app.pet.soul.household;
                    match result {
                        Ok(a) => {
                            let metered = app.vault.count("tokens", a.tokens.min(i64::MAX as u64) as i64);
                            house.complete_text(&job, &a.text)?;
                            app.flush()?;
                            metered
                        }
                        Err(e) => {
                            house.failed(&job, &e.to_string());
                            Err(e)
                        }
                    }
                },
            );
        } else {
            let j = job.clone();
            self.work(
                move || {
                    service
                        .draw(&j.prompt, j.reference.as_deref(), j.frames > 1)
                        .and_then(|bytes| j.prepare_art(&bytes))
                },
                move |app, result| {
                    app.drawing = false;
                    app.changed();
                    let house = &mut app.pet.soul.household;
                    match result {
                        Ok(data) => house.complete_prepared(&app.pet.dir, &job, data)?,
                        Err(e) => {
                            house.failed(&job, &e.to_string());
                            return Err(e);
                        }
                    }
                    app.flush()
                },
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn bookkeeping_failures_release_drawing_and_wish_claims_before_restart() -> Result<()> {
        let dir = tempdir()?;
        let (mut vault, mut pet) = Vault::open(dir.path().into())?;
        let local = provider::Endpoint {
            provider: provider::Kind::Compatible,
            auth: provider::Auth::None,
            base: "http://127.0.0.1:1/v1".into(),
            ..Default::default()
        };
        vault.prefs.chat = local.clone();
        vault.prefs.image = local;
        let db = rusqlite::Connection::open(dir.path().join("settings.sqlite3"))?;
        db.execute_batch(
            "CREATE TRIGGER no_usage BEFORE INSERT ON usage
            BEGIN SELECT RAISE(ABORT,'usage unavailable'); END;",
        )?;
        let msg = json!({"action":"evo.draw","id":"wash_face"});
        assert!(matches!(
            pet.soul.evolution.handle(&msg, &pet.book)?,
            evolution::Effect::Draw(_)
        ));
        assert!(Claim::Move.prepare(&mut pet, &mut vault, true, false).is_err());
        assert!(pet.soul.evolution.snapshot(&pet.book)["running"].is_null());
        pet.soul
            .household
            .command_at(&pet.dir, &json!({"action":"house.ask"}))?;
        let job = pet.soul.household.next_job_limited(&pet.dir, true, true).unwrap();
        assert!(
            Claim::Member(&job)
                .prepare(&mut pet, &mut vault, true, false)
                .is_err()
        );
        let member = &pet.soul.household.snapshot(&pet.dir)["members"][0];
        assert_eq!(member["batch"]["busy"], false);
        assert!(member["batch"]["error"].is_string());
        drop((pet, vault, db));
        let (_, new) = Vault::open(dir.path().into())?;
        let member = &new.soul.household.snapshot(&new.dir)["members"][0];
        assert_eq!(member["batch"]["interrupted"], false);
        assert!(member["batch"]["error"].is_string());
        Ok(())
    }
}
