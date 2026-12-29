use super::*;
use crate::store::{Vault, now};
use image::{Rgba, RgbaImage};
use litepet_core::art::{H, W};
use serde_json::json;
use tempfile::tempdir;

fn strip(frames: u32) -> RgbaImage {
    RgbaImage::from_fn(frames * W, H, |x, y| {
        if (28..144).contains(&(x % W)) && (30..190).contains(&y) {
            Rgba([1, 99, (x / W) as u8, 255])
        } else {
            Rgba([0; 4])
        }
    })
}

fn id() -> String {
    Uuid::new_v4().to_string()
}

fn private_profile() -> Result<Header> {
    let mut soul = Soul::default();
    soul.persona.name = "点点".into();
    Ok(Header {
        profile: serde_json::to_value(soul)?,
        base: vec![Motion {
            id: "idle".into(),
            label: "待机".into(),
            frames: 1,
        }],
        records: 0,
    })
}

fn file(header: &Header, last: Option<&[u8]>) -> Result<Vec<u8>> {
    let mut out = Writer::new();
    out.json(header, META_LIMIT)?;
    out.bytes(&art::webp(&strip(1))?, art::MAX_FILE)?;
    if let Some(data) = last {
        out.bytes(data, art::MAX_FILE)?;
    }
    Ok(out.finish())
}

#[test]
fn xiaoke_roundtrip_keeps_life_and_logs_but_never_grants_permissions() -> Result<()> {
    let root = tempdir()?;
    let (mut vault, mut pet) = Vault::open(root.path().into())?;
    pet.soul.persona.notes = "怕打雷，喜欢奶茶".into();
    pet.soul.persona.call_user = "小初".into();
    pet.soul.vitals.love(42.);
    pet.soul.senses.countdown(12, now());
    pet.soul.senses.add("喝茶", now() + 3600, now())?;
    pet.soul.senses.prefs.window = true;
    pet.soul.senses.prefs.screenshot = true;
    pet.soul.senses.prefs.typing = true;
    pet.soul.senses.prefs.reflection = true;
    pet.soul.senses.prefs.report_secs = 900;
    pet.soul.screenshot_base = "PRIVATE_DESTINATION".into();
    pet.soul.history.recent.insert("wave-welcome".into(), now());
    pet.log("user", "晚上好")?;
    pet.log("pet", "喵！")?;
    pet.log("memory", "喜欢奶茶")?;
    pet.log("diary", "一起看了流星")?;
    pet.save()?;
    fs::write(pet.dir.join("unlisted.txt"), "PRIVATE_SOURCE")?;
    let data = backup(&pet.dir)?;
    for private in ["PRIVATE_DESTINATION", "PRIVATE_SOURCE", "SQLite format 3"] {
        assert!(
            !data
                .windows(private.len())
                .any(|window| window == private.as_bytes())
        );
    }
    let key = id();
    restore(root.path(), &key, &data)?;
    assert_eq!(vault.prefs.current, "xiaoke");
    let restored = Pet::open(root.path(), &key)?;
    assert_eq!(restored.soul.persona, pet.soul.persona);
    assert_eq!(restored.soul.rules, pet.soul.rules);
    assert_eq!(restored.soul.vitals.affection, 42.);
    assert_eq!(restored.soul.history.recent, pet.soul.history.recent);
    assert_eq!(restored.soul.senses.reminders[0].text, "喝茶");
    assert_eq!(restored.soul.senses.timer.as_ref().unwrap().minutes, 12);
    assert!(restored.soul.screenshot_base.is_empty());
    let prefs = restored.soul.senses.prefs;
    assert!(
        !prefs.window && !prefs.screenshot && !prefs.typing && !prefs.reflection && prefs.report_secs == 0
    );
    for kind in ["chat", "diary", "memory"] {
        assert_eq!(restored.records(kind, 8)?, pet.records(kind, 8)?);
    }
    assert_eq!(restored.base.0.len(), pet.base.0.len());
    for (key, clip) in &pet.base.0 {
        assert_eq!(restored.base.0[key].strip, clip.strip);
    }
    assert!(!restored.dir.join("unlisted.txt").exists());
    vault.card(&restored)?;
    assert_eq!(vault.gallery.len(), 2);
    restored.log("memory", "第二条记忆")?;
    assert_eq!(restored.records("memory", 4)?.len(), 2);
    assert_eq!(pet.records("memory", 4)?.len(), 1);
    Ok(())
}

