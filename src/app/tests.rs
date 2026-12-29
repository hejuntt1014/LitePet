use super::*;
use litepet_core::life::Persona;
use tempfile::tempdir;

#[test]
fn xiaoke_moves_storage_and_offline_habit_survive_restart() -> Result<()> {
    let tmp = tempdir()?;
    let (mut vault, mut owner) = Vault::open(tmp.path().into())?;
    assert_eq!(owner.book.0.len(), 24);
    assert_eq!(owner.book.0.values().map(art::Clip::len).sum::<u32>(), 139);
    assert_eq!(owner.soul.rules.len(), 5);
    let original = owner.soul.persona.name.clone();
    let reply = r#"{"say":"记住啦","remember":["喝茶"],"rules":[{"id":"tea","play":"stretch","on":"busy","min":50,"say":"喝口水"}]}"#;
    let d = agent::decision(&owner, reply, Source::Owner)?;
    for memory in d.reply.remember {
        owner.log("memory", &memory)?;
    }
    litepet_core::rules::apply(&mut owner.soul.rules, d.reply.habits);
    owner.soul.vitals.pat(now());
    owner.save()?;
    let id = Uuid::new_v4().to_string();
    let mut single = art::Book::default();
    single.insert("idle", "待机", owner.book.first())?;
    vault.install(
        &id,
        Persona {
            name: "茶茶".into(),
            ..Default::default()
        },
        &single,
        vec![],
    )?;
    let new = vault.select(&id)?;
    assert!(new.records("memory", 10)?.is_empty());
    assert_eq!(new.soul.vitals.affection, 0.);
    drop((vault, new, owner));
    let (mut vault, active) = Vault::open(tmp.path().into())?;
    assert_eq!(active.id, id);
    let pet = vault.select("xiaoke")?;
    assert_eq!(pet.soul.persona.name, original);
    assert!(pet.soul.vitals.affection > 0.);
    assert_eq!(pet.records("memory", 1)?[0]["text"], "喝茶");
    assert!(pet.soul.rules.iter().any(|r| r.id == "tea" && r.min == 50));
    assert!(vault.select("../other").is_err());
    Ok(())
}
#[test]
fn only_the_portrait_row_is_decoded_when_opening_a_new_profile() -> Result<()> {
    let home = tempdir()?;
    let (_, pet) = Vault::open(home.path().into())?;
    for (id, clip) in &pet.book.0 {
        assert_eq!(clip.strip.is_decoded(), id == "idle", "{id}");
        assert!(crate::hd::bundled_webp(clip).is_some());
    }
    let _ = pet.book.0["wave"].frame(1);
    assert!(pet.base.0["wave"].strip.is_decoded());
    assert!(!pet.book.0["dance"].strip.is_decoded());
    Ok(())
}

#[test]
fn desktop_pet_is_opt_in_and_preserves_existing_visibility_on_relaunch() -> Result<()> {
    let home = tempdir()?;
    for (expected, next) in [(false, true), (true, false), (false, false)] {
        let (mut vault, _pet) = Vault::open(home.path().into())?;
        assert_eq!(vault.prefs.show, expected);
        vault.prefs.show = next;
        vault.save()?;
    }
    Ok(())
}

#[test]
fn quotas_persist_and_are_shared_across_pets() -> Result<()> {
    let tmp = tempdir()?;
    let (mut v, _) = Vault::open(tmp.path().into())?;
    assert!(!v.can_draw());
    v.prefs.auto_draw = true;
    v.prefs.art_limit = 1;
    v.prefs.auto_limit = 1;
    v.save()?;
    assert!(v.can_report() && v.can_draw());
    v.count("evolution", 1)?;
    v.count("auto", 1)?;
    v.count("tokens", 73)?;
    drop(v);
    let (v, _) = Vault::open(tmp.path().into())?;
    assert!(!v.can_report() && !v.can_draw());
    assert_eq!(v.usage.tokens, 73);
    Ok(())
}
#[test]
fn provider_settings_do_not_store_request_secrets() -> Result<()> {
    let mut s = store::Settings::default();
    let mut msg =
        json!({"chat":s.chat,"image":s.image,"chatKey":"discarded-sample","imageKey":"discarded-sample"});
    s.configure(&mut msg, false)?;
    assert!(!serde_json::to_string(&s)?.contains("discarded-sample"));
    assert!(msg["chatKey"].is_null() && msg["imageKey"].is_null());
    Ok(())
}

