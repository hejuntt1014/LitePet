use super::*;
use image::RgbaImage;
use litepet_core::art::{self, ATLAS, H, W};
use rusqlite::Connection;
use std::{
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

fn fixture(n: u32, jump: bool, opaque: bool) -> Vec<u8> {
    let mut im = RgbaImage::new(n * 42, 68);
    for (x, y, p) in im.enumerate_pixels_mut() {
        let i = x / 42;
        let bottom = if jump && i == 2 { 43 } else { 61 };
        if x % 42 >= 8 && x % 42 < 34 && y < bottom && y >= bottom - 32 + i % 2 {
            p.0 = [50, 70 + i as u8 * 10, 140, 255]
        } else if opaque {
            p.0 = [255; 4]
        }
    }
    art::png(&im).unwrap()
}

fn finish(s: &mut Studio) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while s.busy() {
        assert!(Instant::now() < deadline);
        s.poll();
        thread::yield_now();
    }
}
fn batch(s: &Studio, msg: Value) -> Result<Batch> {
    s.plan(&msg, msg["action"].as_str().unwrap())
}

#[test]
fn style_previews_are_transparent_local_thumbnails_and_never_provider_references() -> Result<()> {
    let home = tempfile::tempdir()?;
    let studio = Studio::open(home.path().into())?;
    let samples = style_samples();
    assert_eq!(samples.as_object().unwrap().len(), prompts::STYLES.len());
    assert_eq!(paid_calls(&json!({"action":"studio.samples"})), 0);
    for (style, _) in prompts::STYLES {
        let encoded = samples[style]
            .as_str()
            .unwrap()
            .strip_prefix("data:image/webp;base64,")
            .unwrap();
        let bytes = STANDARD.decode(encoded)?;
        let image = image::load_from_memory_with_format(&bytes, image::ImageFormat::WebP)?;
        assert!(image.color().has_alpha());
        assert_eq!((image.width(), image.height()), (320, 320));
        let rgba = image.into_rgba8();
        assert!(rgba.pixels().any(|p| p[3] < 32));
        assert!(rgba.pixels().any(|p| p[3] > 240));
        let job = batch(
            &studio,
            json!({"action":"studio.generate","style":style,
            "prompt":"戴草帽的海獭","count":1,"calls":1}),
        )?;
        assert!(job.reference.is_none());
        assert_eq!(job.draft.style, style);
    }
    assert!(studio.snapshot()["source"].is_null());
    Ok(())
}
fn draft(s: &mut Studio, count: usize, opaque: bool) {
    let b = batch(
        s,
        json!({"action":"studio.generate","prompt":"穿雨衣的水獭","count":count,"calls":count}),
    )
    .unwrap();
    s.start(b, move |_, _, wide| {
        assert!(!wide);
        Ok(fixture(1, false, opaque))
    })
    .unwrap();
    finish(s)
}

#[test]
fn paused_preview_survives_restart_and_never_repeats_the_first_call() -> Result<()> {
    let home = tempfile::tempdir()?;
    let mut studio = Studio::open(home.path().into())?;
    let msg = json!({"action":"studio.generate","count":2,"prompt":"树叶","calls":2});
    let b = batch(&studio, msg.clone())?;
    let (began, rx) = mpsc::channel();
    let (send, hold) = mpsc::channel();
    studio.start(b, move |_, reference, wide| {
        assert!(reference.is_none() && !wide);
        began.send(())?;
        hold.recv()?;
        Ok(fixture(1, false, false))
    })?;
    rx.recv_timeout(Duration::from_secs(5))?;
    let id = studio.draft.id;
    studio.action(
        &json!({"action":"studio.autosave","id":id,"revision":studio.revision,
                "prompt":"晚到的输入","count":4,"flush":true}),
        None,
    )?;
    assert!(studio.busy());
    assert_eq!(studio.draft.prompt, "树叶");
    assert_eq!(studio.draft.count, 2);
    studio.action(&json!({"action":"studio.stop","id":id}), None)?;
    send.send(())?;
    finish(&mut studio);
    assert_eq!(studio.take_attempts(), 1);
    drop(studio);
    let mut studio = Studio::open(home.path().into())?;
    assert!(!studio.busy());
    assert_eq!(studio.snapshot()["candidates"][0]["ready"], true);
    assert!(batch(&studio, msg).is_err());
    let b = batch(&studio, json!({"action":"studio.generate","calls":1}))?;
    assert_eq!(b.slots, vec![Slot::portrait(1)]);
    studio.start(b, |_, _, _| Ok(fixture(1, false, false)))?;
    finish(&mut studio);
    assert_eq!(studio.take_attempts(), 1);
    assert_eq!(studio.snapshot()["candidates"][1]["ready"], true);
    Ok(())
}

