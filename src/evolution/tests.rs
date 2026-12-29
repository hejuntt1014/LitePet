use super::learning::Drawing;
use super::*;
use anyhow::{Result, bail};
use art::{H, W};
use image::Rgba;
use serde_json::{Value, json};
use tempfile::tempdir;

fn poses(n: u32, shade: u8) -> RgbaImage {
    let mut im = RgbaImage::new(W * n, H);
    for (x, y, pixel) in im.enumerate_pixels_mut() {
        if (48..136).contains(&(x % W)) && (36 + x / W..198).contains(&y) {
            *pixel = Rgba([shade, 10, 20, 255]);
        }
    }
    im
}
fn book(shade: u8) -> Book {
    let mut book = Book::default();
    book.insert("idle", "待机", poses(1, shade)).unwrap();
    book.insert("wave", "打招呼", poses(4, shade)).unwrap();
    book
}
fn color(book: &Book, id: &str) -> u8 {
    book.0[id].strip.get_pixel(W / 2, H / 2)[0]
}
fn draw(e: &mut Evolution, book: &Book, v: Value) -> Result<Task> {
    match e.handle(&v, book)? {
        Effect::Draw(task) => Ok(task),
        _ => bail!("未排入绘制"),
    }
}
fn render(task: Task, n: u32, shade: u8) -> Result<Drawing> {
    task.render(|prompt, png| {
        assert!(!prompt.is_empty());
        art::transparent(&art::decode(png)?)?;
        art::png(&poses(n, shade))
    })
}

#[test]
fn learns_once_and_keeps_each_outfits_art_across_restarts() -> Result<()> {
    let temp = tempdir()?;
    let dir = temp.path();
    let mut e = Evolution::default();
    let base = book(20);
    let default = e.materialize(dir, &base)?;
    let task = draw(
        &mut e,
        &default,
        json!({"action":"evo.draw","id":"tiptoe","frames":2}),
    )?;
    assert!(e.pending("tiptoe"));
    assert!(e.next(&default).is_none());
    e.apply(dir, render(task, 2, 55)?)?;
    assert_eq!(e.stride("tiptoe", true), Some(0.45));
    e.install_outfit(dir, "雨衣", &book(185), b"photo", &base)?;
    let look = e.active.clone();
    let rain = e.materialize(dir, &base)?;
    assert_eq!(color(&rain, "idle"), 185);
    assert!(!rain.0.contains_key("tiptoe"));
    assert!(e.known("tiptoe"));
    let redraw = e.next(&rain).unwrap();
    let picture = redraw.render(|_, reference| {
        let im = art::decode(reference)?;
        assert_eq!(im.get_pixel(im.width() / 2, H)[0], 185);
        art::png(&poses(2, 80))
    })?;
    e.handle(&json!({"action":"evo.wear","id":""}), &rain)?;
    assert_eq!(e.apply(dir, picture)?, "");
    let mut e: Evolution = serde_json::from_str(&serde_json::to_string(&e)?)?;
    let default = e.materialize(dir, &base)?;
    assert_eq!(color(&default, "tiptoe"), 55);
    assert_eq!(color(&default, "idle"), 20);
    assert!(e.observe(&json!({"wear":"雨衣"}), 0, &default));
    let rain = e.materialize(dir, &base)?;
    assert_eq!(color(&rain, "tiptoe"), 80);
    assert!(e.next(&rain).is_none());
    e.handle(&json!({"action":"evo.remove","id":look}), &rain)?;
    e.prune(dir);
    assert_eq!(e.look_name(), ORIGINAL_LABEL);
    assert_eq!(color(&e.materialize(dir, &base)?, "tiptoe"), 55);
    assert_eq!(std::fs::read_dir(dir.join("evolution"))?.count(), 1);
    Ok(())
}

