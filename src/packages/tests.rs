use super::*;
use image::{Rgba, RgbaImage, imageops};
use serde_json::{Value, json};
use std::io::{Cursor, Write};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

fn portrait(n: u32, color: u8) -> RgbaImage {
    let mut im = RgbaImage::new(W * n, H);
    for i in 0..n {
        for x in 32..124 {
            for y in 24..194 {
                im.put_pixel(x + i * W, y, Rgba([color, i as u8, 3, 255]));
            }
        }
    }
    im
}

fn sample() -> Result<Book> {
    let mut book = Book::default();
    let mut strip = portrait(1, 212);
    strip.put_pixel(0, 0, Rgba([111, 222, 30, 0]));
    book.insert("idle", "待机", strip)?;
    book.insert("wiggle", "扭扭", portrait(3, 96))?;
    Ok(book)
}

fn persona() -> Persona {
    Persona {
        name: "豆豆".into(),
        personality: "爱吃菠萝".into(),
        call_user: "PRIVATE_OWNER".into(),
        catchphrase: "喵～".into(),
        notes: "PRIVATE_NOTES".into(),
    }
}

fn habit() -> MoveRule {
    MoveRule {
        id: "PRIVATE_ID".into(),
        on: "busy".into(),
        play: "wiggle".into(),
        min: 55,
        hours: "9-17".into(),
        days: "weekday".into(),
        cooldown: 30,
        say: "PRIVATE_TEXT".into(),
        app: "PRIVATE_APP".into(),
        feel: "PRIVATE_FEEL".into(),
        at: "PRIVATE_TIME".into(),
        set_at: 1_234_567_899,
        ..Default::default()
    }
}

fn zip(items: &[(&str, &[u8])]) -> Result<Vec<u8>> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, data) in items {
        writer.start_file(name, options)?;
        writer.write_all(data)?;
    }
    Ok(writer.finish()?.into_inner())
}

fn manifest(data: &[u8]) -> Result<Value> {
    let mut archive = Archive::open(data)?;
    Ok(serde_json::from_slice(&archive.read(MANIFEST)?)?)
}

#[test]
fn partial_book_round_trip_does_not_share_owner_history_or_hidden_pixels() -> Result<()> {
    let data = export(&persona(), &sample()?, None)?;
    let meta = manifest(&data)?;
    assert!(meta.get("habits").is_none());
    assert_eq!(
        meta["persona"],
        json!({"name":"豆豆","personality":"爱吃菠萝","catchphrase":"喵～"})
    );
    let pet = import(&data, "fallback", true)?;
    assert_eq!(pet.persona.call_user, "主人");
    assert!(pet.persona.notes.is_empty());
    assert!(pet.habits.is_empty());
    assert_eq!(pet.book.0["wiggle"].label, "扭扭");
    assert_eq!(*pet.book.0["wiggle"].strip, portrait(3, 96));
    assert_eq!(pet.book.first().get_pixel(0, 0).0, [0; 4]);
    assert!(sheet(&pet.book, false).is_err());
    Ok(())
}

#[test]
fn action_keys_are_data_never_windows_filenames() -> Result<()> {
    let mut book = sample()?;
    book.insert("aux", "伸手", portrait(2, 71))?;
    let file = export(&persona(), &book, None)?;
    let archive = Archive::open(&file)?;
    assert!(archive.names().all(|name| !name.contains("aux")));
    assert_eq!(*import(&file, "", false)?.book.0["aux"].strip, portrait(2, 71));
    Ok(())
}