#[test]
fn failed_alpha_requires_explicit_edit_and_partial_adoption_is_opt_in() -> Result<()> {
    let home = tempfile::tempdir()?;
    let mut studio = Studio::open(home.path().into())?;
    draft(&mut studio, 2, true);
    let id = studio.draft.id;
    assert_eq!(studio.take_attempts(), 1);
    assert_eq!(studio.snapshot()["candidates"][0]["opaque"], true);
    assert!(batch(&studio, json!({"action":"studio.hatch","calls":9})).is_err());
    let mut req = json!({"action":"studio.adopt","id":id,"revision":studio.revision,"persona":{"name":"小雨"},"partial":true,"confirm":true,"acceptMissing":true});
    assert!(studio.action(&req, None).is_err());
    drop(studio);
    let mut studio = Studio::open(home.path().into())?;
    let b = batch(
        &studio,
        json!({"action":"studio.alpha","key":"portrait","variant":0,"calls":1}),
    )?;
    studio.start(b, |_, reference, wide| {
        assert!(!wide);
        assert_eq!(
            art::decode(reference.unwrap())?,
            art::decode(&fixture(1, false, true))?
        );
        Ok(fixture(1, false, false))
    })?;
    finish(&mut studio);
    assert_eq!(studio.take_attempts(), 1);
    req["revision"] = studio.revision.into();
    req["acceptMissing"] = false.into();
    assert!(studio.action(&req, None).is_err());
    req["acceptMissing"] = true.into();
    let adoption = studio.action(&req, None)?.unwrap();
    assert_eq!(adoption.book.0["idle"].len(), 1);
    assert_eq!(adoption.persona.name, "小雨");
    assert_eq!(adoption.book.0.len(), 1);
    studio.finish()?;
    studio.action(&json!({"action":"studio.open","id":0,"target":id}), None)?;
    assert_eq!(studio.snapshot()["candidates"][0]["ready"], true);
    Ok(())
}

#[test]
fn hatch_resumes_only_missing_rows_and_bad_repairs_keep_accepted_art() -> Result<()> {
    let home = tempfile::tempdir()?;
    let mut studio = Studio::open(home.path().into())?;
    let base = fixture(1, false, false);
    studio.outfit_idea("otter", "小雨", &base, "天青", "蓝色雨衣")?;
    let id = studio.draft.id;
    let b = batch(&studio, json!({"action":"studio.generate","calls":1}))?;
    assert!(b.reference.is_some());
    studio.start(b, |_, _, _| Ok(fixture(1, false, false)))?;
    finish(&mut studio);
    let b = batch(&studio, json!({"action":"studio.hatch","calls":11,"look":true}))?;
    let mut iter = b.slots.clone().into_iter();
    studio.start(b, move |_, reference, wide| {
        assert!(reference.is_some() && wide);
        let slot = iter.next().unwrap();
        if slot.key == "left" {
            bail!("网络中断")
        }
        Ok(fixture(slot.frames, false, false))
    })?;
    finish(&mut studio);
    assert_eq!(studio.take_attempts(), 4);
    drop(studio);
    let mut studio = Studio::open(home.path().into())?;
    let b = batch(&studio, json!({"action":"studio.hatch","calls":9}))?;
    assert_eq!(b.slots[0].key, "left");
    let mut iter = b.slots.clone().into_iter();
    studio.start(b, move |_, _, _| {
        let slot = iter.next().unwrap();
        Ok(fixture(slot.frames, slot.key == "jump", false))
    })?;
    finish(&mut studio);
    assert_eq!(studio.take_attempts(), 9);
    let review = studio.snapshot();
    assert_eq!(review["focus"], "look_b");
    assert!(!review["otherLook"].as_str().unwrap().is_empty());
    let mut req = json!({"action":"studio.adopt","id":id,"revision":studio.revision,"confirm":true});
    let adoption = studio.action(&req, None)?.unwrap();
    assert_eq!(adoption.outfit_for.as_deref(), Some("otter"));
    assert_eq!(adoption.persona.name, "天青");
    assert_eq!(adoption.book.0.len(), ATLAS.len() + 1);
    let atlas = adoption.book.atlas()?;
    assert_eq!(atlas.dimensions(), (W * 8, H * 11));
    assert_eq!(Book::load(&art::png(&atlas)?)?.0[art::LOOK].len(), 16);
    let retry = batch(&studio, json!({"action":"studio.retry","key":"jump","calls":1}))?;
    studio.start(retry, |_, _, _| Ok(fixture(5, false, false)))?;
    finish(&mut studio);
    assert_eq!(studio.take_attempts(), 1);
    assert!(!studio.notice.is_empty());
    assert!(studio.action(&req, None).is_err());
    req["revision"] = studio.revision.into();
    assert_eq!(studio.action(&req, None)?.unwrap().book.atlas()?, atlas);
    assert_eq!(studio.snapshot()["focus"], "jump");
    assert!(!studio.snapshot()["strip"].as_str().unwrap().is_empty());
    Ok(())
}