#[test]
fn xiaoke_style_switch_preserves_learned_moves_and_outfit_across_restarts() -> Result<()> {
    let temp = tempdir()?;
    let load = || crate::store::Vault::open(temp.path().into()).map(|(_, pet)| pet);
    let mut pet = load()?;
    assert!(crate::hd::is_redrawn("idle", &pet.book.0["idle"]));
    let task = draw(
        &mut pet.soul.evolution,
        &pet.book,
        json!({"action":"evo.draw","id":"tiptoe","frames":2}),
    )?;
    pet.soul.evolution.apply(&pet.dir, render(task, 2, 55)?)?;
    pet.soul
        .evolution
        .install_outfit(&pet.dir, "雨衣", &book(185), b"", &pet.base)?;
    pet.refresh()?;
    pet.switch_art(true)?;
    pet.refresh()?;
    assert_eq!(color(&pet.book, "idle"), 185);
    pet.save()?;
    drop(pet);
    let mut pet = load()?;
    assert_eq!(pet.soul.evolution.look_name(), "雨衣");
    assert_eq!(color(&pet.book, "idle"), 185);
    pet.soul
        .evolution
        .handle(&json!({"action":"evo.wear","id":""}), &pet.book)?;
    pet.refresh()?;
    assert!(!crate::hd::is_redrawn("idle", &pet.book.0["idle"]));
    assert_eq!(color(&pet.book, "tiptoe"), 55);
    pet.switch_art(false)?;
    pet.refresh()?;
    pet.save()?;
    drop(pet);
    let pet = load()?;
    assert!(crate::hd::is_redrawn("idle", &pet.book.0["idle"]));
    assert_eq!(color(&pet.book, "tiptoe"), 55);
    assert!(pet.soul.evolution.has_outfit("雨衣"));
    Ok(())
}