#[test]
fn unknown_targets_invalid_attachments_and_corruption_never_publish_a_partial_pet() -> Result<()> {
    let root = tempdir()?;
    let dir = root.path();
    let mut header = private_profile()?;
    let data = file(&header, None)?;
    for bad in [
        "xiaoke",
        "../pet",
        "../",
        "C:\\temp",
        Uuid::nil().to_string().as_str(),
    ] {
        assert!(restore(dir, bad, &data).is_err());
    }
    let key = id();
    let target = dir.join("pets").join(&key);
    let mut bad = data.clone();
    bad[30] ^= 0x01;
    for invalid in [&bad[..], &data[..data.len() - 1], b"SQLite format 3\0"] {
        assert!(restore(dir, &key, invalid).is_err());
        assert!(!target.exists());
    }
    let extra = file(&header, Some(b"other"))?;
    assert!(restore(dir, &key, &extra).is_err());
    assert!(!target.exists());
    header.profile["games"]["custom"] = json!([{
        "game":{"id":"g-0123456789abcdef0123","version":1,"name":"棋盘",
            "about":"","help":"","icon":"棋","width":400,"height":300},
        "previous":null
    }]);
    let invalid = file(&header, Some(b"not a game"))?;
    assert!(restore(dir, &key, &invalid).is_err());
    assert!(!target.exists());
    header.profile["games"]["custom"][0]["game"]["id"] = "../../bad".into();
    assert!(restore(dir, &key, &file(&header, None)?).is_err());
    assert!(!target.exists());
    restore(dir, &key, &data)?;
    let db = fs::read(target.join(DB))?;
    assert!(restore(dir, &key, &data).is_err());
    assert_eq!(db, fs::read(target.join(DB))?);
    Ok(())
}

fn add_wardrobe(pet: &mut Pet) -> Result<()> {
    let mut outfit = Book::default();
    outfit.insert("idle", "待机", strip(1))?;
    pet.soul
        .evolution
        .install_outfit(&pet.dir, "雨衣", &outfit, &[], &pet.base)?;
    let mut data = serde_json::to_value(&pet.soul.evolution)?;
    data["looks"][0]["thumb"] = "INVALID_INLINE_PREVIEW".into();
    let look = data["active"].as_str().unwrap().to_owned();
    let blob = Uuid::new_v4().simple().to_string();
    fs::write(
        pet.dir.join("evolution").join(format!("{blob}.webp")),
        art::webp(&strip(3))?,
    )?;
    data["learned"] = json!([{
        "pose":{"id":"bow","label":"鞠躬","frames":3,"prompt":"鞠躬后起身","motion":null,"needs_companion":false},
        "variants":{(look):{"blob":blob,"label":"鞠躬","frames":3}}
    }]);
    pet.soul.evolution = serde_json::from_value(data)?;
    Ok(())
}

fn add_companion(pet: &mut Pet) -> Result<String> {
    let member = Uuid::new_v4().simple().to_string();
    let dir = pet.dir.join("companions").join(&member);
    fs::create_dir_all(&dir)?;
    let poses = [
        ("look-0", 1),
        ("look-1", 1),
        ("young-idle", 4),
        ("young-move", 6),
        ("young-eat", 4),
        ("young-rest", 4),
        ("young-trick-paw", 3),
    ];
    for (key, n) in poses {
        let data = art::png(&strip(n))?;
        fs::write(dir.join(format!("{key}.png")), &data)?;
        fs::write(dir.join(format!("{key}.clip.png")), &data)?;
    }
    pet.soul.household = serde_json::from_value(json!({
        "selected":member,"members":[{
            "id":member,"stage":"young","active_secs":4500,"trust_owner":3,
            "wish":{"name":"雪团","species":"兔子","reason":"一起吃草","looks":["灰色","白色"],"preferred":1},
            "chosen":1,"drawings":poses.map(|p|p.0),"reserved":"old-ticket",
            "lessons":{"paw":{"trick":"paw","frames":3,"drawing":"伸爪"}}
        }],"adoption_ticket":"old-token","considering":true
    }))?;
    Ok(member)
}

fn add_game(pet: &mut Pet) -> Result<String> {
    let game = "g-abcdef0123456789abcd";
    let page = |version: u32| {
        json!({
            "id":game,"version":version,"name":"棋盘","icon":"棋",
            "about":"棋盘","help":"轮流下棋","width":420,"height":360
        })
    };
    let dir = pet.dir.join("games");
    fs::create_dir(&dir)?;
    for n in [1, 2] {
        let html =
            format!("<html><title>{n}</title><script>function finish(){{ pet.end('draw') }}</script></html>");
        fs::write(dir.join(format!("{game}-{n}.html")), html)?;
    }
    pet.soul.games = serde_json::from_value(json!({
        "custom":[{"game":page(2),"previous":page(1)}],
        "scores":{(game):{"played":4,"draws":1,"saved":{"turn":3}}},"auto":true
    }))?;
    Ok(game.into())
}