#[test]
fn schedules_need_consent_at_both_ends_and_never_include_private_fields() -> Result<()> {
    let rules = [
        habit(),
        MoveRule {
            on: "app".into(),
            ..habit()
        },
        MoveRule {
            on: "feel".into(),
            ..habit()
        },
        MoveRule {
            gone: true,
            ..habit()
        },
        MoveRule {
            play: "unknown".into(),
            ..habit()
        },
        MoveRule {
            on: "time".into(),
            at: "25:90".into(),
            ..habit()
        },
        MoveRule {
            on: "battery".into(),
            pct: 22,
            ..habit()
        },
    ];
    let data = export(&persona(), &sample()?, Some(&rules))?;
    let text = manifest(&data)?.to_string();
    assert!(!text.contains("PRIVATE"));
    assert!(!text.contains("1234567899"));
    assert!(import(&data, "", false)?.habits.is_empty());
    let rules = import(&data, "", true)?.habits;
    assert_eq!(rules.len(), 2);
    assert_eq!(
        (&*rules[0].play, rules[0].min, &*rules[0].hours),
        ("wiggle", 55, "9-17")
    );
    assert!(rules[0].say.is_empty());
    assert_eq!(rules[0].set_at, 0);
    assert_eq!(rules[1].pct, 22);
    assert_eq!(rules[1].min, 0);
    Ok(())
}

#[test]
fn zip_rejects_links_ambiguous_names_and_oversized_metadata() -> Result<()> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    writer.add_symlink("pet.json", "somewhere", SimpleFileOptions::default())?;
    assert!(Archive::open(&writer.finish()?.into_inner()).is_err());
    for bad in [
        "../pet.json",
        "a/../pet.json",
        "a\\pet.json",
        "/pet.json",
        "c:pet.json",
        "AUX.png",
        "a/file.js",
        "a/home.exe",
        "a/.hidden.json",
    ] {
        assert!(Archive::open(&zip(&[(bad, b"")])?).is_err(), "{bad}");
    }
    assert!(Archive::open(&zip(&[("PET.json", b""), ("pet.json", b"")])?).is_err());
    let inflated = vec![0; archive::MAX_JSON + 1];
    let data = zip(&[("manifest.json", &inflated)])?;
    assert!(data.len() < 4096);
    assert!(Archive::open(&data).is_err());
    Ok(())
}

#[test]
fn rejects_truncation_bad_checksum_undeclared_resources_and_mismatched_frames() -> Result<()> {
    let data = export(&persona(), &sample()?, None)?;
    assert!(import(&data[..data.len() - 1], "", false).is_err());
    let mut damaged = data.clone();
    let start = damaged
        .windows(8)
        .position(|w| w == b"\x89PNG\r\n\x1a\n")
        .unwrap();
    damaged[start + 25] ^= 0x01;
    assert!(Archive::open(&damaged)?.read("clips/001.png").is_err());
    assert!(import(&damaged, "", false).is_err());
    let mut archive = Archive::open(&data)?;
    let meta = archive.read(MANIFEST)?;
    let idle = archive.read("clips/001.png")?;
    let wiggle = archive.read("clips/002.png")?;
    let group = [
        ("clips/001.png", idle.as_slice()),
        ("clips/002.png", wiggle.as_slice()),
    ];
    let extra = zip(&[(MANIFEST, &meta), group[0], group[1], ("other.json", b"{}")])?;
    assert!(import(&extra, "", false).is_err());
    for (field, value) in [
        ("id", json!("wiggle")),
        ("id", json!("missing_idle")),
        ("id", json!("../bad")),
        ("frames", json!(3)),
        ("source", json!("unknown")),
    ] {
        let mut m = manifest(&data)?;
        m["clips"][0][field] = value;
        let invalid = zip(&[(MANIFEST, &serde_json::to_vec(&m)?), group[0], group[1]])?;
        assert!(import(&invalid, "", false).is_err(), "{field}");
    }
    Ok(())
}

fn full_book() -> Result<Book> {
    let mut book = Book::default();
    for (i, (id, label, n)) in art::ATLAS.into_iter().enumerate() {
        book.insert(id, label, portrait(n, i as u8))?;
    }
    Ok(book)
}