#[test]
fn naps_end_on_return_but_manual_rest_survives_activity_and_relaunch() -> Result<()> {
    let mut s = store::Soul::default();
    assert!(!s.update_sleep(3600, false, false));
    assert!(!s.update_sleep(240, true, true));
    assert!(s.update_sleep(240, true, false) && s.asleep);
    let mut s: store::Soul = serde_json::from_value(serde_json::to_value(&s)?)?;
    assert!(s.update_sleep(0, true, false) && !s.asleep);
    s.vitals.energy = 15.;
    assert!(s.update_sleep(241, false, false) && s.asleep);
    s.manual_sleep = true;
    let mut s: store::Soul = serde_json::from_value(serde_json::to_value(&s)?)?;
    assert!(!s.update_sleep(0, false, false) && s.asleep);
    s.wake();
    assert!(!s.asleep && !s.manual_sleep);
    Ok(())
}

#[test]
fn screenshots_require_this_pets_explicit_destination() {
    let mut s = store::Soul::default();
    let service = "https://service.invalid/v1";
    s.senses.prefs.screenshot = true;
    assert!(s.check_screenshot_destination(service));
    assert!(!s.senses.prefs.screenshot);
    s.senses.prefs.screenshot = true;
    s.screenshot_base = service.to_owned();
    assert!(!s.check_screenshot_destination(service));
    assert!(s.check_screenshot_destination("https://service.invalid/other"));
    assert!(!s.senses.prefs.screenshot && s.screenshot_base.is_empty());
    assert!(!s.check_screenshot_destination(service));
    assert!(!s.senses.prefs.screenshot);
}