#[test]
fn restores_assets_from_verified_references_and_pauses_automatic_work() -> Result<()> {
    let root = tempdir()?;
    let local = id();
    restore(root.path(), &local, &file(&private_profile()?, None)?)?;
    let mut pet = Pet::open(root.path(), &local)?;
    add_wardrobe(&mut pet)?;
    let companion = add_companion(&mut pet)?;
    let game = add_game(&mut pet)?;
    pet.save()?;
    let data = backup(&pet.dir)?;
    let key = id();
    restore(root.path(), &key, &data)?;
    let mut other = Pet::open(root.path(), &key)?;
    assert_eq!(other.soul.evolution.look_name(), "雨衣");
    assert_eq!(*other.book.0["bow"].strip, strip(3));
    let wardrobe = serde_json::to_value(&other.soul.evolution)?;
    assert!(
        wardrobe["looks"][0]["thumb"]
            .as_str()
            .unwrap()
            .starts_with("data:image/webp;base64,")
    );
    assert!(other.soul.evolution.next(&other.book).is_none());
    let household = serde_json::to_value(&other.soul.household)?;
    assert_eq!(household["members"][0]["trust_owner"], 3);
    assert!(household["members"][0]["reserved"].is_null());
    assert!(household["adoption_ticket"].is_null());
    assert_eq!(household["pause_drawings"], true);
    assert_eq!(household["pause_adoptions"], true);
    assert_eq!(
        other.soul.household.visible().as_slice(),
        std::slice::from_ref(&companion)
    );
    other.soul.household.tick(1, true, true, false, true, "gentle");
    assert!(other.soul.household.next_job(&other.dir, true).is_none());
    let picture = other
        .dir
        .join("companions")
        .join(companion)
        .join("young-trick-paw.clip.png");
    assert_eq!(art::decode(&fs::read(picture)?)?, strip(3));
    assert!(!other.soul.games.auto_ready());
    let games = serde_json::to_value(&other.soul.games)?;
    assert_eq!(games["scores"][&game]["saved"]["turn"], 3);
    for n in [1, 2] {
        let path = format!("games/{game}-{n}.html");
        assert_eq!(fs::read(pet.dir.join(&path))?, fs::read(other.dir.join(&path))?);
    }
    // A missing previous version cannot produce an apparently usable backup.
    fs::remove_file(pet.dir.join(format!("games/{game}-1.html")))?;
    assert!(backup(&pet.dir).is_err());
    Ok(())
}

#[test]
fn recomputed_checksum_cannot_authorize_unsafe_asset_ids_or_oversized_state() -> Result<()> {
    let root = tempdir()?;
    let mut h = private_profile()?;
    h.profile["household"]["members"] = json!([{"id":"../other","stage":"waiting"}]);
    assert!(restore(root.path(), &id(), &file(&h, None)?).is_err());
    let mut h = private_profile()?;
    h.profile["evolution"]["looks"] = json!([{
        "id":"0123456789abcdef0123456789abcdef","label":"衣服","thumb":"",
        "clips":{"idle":{"frames":1,"label":"待机","blob":"../other"}}
    }]);
    assert!(restore(root.path(), &id(), &file(&h, None)?).is_err());
    let mut h = private_profile()?;
    h.profile["vitals"]["pats"] = u32::MAX.into();
    assert!(restore(root.path(), &id(), &file(&h, None)?).is_err());
    assert!(!root.path().join("pets").exists());
    Ok(())
}

#[test]
fn untrusted_profile_can_never_switch_on_model_or_desktop_access() -> Result<()> {
    let root = tempdir()?;
    let mut h = private_profile()?;
    h.profile["senses"]["prefs"] = json!({
        "screenshot":true,"window":true,"typing":true,"music":true,"notices":true,
        "system":true,"reflection":true,"report_secs":120,"focus_minutes":45
    });
    h.profile["screenshot_base"] = "PRIVATE_DESTINATION".into();
    h.profile["games"]["auto"] = true.into();
    h.profile["household"]["pause_drawings"] = false.into();
    h.profile["household"]["pause_adoptions"] = false.into();
    h.profile["evolution"]["suggestions"] = json!([{
        "pose":{"id":"bow","label":"鞠躬","frames":4,"prompt":"鞠躬以后起身",
            "needs_companion":false,"motion":null},"origin":"brain","look":""
    }]);
    h.profile["settings"] = json!({"ai":true,"auto_draw":true});
    let bytes = file(&h, None)?;
    let key = id();
    restore(root.path(), &key, &bytes)?;
    let mut pet = Pet::open(root.path(), &key)?;
    let prefs = pet.soul.senses.prefs;
    assert_eq!(prefs.focus_minutes, 45);
    assert_eq!(prefs.report_secs, 0);
    assert!(
        !prefs.screenshot
            && !prefs.window
            && !prefs.typing
            && !prefs.music
            && !prefs.notices
            && !prefs.system
            && !prefs.reflection
    );
    assert!(pet.soul.screenshot_base.is_empty());
    assert!(!pet.soul.games.auto_ready());
    assert!(pet.soul.evolution.next(&pet.book).is_none());
    let family = pet.soul.household.snapshot(&pet.dir);
    assert_eq!(family["auto"], false);
    assert_eq!(family["more"], false);
    assert!(!root.path().join("settings.sqlite3").exists());
    Ok(())
}