#[test]
fn png_v1_and_webp_v2_retain_frame_order_and_separate_neutral_pose() -> Result<()> {
    let mut book = full_book()?;
    let v1 = sheet(&book, false)?;
    let pet = import(&v1, "小白", false)?;
    assert_eq!(pet.persona.name, "小白");
    assert_eq!(pet.book.0["wave"].strip, book.0["wave"].strip);
    assert!(!pet.book.0.contains_key(art::LOOK));
    book.insert("neutral", "正面", portrait(1, 70))?;
    book.insert(art::LOOK, "环顾", portrait(16, 88))?;
    let v2 = sheet(&book, true)?;
    let pet = import(&v2, "小白", false)?;
    assert_eq!(*pet.book.0["neutral"].strip, portrait(1, 70));
    assert_eq!(*pet.book.0[art::LOOK].strip, portrait(16, 88));
    assert_eq!(pet.book.atlas()?, book.atlas()?);
    Ok(())
}

#[test]
fn hermes_zip_exports_conventional_sheet_only() -> Result<()> {
    let mut book = full_book()?;
    book.insert("neutral", "正面", portrait(1, 70))?;
    book.insert(art::LOOK, "环顾", portrait(16, 90))?;
    book.insert("wiggle", "扭扭", portrait(3, 20))?;
    let bytes = hermes(&persona(), &book)?;
    let archive = Archive::open(&bytes)?;
    assert_eq!(archive.names().count(), 2);
    assert!(archive.names().any(|n| n.ends_with("/pet.json")));
    assert!(archive.names().any(|n| n.ends_with("/spritesheet.webp")));
    let pet = import(&bytes, "", true)?;
    assert_eq!(pet.persona.name, "豆豆");
    assert_eq!(pet.book.0.len(), 9);
    assert_eq!(pet.book.atlas()?, full_book()?.atlas()?);
    Ok(())
}

#[test]
fn bundled_character_imports_from_a_deflated_hermes_folder_and_reopens_as_litepet() -> Result<()> {
    let sheet = include_bytes!("../../assets/xiaoke/spritesheet.webp");
    let metadata = serde_json::to_vec(&json!({
        "id":"xiaoke","displayName":"小可酱","spritesheetPath":"spritesheet.webp"
    }))?;
    let file = zip(&[
        ("xiaoke/pet.json", &metadata),
        ("xiaoke/spritesheet.webp", sheet),
        ("xiaoke/lite-shared.json", br#"{"rules":[]}"#),
    ])?;
    let pet = import(&file, "", false)?;
    assert_eq!(pet.persona.name, "小可酱");
    assert_eq!(pet.book.0.len(), 9);
    let shared = export(&pet.persona, &pet.book, None)?;
    let reopened = import(&shared, "", false)?;
    assert_eq!(reopened.book.atlas()?, sheets::public_pixels(pet.book.atlas()?));
    Ok(())
}

#[test]
fn older_hermes_nine_by_eight_maps_rows_and_mirrors_each_running_frame() -> Result<()> {
    let mut im = RgbaImage::new(W * 9, H * 8);
    for row in 0..6u8 {
        imageops::replace(&mut im, &portrait(3, row), 0, i64::from(row) * i64::from(H));
    }
    let png = art::png(&im)?;
    let pet = import(&png, "豆豆", false)?;
    assert_eq!(*pet.book.0["wave"].strip, portrait(3, 1));
    assert_eq!(*pet.book.0["right"].strip, portrait(3, 2));
    assert_eq!(
        pet.book.0["left"].frame(2),
        imageops::flip_horizontal(&pet.book.0["right"].frame(2))
    );
    let meta = br#"{"displayName":"Mochi","spritesheetPath":"sprite.png","description":"PRIVATE"}"#;
    let shared = br#"{"rules":[{"on":"pat","play":"wave","say":"PRIVATE"}],"learned":[]}"#;
    let archive = zip(&[
        ("mochi/pet.json", meta),
        ("mochi/sprite.png", &png),
        ("mochi/lite-shared.json", shared),
    ])?;
    let pet = import(&archive, "", true)?;
    assert_eq!(pet.persona.name, "Mochi");
    assert!(pet.persona.notes.is_empty());
    assert_eq!(pet.habits.len(), 1);
    assert!(pet.habits[0].say.is_empty());
    assert!(import(&archive, "", false)?.habits.is_empty());
    Ok(())
}