#[test]
fn desktop_reports_are_separate_from_owner_history_and_tool_requests() -> Result<()> {
    let root = tempdir()?;
    let (_, mut pet) = Vault::open(root.path().into())?;
    pet.log("user", "private-conversation")?;
    pet.log("memory", "private-fact")?;
    pet.soul.persona.notes = "private-notes".into();
    let report = json!({"role":"user","content":"approved-events"});
    let req = agent::assemble(&pet, Source::Observation, report.clone(), true, true)?;
    let wire = serde_json::to_string(&req.messages)?;
    assert!(!wire.contains("private-") && wire.contains("approved-events"));
    let req = agent::assemble(&pet, Source::Owner, report, true, true)?;
    let wire = serde_json::to_string(&req.messages)?;
    assert!(wire.contains("private-conversation") && wire.contains("private-fact"));
    let text = json!({"say":"一起休息吧","emote":"push","mood":3,
        "teach":{"id":"bow"},"game_make":{"idea":"play"},"wear":"默认",
        "companion":{"care":"rename"},"remind":{"minutes":2,"text":"hi"},
        "rules":[{"play":"wave","on":"pat"}],"remember":"screen data","diary":"screen data"})
    .to_string();
    let d = agent::decision(&pet, &text, Source::Observation)?;
    assert_eq!(d.reply.text, "一起休息吧");
    assert_eq!(d.reply.mood, 0.);
    assert!(d.raw.is_null() && d.reply.emote.is_empty() && d.reminder.is_none());
    assert!(d.reply.habits.is_empty() && d.reply.remember.is_empty() && d.reply.diary.is_empty());
    assert_eq!(
        agent::decision(&pet, r#"{"emote":"wave"}"#, Source::Observation)?
            .reply
            .emote,
        "wave"
    );
    assert!(agent::decision(&pet, &text, Source::Attachment).is_err());
    assert!(agent::decision(&pet, &text, Source::Reflection).is_err());
    Ok(())
}

#[test]
fn revoked_temporary_text_cannot_leave_the_process() -> Result<()> {
    let root = tempdir()?;
    let (_, pet) = Vault::open(root.path().into())?;
    let endpoint = provider::Endpoint {
        provider: provider::Kind::Compatible,
        auth: provider::Auth::None,
        base: "http://127.0.0.1:1/v1".into(),
        ..Default::default()
    };
    let service = || endpoint.connect(Purpose::Chat, &endpoint, "");
    assert!(agent::for_file(&pet, agent::FileInput::Paste(" ".into()), service()?).is_err());
    let job = agent::for_file(&pet, agent::FileInput::Paste("临时内容".into()), service()?)?;
    let result = job(&AtomicBool::new(false));
    assert_eq!(result.err().unwrap().to_string(), "已停止文件处理");
    assert!(pet.records("chat", 10)?.is_empty());
    Ok(())
}

#[test]
fn a_failed_draw_reservation_never_debits_half_a_slot() -> Result<()> {
    let root = tempdir()?;
    let (mut vault, _) = Vault::open(root.path().into())?;
    vault.prefs.auto_draw = true;
    vault.prefs.art_limit = 1;
    let sql = rusqlite::Connection::open(root.path().join("settings.sqlite3"))?;
    sql.execute_batch(
        "CREATE TRIGGER fail_draw BEFORE INSERT ON usage WHEN NEW.kind='draw'
        BEGIN SELECT RAISE(ABORT,'draw unavailable'); END;",
    )?;
    assert!(vault.count_draw(true).is_err());
    vault.refresh_usage()?;
    assert_eq!((vault.usage.draws, vault.usage.evolutions), (0, 0));
    sql.execute_batch("DROP TRIGGER fail_draw")?;
    vault.count_draw(true)?;
    assert!(!vault.can_draw() && vault.count_draw(true).is_err());
    vault.count_draw(false)?;
    assert_eq!((vault.usage.draws, vault.usage.evolutions), (2, 1));
    vault.prefs.art_limit = 0;
    vault.prefs.ai = false;
    assert!(!vault.can_draw());
    Ok(())
}

#[test]
fn specific_snacks_never_spend_a_different_food() {
    let mut v = litepet_core::life::Vitals::default();
    assert!(v.earn(Treat::Candy));
    let fish = v.stash(Treat::Fish);
    assert_eq!(v.feed_treat(Treat::Candy), Fed::Ate(Treat::Candy));
    assert_eq!(v.feed_treat(Treat::Candy), Fed::NoSnacks);
    assert_eq!(v.stash(Treat::Fish), fish);
    assert_eq!(v.feed(), Fed::Ate(Treat::Fish));
    assert_eq!(v.feed_treat(Treat::Fish), Fed::Full);
    assert_eq!(v.stash(Treat::Fish), fish - 1);
}

#[test]
fn missing_pet_keeps_its_card_and_falls_back_with_auto_drawing_off() -> Result<()> {
    let home = tempdir()?;
    let (mut vault, owner) = Vault::open(home.path().into())?;
    let id = Uuid::new_v4().to_string();
    let mut book = art::Book::default();
    book.insert("idle", "待机", owner.book.first())?;
    vault.install(
        &id,
        Persona {
            name: "茶茶".to_owned(),
            ..Default::default()
        },
        &book,
        vec![],
    )?;
    let pet = vault.select(&id)?;
    let file = pet.dir.join("life.sqlite3");
    vault.prefs.auto_draw = true;
    vault.prefs.window.compact = true;
    vault.prefs.wallpaper.theme = "abyss".into();
    vault.prefs.wallpaper.enabled = true;
    vault.prefs.wallpaper.follow = false;
    vault.save()?;
    drop((owner, pet, vault));
    let saved = file.with_extension("saved");
    std::fs::rename(&file, &saved)?;
    let (mut vault, active) = Vault::open(home.path().into())?;
    assert!(vault.recovered);
    assert!(vault.prefs.window.compact);
    assert!(vault.prefs.wallpaper.enabled);
    assert_eq!(vault.prefs.wallpaper.active_theme("spring"), "abyss");
    assert_eq!(active.id, "xiaoke");
    assert!(!vault.prefs.auto_draw);
    assert!(vault.gallery.iter().any(|p| p["id"] == id));
    std::fs::rename(saved, file)?;
    assert_eq!(vault.select(&id)?.soul.persona.name, "茶茶");
    Ok(())
}