#[test]
fn manual_redraw_is_per_look_and_reversible_and_never_retries_automatically() -> Result<()> {
    let temp = tempdir()?;
    let dir = temp.path();
    let base = book(30);
    let mut e = Evolution::default();
    let current = e.materialize(dir, &base)?;
    let catalog = e.snapshot(&current);
    let idle = catalog["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["pose"]["id"] == "idle")
        .unwrap();
    assert_eq!(idle["pose"]["frames"], 6);
    let msg = json!({"action":"evo.draw","id":"wave","frames":2});
    let task = draw(&mut e, &current, msg.clone())?;
    let failed = render(task, 3, 55);
    assert!(failed.is_err());
    e.failed("错误");
    assert_eq!(color(&e.materialize(dir, &base)?, "wave"), 30);
    assert!(e.next(&current).is_none());
    let task = draw(&mut e, &current, msg)?;
    e.apply(dir, render(task, 4, 130)?)?;
    let modified = e.materialize(dir, &base)?;
    assert_eq!(color(&modified, "wave"), 130);
    assert_eq!(color(&base, "wave"), 30);
    assert_eq!(modified.0["wave"].len(), 4);
    e.handle(&json!({"action":"evo.reset","id":"wave"}), &modified)?;
    assert_eq!(color(&e.materialize(dir, &base)?, "wave"), 30);
    Ok(())
}

#[test]
fn model_only_proposes_legal_new_drawings_and_cannot_change_active_art() -> Result<()> {
    let temp = tempdir()?;
    let dir = temp.path();
    let base = book(47);
    let mut e = Evolution::default();
    e.materialize(dir, &base)?;
    assert!(!e.observe(
        &json!({"learned":[
            {"name":"../steal","prompt":"x","label":"x"},
            {"name":"wave","prompt":"不画这个","label":"冒充的名字","image":"file:///foo"},
            {"id":"unknown","image":"c:\\foo.png"}
        ]}),
        0,
        &base
    ));
    assert!(e.next(&base).is_none());
    assert!(
        e.handle(
            &json!({"action":"evo.draw","id":"../foreign","prompt":"x","label":"x"}),
            &base
        )
        .is_err()
    );
    assert!(
        e.handle(
            &json!({"action":"evo.draw","id":"look","label":"x","prompt":"x"}),
            &base
        )
        .is_err()
    );
    assert!(
        e.handle(&json!({"action":"evo.draw","look":"stale","id":"tiptoe"}), &base)
            .is_err()
    );
    e.observe(&json!({}), 1, &base);
    assert!(e.brief().contains("好感刚刚升级"));
    e.observe(
        &json!({"teach":{"id":"bow","label":"鞠躬","frames":2,"prompt":"微微鞠躬","needs_companion":true,
            "motion":{"kind":"along_surface","stride_per_cycle":0.4,"surfaces":["ground"]}},
            "outfit":{"label":"冬日","prompt":"柔软的围巾","image":"file:///foo"}
        }),
        1,
        &base,
    );
    assert_eq!(e.snapshot(&base)["idea"]["label"], "冬日");
    assert!(e.pending("bow"));
    assert!(e.needs_companion("bow"));
    assert!(e.has_motion("bow"));
    assert_eq!(e.stride("bow", false), Some(0.4));
    assert_eq!(e.stride("bow", true), None);
    assert_eq!(e.look_name(), ORIGINAL_LABEL);
    let task = e.next(&base).unwrap();
    assert_eq!(e.apply(dir, render(task, 2, 200)?)?, "bow");
    let updated = e.materialize(dir, &base)?;
    assert_eq!(color(&updated, "bow"), 200);
    assert!(e.next(&updated).is_none());
    e.handle(&json!({"action":"evo.shift","id":"bow","delta":-1}), &updated)?;
    assert_eq!(e.order(&updated), ["idle", "bow", "wave"]);
    e.handle(
        &json!({"action":"evo.edit","id":"bow","motion":null,"label":"问好"}),
        &updated,
    )?;
    assert!(!e.has_motion("bow"));
    assert_eq!(e.materialize(dir, &base)?.0["bow"].label, "问好");
    Ok(())
}

#[test]
fn alpha_retry_uses_the_received_picture_and_needs_a_manual_action() -> Result<()> {
    let temp = tempdir()?;
    let dir = temp.path();
    let base = book(40);
    let mut e = Evolution::default();
    e.materialize(dir, &base)?;
    let task = draw(&mut e, &base, json!({"action":"evo.draw","id":"sit"}))?;
    let opaque = RgbaImage::from_pixel(500, 140, Rgba([180, 80, 0, 255]));
    let drawing = task.render(|_, _| art::png(&opaque))?;
    assert!(e.apply(dir, drawing).is_err());
    assert!(!e.materialize(dir, &base)?.0.contains_key("sit"));
    assert!(e.next(&base).is_none());
    let task = draw(&mut e, &base, json!({"action":"evo.alpha","id":"sit"}))?;
    let ready = task.render(|_, input| {
        assert_eq!(art::decode(input)?, opaque);
        art::png(&poses(4, 90))
    })?;
    e.apply(dir, ready)?;
    assert!(e.snapshot(&base)["opaque"].is_null());
    assert_eq!(color(&e.materialize(dir, &base)?, "sit"), 90);
    Ok(())
}

#[test]
fn auto_attempts_are_cooled_down_capped_and_recoverable_by_hand() -> Result<()> {
    let mut e = Evolution::default();
    let temp = tempdir()?;
    let base = book(90);
    e.materialize(temp.path(), &base)?;
    assert!(e.request("offer_paw", &base));
    for _ in 0..3 {
        let task = e.next(&base).unwrap();
        assert!(task.render(|_, _| bail!("超时")).is_err());
        e.failed("超时");
        assert!(!e.pending("offer_paw"));
        assert!(e.next(&base).is_none());
        e.attempts.get_mut("/offer_paw").unwrap().at = 0;
    }
    assert!(e.next(&base).is_none());
    assert!(!e.request("offer_paw", &base));
    let retry = draw(&mut e, &base, json!({"action":"evo.draw","id":"offer_paw"}))?;
    e.apply(temp.path(), render(retry, 4, 86)?)?;
    assert_eq!(color(&e.materialize(temp.path(), &base)?, "offer_paw"), 86);
    Ok(())
}

#[test]
fn replacing_a_look_commits_only_complete_rows_and_keeps_all_move_definitions() -> Result<()> {
    let temp = tempdir()?;
    let dir = temp.path();
    let base = book(18);
    let mut e = Evolution::default();
    e.install_outfit(dir, "冬日", &book(75), b"private-photo", &base)?;
    assert!(e.has_outfit(" 冬日 "));
    let old_id = e.active.clone();
    let old = e.materialize(dir, &base)?;
    let task = draw(&mut e, &old, json!({"action":"evo.draw","id":"dance"}))?;
    e.apply(dir, render(task, 8, 142)?)?;
    let mut broken = book(110);
    broken.0.get_mut("wave").unwrap().strip = RgbaImage::new(W * 4, H).into();
    assert!(e.install_outfit(dir, "冬日", &broken, &[], &base).is_err());
    assert_eq!(e.active, old_id);
    assert_eq!(color(&e.materialize(dir, &base)?, "dance"), 142);
    e.install_outfit(dir, "冬日", &book(175), &[], &base)?;
    let current = e.materialize(dir, &base)?;
    assert_ne!(e.active, old_id);
    assert_eq!(e.outfit_labels(), ["冬日"]);
    assert!(!serde_json::to_string(&e)?.contains("private-photo"));
    assert_eq!(color(&current, "idle"), 175);
    assert!(!current.0.contains_key("dance"));
    assert!(
        e.snapshot(&current)["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["pose"]["id"] == "dance" && p["kind"] == "missing")
    );
    let task = e.next(&current).unwrap();
    assert_eq!(e.apply(dir, render(task, 8, 95)?)?, "dance");
    assert_eq!(color(&e.materialize(dir, &base)?, "dance"), 95);
    e.prune(dir);
    assert_eq!(std::fs::read_dir(dir.join("evolution"))?.count(), 3);
    Ok(())
}

#[test]
fn missing_files_do_not_destroy_the_base_or_trigger_paid_recovery() -> Result<()> {
    let temp = tempdir()?;
    let dir = temp.path();
    let base = book(17);
    let mut e = Evolution::default();
    e.materialize(dir, &base)?;
    let task = draw(&mut e, &base, json!({"action":"evo.draw","id":"sit"}))?;
    e.apply(dir, render(task, 4, 105)?)?;
    let strip = &e.learned("sit").unwrap().variants[""];
    std::fs::remove_file(storage::path(dir, &strip.blob)?)?;
    let restored = e.materialize(dir, &base)?;
    assert_eq!(color(&restored, "idle"), 17);
    assert!(!restored.0.contains_key("sit"));
    assert!(e.next(&restored).is_none());
    e.install_outfit(dir, "海风", &book(125), &[], &base)?;
    let strip = &e.looks[0].clips["idle"];
    std::fs::remove_file(storage::path(dir, &strip.blob)?)?;
    assert_eq!(color(&e.materialize(dir, &base)?, "idle"), 17);
    assert_eq!(e.look_name(), ORIGINAL_LABEL);
    assert!(!e.runtime.notice.is_empty());
    Ok(())
}

#[test]
fn a_late_result_cannot_commit_over_a_newer_request_or_change_its_eligibility() -> Result<()> {
    let temp = tempdir()?;
    let dir = temp.path();
    let base = book(18);
    let mut e = Evolution::default();
    e.materialize(dir, &base)?;
    let first = draw(
        &mut e,
        &base,
        json!({"action":"evo.draw","id":"dance","frames":2}),
    )?;
    let late = render(first, 2, 50)?;
    e.failed("超时");
    let current = draw(
        &mut e,
        &base,
        json!({"action":"evo.draw","id":"dance","frames":2}),
    )?;
    assert!(e.apply(dir, late).is_err());
    assert!(e.pending("dance"));
    assert_eq!(e.apply(dir, render(current, 2, 80)?)?, "dance");
    let now = e.materialize(dir, &base)?;
    assert_eq!(color(&now, "dance"), 80);
    let _redraw = draw(
        &mut e,
        &now,
        json!({"action":"evo.draw","id":"dance","needs_companion":true}),
    )?;
    e.failed("图片未生成");
    assert!(!e.needs_companion("dance"));
    assert_eq!(color(&e.materialize(dir, &base)?, "dance"), 80);
    Ok(())
}

#[test]
fn a_wear_and_teach_in_the_same_reply_targets_the_new_body() -> Result<()> {
    let temp = tempdir()?;
    let dir = temp.path();
    let mut base = book(14);
    base.insert("wash_face", "洗脸", poses(6, 32))?;
    let mut e = Evolution::default();
    e.install_outfit(dir, "雨天", &book(89), &[], &base)?;
    let new = e.materialize(dir, &base)?;
    e.handle(&json!({"action":"evo.wear","id":""}), &new)?;
    e.materialize(dir, &base)?;
    assert!(e.observe(&json!({"wear":"雨天","teach":"wash_face"}), 0, &base));
    let current = e.materialize(dir, &base)?;
    assert!(e.pending("wash_face"));
    let task = e.next(&current).unwrap();
    let drawing = task.render(|_, ref_png| {
        let frame = art::decode(ref_png)?;
        assert_eq!(frame.get_pixel(W / 2, H / 2)[0], 89);
        art::png(&poses(6, 148))
    })?;
    assert_eq!(e.apply(dir, drawing)?, "wash_face");
    assert_eq!(color(&e.materialize(dir, &base)?, "wash_face"), 148);
    Ok(())
}