#[test]
fn transparent_reference_can_be_used_locally_and_drafts_do_not_mix() -> Result<()> {
    let home = tempfile::tempdir()?;
    let mut studio = Studio::open(home.path().into())?;
    let base = fixture(1, false, false);
    studio.action(
        &json!({"action":"studio.source","id":0,"data":render::uri(&base)}),
        None,
    )?;
    finish(&mut studio);
    let id = studio.draft.id;
    studio.action(&json!({"action":"studio.direct","id":id}), None)?;
    assert_eq!(studio.snapshot()["candidates"][0]["ready"], true);
    studio.outfit("other", "叶子", &base)?;
    assert!(!studio.records.has_candidates());
    assert!(
        studio
            .action(
                &json!({"action":"studio.delete","id":id,"revision":studio.revision,"confirm":true}),
                None
            )
            .is_err()
    );
    studio.action(
        &json!({"action":"studio.delete","id":studio.draft.id,"revision":studio.revision,"confirm":true}),
        None,
    )?;
    assert_eq!(studio.history.as_array().unwrap().len(), 1);
    studio.switch(id)?;
    assert_eq!(studio.snapshot()["candidates"][0]["ready"], true);
    assert_eq!(studio.take_attempts(), 0);
    Ok(())
}

#[test]
fn damaged_drafts_are_isolated_and_recovery_never_rewrites_the_original() -> Result<()> {
    let home = tempfile::tempdir()?;
    let mut studio = Studio::open(home.path().into())?;
    studio.action(&json!({"action":"studio.save","id":0,"prompt":"好稿"}), None)?;
    let valid = studio.draft.id;
    let db = Connection::open(&studio.path)?;
    drop(studio);
    db.execute(
        "INSERT INTO draft(payload) VALUES('not JSON'),(x'fffe'),(?)",
        [r#"{"style":"future","count":1}"#],
    )?;
    let broken = db.last_insert_rowid();
    let studio = Studio::open(home.path().into())?;
    assert_eq!(studio.draft.id, valid);
    assert_eq!(studio.history.as_array().unwrap().len(), 1);
    drop(studio);
    db.execute("UPDATE active SET id=?", [broken])?;
    let mut studio = Studio::open(home.path().into())?;
    assert_eq!(studio.draft.id, 0);
    assert!(studio.draft.prompt.is_empty());
    assert!(!studio.notice.is_empty());
    assert_eq!(
        db.query_row("SELECT id FROM active", [], |r| r.get::<_, i64>(0))?,
        broken
    );
    studio.action(&json!({"action":"studio.open","id":0,"target":valid}), None)?;
    assert_eq!(studio.draft.prompt, "好稿");
    assert!(
        studio
            .action(&json!({"action":"studio.open","id":valid,"target":broken}), None)
            .is_err()
    );
    assert_eq!(studio.draft.id, valid);
    assert_eq!(
        db.query_row("SELECT count(*) FROM draft", [], |r| r.get::<_, i64>(0))?,
        4
    );
    assert_eq!(
        db.query_row("SELECT payload FROM draft WHERE id=?", [broken], |r| r
            .get::<_, String>(0))?,
        r#"{"style":"future","count":1}"#
    );
    Ok(())
}

#[test]
fn form_autosave_survives_close_and_switch_without_changing_the_editor_identity() -> Result<()> {
    let home = tempfile::tempdir()?;
    let mut studio = Studio::open(home.path().into())?;
    studio.action(
        &json!({"action":"studio.save","id":0,"prompt":"之前的作品","manual":true}),
        None,
    )?;
    assert_eq!(studio.snapshot()["notice"], "草稿已保存");
    let original = studio.draft.id;
    studio.switch(0)?;
    let revision = studio.revision;
    for prompt in ["小", "小红", "小红帽"] {
        studio.action(
            &json!({"action":"studio.autosave","id":0,"revision":revision,"prompt":prompt,
            "style":"plush","count":2,"persona":{"name":"红红","personality":"gentle"}}),
            None,
        )?;
        assert_eq!(studio.draft.id, 0);
        assert_eq!(studio.revision, revision);
    }
    drop(studio);
    let mut studio = Studio::open(home.path().into())?;
    assert_eq!(studio.draft.id, 0);
    assert_eq!(studio.draft.prompt, "小红帽");
    assert_eq!(studio.draft.persona.name, "红红");
    assert_eq!(studio.draft.style, "plush");
    assert_eq!(studio.draft.count, 2);
    studio.action(
        &json!({"action":"studio.open","id":0,"revision":studio.revision,
        "target":original,"prompt":"小红帽与狼"}),
        None,
    )?;
    assert_eq!(studio.draft.id, original);
    let list = studio.history.as_array().unwrap();
    assert_eq!(list.len(), 2);
    let archived = list[0]["id"].as_i64().unwrap();
    let old_revision = studio.revision;
    studio.action(
        &json!({"action":"studio.autosave","id":original,"revision":old_revision,
            "prompt":"继续编辑","flush":true}),
        None,
    )?;
    studio.switch(archived)?;
    assert_eq!(studio.draft.prompt, "小红帽与狼");
    assert_eq!(studio.draft.persona.personality, "gentle");
    let late = json!({"action":"studio.autosave","id":original,"revision":old_revision,
        "prompt":"晚到的输入","flush":true});
    studio.action(&late, None)?;
    studio.switch(original)?;
    studio.action(&late, None)?;
    assert_eq!(studio.draft.prompt, "继续编辑");
    assert_eq!(studio.history.as_array().unwrap().len(), 2);
    assert_eq!(studio.take_attempts(), 0);
    Ok(())
}

#[test]
fn fork_keeps_edits_and_reference_without_replacing_or_resubmitting_accepted_art() -> Result<()> {
    let home = tempfile::tempdir()?;
    let mut studio = Studio::open(home.path().into())?;
    let base = fixture(1, false, false);
    studio.action(
        &json!({"action":"studio.source","id":0,"prompt":"原稿","data":render::uri(&base)}),
        None,
    )?;
    finish(&mut studio);
    let original = studio.draft.id;
    studio.action(&json!({"action":"studio.direct","id":original}), None)?;
    let wave = Slot::row(0, "wave", false)?;
    let asset = render::prepare(wave, fixture(4, false, false)).map_err(|f| anyhow::anyhow!(f.error))?;
    let accepted = asset.png.clone();
    studio.store.accept(original, wave, asset)?;
    studio.refresh()?;
    let fork = json!({"action":"studio.fork","id":original,"revision":studio.revision,
        "prompt":"改成灰色的帽子","count":3,"style":"clay","persona":{"name":"灰灰"}});
    studio.action(&fork, None)?;
    assert_ne!(studio.draft.id, original);
    assert_eq!(studio.draft.prompt, "改成灰色的帽子");
    assert_eq!(studio.draft.style, "clay");
    assert_eq!(studio.draft.count, 3);
    assert_eq!(studio.draft.persona.name, "灰灰");
    assert!(studio.records.ready(Slot::source()));
    assert!(!studio.records.has_candidates());
    assert!(studio.action(&fork, None).is_err());
    assert_eq!(studio.history.as_array().unwrap().len(), 2);
    studio.switch(original)?;
    assert_eq!(studio.draft.prompt, "原稿");
    assert!(studio.records.ready(Slot::portrait(0)));
    assert_eq!(studio.store.png(original, Slot::portrait(0))?, base);
    assert_eq!(studio.store.png(original, wave)?, accepted);
    let resume = batch(&studio, json!({"action":"studio.hatch","calls":8}))?;
    assert!(!resume.slots.contains(&wave));
    assert_eq!(studio.take_attempts(), 0);
    Ok(())
}

#[test]
fn typing_coalesces_writes_and_manual_save_promotes_the_form_once() -> Result<()> {
    let home = tempfile::tempdir()?;
    let mut studio = Studio::open(home.path().into())?;
    let observer = Connection::open(&studio.path)?;
    let version = || observer.query_row("PRAGMA data_version", [], |r| r.get::<_, i64>(0));
    let initial = version()?;
    let revision = studio.revision;
    let edit = |text: &str, flush: bool| {
        json!({"action":"studio.autosave","id":0,
        "revision":revision,"prompt":text,"flush":flush})
    };
    for prompt in ["橘", "橘猫", "橘猫戴上眼镜"] {
        studio.action(&edit(prompt, false), None)?;
    }
    assert_eq!(version()?, initial);
    let deadline = Instant::now() + Duration::from_secs(5);
    while version()? == initial {
        assert!(Instant::now() < deadline, "the idle editor never saved");
        assert!(!studio.poll(), "autosaving must not redraw the form");
        thread::sleep(Duration::from_millis(15));
    }
    let saved = version()?;
    studio.action(&edit("橘猫戴上眼镜", true), None)?;
    assert_eq!(version()?, saved);
    studio.action(&json!({"action":"studio.save","id":0,"manual":true}), None)?;
    assert_eq!(studio.history.as_array().unwrap().len(), 1);
    let id = studio.draft.id;
    studio.switch(0)?;
    drop(studio);
    let mut reopened = Studio::open(home.path().into())?;
    assert!(reopened.draft.prompt.is_empty());
    assert_eq!(reopened.history.as_array().unwrap().len(), 1);
    reopened.switch(id)?;
    assert_eq!(reopened.draft.prompt, "橘猫戴上眼镜");
    Ok(())
}

#[test]
fn edits_during_manual_save_follow_only_the_acknowledged_draft() -> Result<()> {
    let home = tempfile::tempdir()?;
    let mut studio = Studio::open(home.path().into())?;
    let revision = studio.revision;
    let save = json!({"action":"studio.save","id":0,"revision":revision,"request":11,
        "manual":true,"prompt":"雨衣"});
    studio.action(&save, None)?;
    let (id, next) = studio.editor();
    assert!(id > 0 && next != revision);
    assert_eq!(studio.snapshot()["savedRequest"], 11);
    assert!(studio.action(&save, None).is_err());
    let mut before_reply = json!({"action":"studio.autosave","id":0,"revision":revision,
        "afterSave":10,"prompt":"雨衣和靴子","flush":true});
    studio.action(&before_reply, None)?;
    assert_eq!(studio.draft.prompt, "雨衣");
    before_reply["afterSave"] = 11.into();
    studio.action(&before_reply, None)?;
    assert_eq!(studio.draft.prompt, "雨衣和靴子");
    assert!(!studio.snapshot()["saved"].as_bool().unwrap());
    drop(studio);
    let mut studio = Studio::open(home.path().into())?;
    assert_eq!(studio.draft.prompt, "雨衣和靴子");
    let existing = studio.revision;
    studio.action(
        &json!({"action":"studio.save","id":id,"revision":existing,
        "request":12,"manual":true}),
        None,
    )?;
    let late = json!({"action":"studio.autosave","id":id,"revision":existing,
        "afterSave":12,"prompt":"绿色雨衣"});
    studio.action(&late, None)?;
    assert_eq!(studio.draft.prompt, "绿色雨衣");
    studio.action(
        &json!({"action":"studio.autosave","id":id,"revision":studio.revision,
        "prompt":"蓝色雨衣"}),
        None,
    )?;
    studio.action(&late, None)?;
    assert_eq!(studio.draft.prompt, "蓝色雨衣");
    assert!(studio.snapshot()["savedRequest"].is_null());
    studio.switch(0)?;
    studio.action(&late, None)?;
    assert_eq!(studio.snapshot()["prompt"], "");
    assert_eq!(studio.history.as_array().unwrap().len(), 1);
    assert_eq!(studio.take_attempts(), 0);
    Ok(())
}

#[test]
fn repair_notes_survive_preview_changes_but_never_cross_appearances_or_forks() -> Result<()> {
    let home = tempfile::tempdir()?;
    let mut studio = Studio::open(home.path().into())?;
    draft(&mut studio, 2, false);
    let id = studio.draft.id;
    let wave = Slot::row(0, "wave", false)?;
    let asset = render::prepare(wave, fixture(4, false, false)).map_err(|f| anyhow::anyhow!(f.error))?;
    studio.store.accept(id, wave, asset)?;
    studio.refresh()?;
    studio.action(
        &json!({"action":"studio.autosave","id":id,"revision":studio.revision,
        "corrections":{"wave":"挥右手","jump":"尚未生成","arbitrary":"忽略"}}),
        None,
    )?;
    studio.action(&json!({"action":"studio.view","id":id,"key":"wave"}), None)?;
    studio.action(&json!({"action":"studio.select","id":id,"variant":1}), None)?;
    assert_eq!(studio.snapshot()["corrections"], json!({"0/wave":"挥右手"}));
    studio.action(&json!({"action":"studio.fork","id":id}), None)?;
    assert_eq!(studio.snapshot()["corrections"], json!({}));
    assert_eq!(studio.take_attempts(), 2);
    drop(studio);
    let mut studio = Studio::open(home.path().into())?;
    studio.switch(id)?;
    assert_eq!(studio.snapshot()["corrections"], json!({"0/wave":"挥右手"}));
    Ok(())
}

#[test]
fn opening_an_outfit_from_another_page_retains_the_unfinished_new_pet() -> Result<()> {
    let home = tempfile::tempdir()?;
    let mut studio = Studio::open(home.path().into())?;
    studio.action(
        &json!({"action":"studio.autosave","id":0,"revision":studio.revision,
            "prompt":"会跳舞的小蘑菇","persona":{"name":"小蘑菇"}}),
        None,
    )?;
    studio.outfit_idea("cat", "小猫", &fixture(1, false, false), "草帽", "戴草帽")?;
    drop(studio);
    let mut studio = Studio::open(home.path().into())?;
    assert_eq!(studio.draft.outfit_for.as_deref(), Some("cat"));
    let drafts = studio.history.as_array().unwrap();
    assert_eq!(drafts.len(), 2);
    studio.switch(drafts[1]["id"].as_i64().unwrap())?;
    assert_eq!(studio.draft.prompt, "会跳舞的小蘑菇");
    assert_eq!(studio.draft.persona.name, "小蘑菇");
    assert!(studio.draft.outfit_for.is_none());
    assert!(studio.snapshot()["source"].is_null());
    assert_eq!(studio.take_attempts(), 0);
    Ok(())
}

#[test]
fn a_broken_asset_index_never_exposes_another_drafts_art() -> Result<()> {
    let home = tempfile::tempdir()?;
    let mut studio = Studio::open(home.path().into())?;
    studio.action(&json!({"action":"studio.save","id":0,"prompt":"坏图"}), None)?;
    let id = studio.draft.id;
    let db = Connection::open(&studio.path)?;
    drop(studio);
    db.execute(
        "INSERT INTO asset(draft,variant,slot,png) VALUES(?,0,'idle','not a blob')",
        [id],
    )?;
    let mut studio = Studio::open(home.path().into())?;
    assert_eq!(studio.draft.id, 0);
    assert!(!studio.notice.is_empty());
    assert!(studio.snapshot()["strip"].as_str().unwrap().is_empty());
    studio.action(
        &json!({"action":"studio.save","id":0,"prompt":"完好的一稿"}),
        None,
    )?;
    let good = studio.draft.id;
    assert!(studio.switch(id).is_err());
    assert_eq!(studio.draft.id, good);
    assert_eq!(
        db.query_row("SELECT id FROM active", [], |r| r.get::<_, i64>(0))?,
        good
    );
    assert_eq!(
        db.query_row("SELECT png FROM asset WHERE draft=?", [id], |r| r
            .get::<_, String>(0))?,
        "not a blob"
    );
    Ok(())
}
