//! All organizer tests use the isolated branch; no real desktop, Shell or
//! clipboard operations.
use super::*;
use std::{
    fs,
    io::{Cursor, Read},
    ptr,
};
use tempfile::{TempDir, tempdir};

struct Fixture {
    _tmp: TempDir,
    home: PathBuf,
    folder: PathBuf,
}
impl Fixture {
    fn make() -> Result<Self> {
        let tmp = tempdir()?;
        let home = tmp.path().join("state");
        let folder = tmp.path().join("隔离文件夹");
        fs::create_dir(&folder)?;
        Ok(Self {
            _tmp: tmp,
            home,
            folder,
        })
    }
    fn desk(&self) -> Result<Desk> {
        Desk::open(&self.home, Some(self.folder.clone()))
    }
}

fn call(desk: &mut Desk, msg: Value) -> Result<Vec<Value>> {
    desk.command(ptr::null_mut(), &msg)
}
fn wait(desk: &mut Desk) -> Result<Vec<Value>> {
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        let events = desk.tick(Instant::now());
        if events.iter().any(|v| v.get("items").is_some()) {
            return Ok(events);
        }
        if let Some(error) = events.iter().find_map(|v| v["toast"].as_str()) {
            anyhow::bail!("{error}")
        }
        ensure!(Instant::now() < until, "目录扫描未完成");
        thread::sleep(Duration::from_millis(8));
    }
}
fn first(desk: &mut Desk) -> Result<String> {
    call(desk, json!({"do":"start"}))?;
    wait(desk)?;
    Ok(desk.current.entries[0].id.clone())
}

#[test]
fn isolated_scan_never_publishes_paths_or_dispatches_shell_calls() -> Result<()> {
    let f = Fixture::make()?;
    fs::write(f.folder.join("附件.LNK"), b"sample")?;
    fs::write(f.folder.join("~$hidden.txt"), b"hidden")?;
    let hidden = f.folder.join("hidden.txt");
    fs::write(&hidden, b"hidden")?;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, SetFileAttributesW};
    let wide: Vec<u16> = hidden.as_os_str().encode_wide().chain([0]).collect();
    assert_ne!(
        unsafe { SetFileAttributesW(wide.as_ptr(), FILE_ATTRIBUTE_HIDDEN) },
        0
    );
    fs::write(f.home.with_extension("txt"), b"outside")?;
    let mut d = f.desk()?;
    assert_eq!(call(&mut d, json!({"do":"start"}))?, [json!({"layout":null})]);
    let output = wait(&mut d)?;
    let items = output.iter().find_map(|v| v["items"].as_array()).unwrap();
    assert_eq!(items.len(), 1);
    let item = &items[0];
    assert_eq!(item["name"], "附件");
    assert_eq!(item["ext"], "lnk");
    assert_eq!(item["sys"], false);
    assert_eq!(item["source"], "personal");
    assert!(!item.to_string().contains("隔离文件夹"));
    for op in [
        "open",
        "cut",
        "copy",
        "delete",
        "menu",
        "properties",
        "paste",
        "cancelCut",
        "into",
        "settings",
        "drop",
    ] {
        assert!(
            call(&mut d, json!({"do":op,"paths":[item["path"]]})).is_err(),
            "{op}"
        );
    }
    let original = f.folder.join("附件.LNK");
    assert!(call(&mut d, json!({"do":"rename","path":original,"name":"wrong"})).is_err());
    assert!(
        d.dropped(ptr::null_mut(), vec![f.home.with_extension("txt")], None, false)
            .is_err()
    );
    call(&mut d, json!({"do":"rename","path":item["path"],"name":"笔记"}))?;
    assert_eq!(fs::read(f.folder.join("笔记.LNK"))?, b"sample");
    Ok(())
}

#[test]
fn stale_identity_rename_collision_and_escape_are_rejected() -> Result<()> {
    let f = Fixture::make()?;
    let p = f.folder.join("a.txt");
    fs::write(&p, b"first")?;
    fs::write(f.folder.join("b.txt"), b"protected")?;
    let mut d = f.desk()?;
    let id = first(&mut d)?;
    for bad in [
        "..",
        "..\\outside",
        "a/b",
        "bad?",
        "a:stream",
        "aux.txt",
        "COM1",
        "trailing.",
        "b.txt",
    ] {
        assert!(
            call(&mut d, json!({"do":"rename","path":id,"name":bad})).is_err(),
            "{bad}"
        );
    }
    assert_eq!(fs::read(f.folder.join("b.txt"))?, b"protected");
    fs::rename(&p, f.folder.join("parked.txt"))?;
    fs::write(&p, b"second")?;
    assert!(call(&mut d, json!({"do":"rename","path":id,"name":"x.txt"})).is_err());
    assert_eq!(fs::read(&p)?, b"second");
    call(&mut d, json!({"do":"list"}))?;
    let events = wait(&mut d)?;
    let parked = d.current.entries.iter().find(|x| x.name == "parked.txt").unwrap();
    assert!(events.contains(&json!({"renamed":[id,parked.id]})));
    assert!(d.current.entries.iter().all(|e| e.id != id));
    Ok(())
}

#[test]
fn loose_icon_positions_belong_only_to_known_layout_ids() -> Result<()> {
    let f = Fixture::make()?;
    fs::write(f.folder.join("清单.txt"), b"sample")?;
    let mut d = f.desk()?;
    let id = first(&mut d)?;
    let layout =
        json!({"boxes":[],"loose":{(id.clone()):[3,1]},"free":{(id.clone()):[285.5,112.0]},"gone":{}});
    call(&mut d, json!({"do":"save","layout":layout}))?;
    for invalid in [
        json!({"invalid":[2,4]}),
        json!({(id.clone()):[-1.0,44.0]}),
        json!({(id):[2.0,150000.0]}),
    ] {
        let mut modified = layout.clone();
        modified["free"] = invalid;
        assert!(call(&mut d, json!({"do":"save","layout":modified})).is_err());
    }
    drop(d);
    let mut d = f.desk()?;
    assert_eq!(call(&mut d, json!({"do":"start"}))?[0]["layout"], layout);
    Ok(())
}

#[test]
fn per_group_style_is_checked_before_it_can_replace_an_existing_layout() -> Result<()> {
    let f = Fixture::make()?;
    let mut d = f.desk()?;
    let layout = json!({"boxes":[{"id":3,"name":"颜色","x":0,"y":5,"w":340,"h":170,
        "items":[],"style":{"material":"liquid","tint":"#dcd4ff","bend":47,"icon":52,"text":14}}],
        "loose":{},"gone":{}});
    call(&mut d, json!({"do":"save","layout":layout}))?;
    for patch in [
        json!({"tint":"#abcd"}),
        json!({"bend":101}),
        json!({"icon":0}),
        json!({"material":"texture"}),
        json!({"blur":1,"css":"display:none"}),
    ] {
        let mut invalid = layout.clone();
        invalid["boxes"][0]["style"] = patch;
        assert!(call(&mut d, json!({"do":"save","layout":invalid})).is_err());
    }
    drop(d);
    let mut restored = f.desk()?;
    let saved = call(&mut restored, json!({"do":"start"}))?;
    let look = &saved[0]["layout"]["boxes"][0]["style"];
    assert_eq!(look["material"], "liquid");
    assert_eq!(look["tint"], "#dcd4ff");
    assert_eq!(look["bend"], 47);
    assert_eq!(look["icon"], 52);
    assert_eq!(look["radius"], 10);
    Ok(())
}
#[test]
fn exported_layout_moves_to_another_desktop_by_file_name() -> Result<()> {
    let f = Fixture::make()?;
    fs::write(f.folder.join("账本.xlsx"), b"a")?;
    let mut d = f.desk()?;
    let id = first(&mut d)?;
    call(
        &mut d,
        json!({"do":"save","layout":{"boxes":[{"id":9,"name":"常用","x":8,"y":8,"w":300,"h":200,"items":[id]}],
            "loose":{},"gone":{}}}),
    )?;
    let text = String::from_utf8(d.portable()?)?;
    assert!(text.contains("账本.xlsx") && !text.contains(&id));

    // A full path from another organizer counts by its name alone.
    let g = Fixture::make()?;
    fs::write(g.folder.join("账本.xlsx"), b"b")?;
    fs::write(g.folder.join("散.txt"), b"c")?;
    let mut e = g.desk()?;
    call(&mut e, json!({"do":"start"}))?;
    wait(&mut e)?;
    let file = g.home.with_file_name("in.json");
    fs::write(
        &file,
        r#"{"boxes":[{"id":1,"name":"常用","x":8,"y":8,"w":300,"h":200,"items":["C:\\Old\\账本.XLSX","C:\\Old\\没有.txt"]}],
            "loose":{"C:\\Old\\散.txt":[2,3]},"mood":"rain"}"#,
    )?;
    let got = e.adopt(&portable::Portable::read(&file)?)?;
    let named = |n: &str| {
        e.current
            .entries
            .iter()
            .find(|x| x.name.contains(n))
            .unwrap()
            .id
            .clone()
    };
    assert_eq!(got["imported"]["missing"], 1);
    assert_eq!(got["layout"]["boxes"][0]["items"], json!([named("账本")]));
    assert_eq!(got["layout"]["loose"][named("散")], json!([2, 3]));
    Ok(())
}
#[test]
fn layout_is_visual_only_and_recovers_after_corruption() -> Result<()> {
    let f = Fixture::make()?;
    let p = f.folder.join("a.txt");
    fs::write(&p, b"unchanged")?;
    let mut d = f.desk()?;
    let id = first(&mut d)?;
    let layout = json!({"boxes":[{"id":5,"name":"测试","x":3.25,"y":2.0,"w":210.0,"h":160.0,
        "fold":true,"lock":false,"big":true,"items":[id]}],"loose":{},"gone":{}});
    call(&mut d, json!({"do":"save","layout":layout}))?;
    let mut invalid = layout.clone();
    invalid["boxes"][0]["items"] = json!([p]);
    assert!(call(&mut d, json!({"do":"save","layout":invalid})).is_err());
    let mut revised = layout.clone();
    revised["boxes"][0]["name"] = "另一组".into();
    call(&mut d, json!({"do":"save","layout":revised}))?;
    drop(d);
    let mut reopened = f.desk()?;
    assert_eq!(call(&mut reopened, json!({"do":"start"}))?[0]["layout"], revised);
    wait(&mut reopened)?;
    assert_eq!(reopened.current.entries[0].id, id);
    let file = fs::read_dir(&f.home)?
        .flatten()
        .find(|e| e.path().extension().is_some_and(|e| e == "json"))
        .unwrap();
    fs::write(file.path(), "{broken")?;
    let mut recovered = f.desk()?;
    assert_eq!(call(&mut recovered, json!({"do":"start"}))?[0]["layout"], layout);
    assert_eq!(fs::read(&p)?, b"unchanged");
    Ok(())
}

#[test]
fn new_files_claim_distinct_names_and_have_openable_office_parts() -> Result<()> {
    let f = Fixture::make()?;
    let mut d = f.desk()?;
    call(&mut d, json!({"do":"start"}))?;
    wait(&mut d)?;
    for kind in ["txt", "txt", "folder", "folder", "docx", "xlsx"] {
        let result = call(&mut d, json!({"do":"new","kind":kind}))?;
        let name = result[0]["landing"][0].as_str().unwrap();
        let target = f.folder.join(name);
        assert_eq!(target.is_dir(), kind == "folder");
        assert!(result.iter().any(|m| m["rename"].is_string()));
        if matches!(kind, "docx" | "xlsx") {
            let mut zip = zip::ZipArchive::new(Cursor::new(fs::read(target)?))?;
            zip.validate_header_consistency()?;
            let part = if kind == "docx" {
                "word/document.xml"
            } else {
                "xl/worksheets/sheet1.xml"
            };
            for name in ["[Content_Types].xml", "_rels/.rels", part] {
                let mut body = String::new();
                zip.by_name(name)?.read_to_string(&mut body)?;
                let mut reader = quick_xml::Reader::from_str(&body);
                while !matches!(reader.read_event()?, quick_xml::events::Event::Eof) {}
            }
        }
    }
    assert!(f.folder.join("新建文本文档 (2).txt").exists());
    assert!(f.folder.join("新建文件夹 (2)").exists());
    assert_eq!(fs::read_dir(f.folder)?.count(), 6);
    Ok(())
}

#[test]
fn native_notifications_detect_writes_and_replacement_without_refresh() -> Result<()> {
    let f = Fixture::make()?;
    let mut d = f.desk()?;
    call(&mut d, json!({"do":"start"}))?;
    wait(&mut d)?;
    let path = f.folder.join("文稿.txt");
    fs::write(&path, b"one")?;
    wait(&mut d)?;
    let entry = d.current.entries[0].clone();
    files::local_external(&path)?;
    fs::write(&path, b"second")?;
    wait(&mut d)?;
    assert_eq!(entry.id, d.current.entries[0].id);
    assert_ne!(entry.revision(), d.current.entries[0].revision());
    fs::rename(&path, f.home.with_extension("old"))?;
    fs::write(&path, b"third")?;
    let events = wait(&mut d)?;
    let id = &d.current.entries[0].id;
    assert_ne!(&entry.id, id);
    assert!(events.contains(&json!({"replaced":[entry.id,id]})));
    assert!(!events.iter().any(|e| e.get("renamed").is_some()));
    assert!(entry.verify().is_err());
    Ok(())
}

#[test]
fn renamed_file_reconnects_to_layout_after_restart() -> Result<()> {
    let f = Fixture::make()?;
    let from = f.folder.join("a.txt");
    fs::write(&from, b"file")?;
    let mut d = f.desk()?;
    let old = first(&mut d)?;
    let layout = json!({"boxes":[],"loose":{(old.clone()):[1,2]},"gone":{}});
    call(&mut d, json!({"do":"save","layout":layout}))?;
    drop(d);
    fs::rename(from, f.folder.join("b.txt"))?;
    let mut d = f.desk()?;
    assert_eq!(call(&mut d, json!({"do":"start"}))?[0]["layout"], layout);
    let updates = wait(&mut d)?;
    assert_eq!(updates[0]["renamed"], json!([old, d.current.entries[0].id]));
    Ok(())
}

#[test]
fn directory_identity_prevents_redirecting_new_files_and_paste_targets() -> Result<()> {
    let f = Fixture::make()?;
    let mine = files::Root::inspect(f.folder.clone())?;
    let child = f.folder.join("target");
    fs::create_dir(&child)?;
    let before = mine.entry(child.clone())?;
    let dest = before.destination()?;
    fs::rename(&child, f.folder.join("old"))?;
    fs::create_dir(&child)?;
    assert!(before.destination().is_err());
    assert!(create::new(&dest, "txt").is_err());
    fs::rename(&f.folder, f.home.with_extension("old"))?;
    fs::create_dir(&f.folder)?;
    assert!(create::new(&mine, "txt").is_err());
    assert_eq!(fs::read_dir(&f.folder)?.count(), 0);
    Ok(())
}

#[test]
fn duplicate_names_from_two_roots_keep_their_origin_and_separate_ids() -> Result<()> {
    let f = Fixture::make()?;
    fs::create_dir(&f.home)?;
    let mut entries = Vec::new();
    let mine = files::Root::inspect(f.folder.clone())?;
    let public = files::Root::inspect(f.home.clone())?;
    for root in [&mine, &public] {
        fs::write(root.path.join("same.txt"), b"sample")?;
        root.scan(&mut entries)?;
    }
    assert_ne!(entries[0].id, entries[1].id);
    let a = entries[0].json(Some(&mine));
    let b = entries[1].json(Some(&mine));
    assert_eq!(a["name"], b["name"]);
    assert_eq!(a["source"], "personal");
    assert_eq!(b["source"], "public");
    let (clsid, label) = locations::ICONS[2];
    let bin = Entry::system(clsid, label, true).json(Some(&mine));
    assert_eq!(bin["source"], "system");
    assert_eq!(bin["bin"], true);
    Ok(())
}

#[test]
fn a_staged_cut_checks_the_original_identity_without_reading_the_clipboard() -> Result<()> {
    let f = Fixture::make()?;
    let original = f.folder.join("report.txt");
    fs::write(&original, b"original")?;
    let mut d = f.desk()?;
    first(&mut d)?;
    let entry = d.current.entries[0].clone();
    let paths = vec![original.clone()];
    let stamp = actions::Staged {
        sequence: 41,
        cut: true,
        entries: vec![entry],
    };
    assert!(stamp.owns_cut(41) && !stamp.owns_cut(0) && !stamp.owns_cut(42));
    stamp.verify(&paths, true, 41)?;
    assert!(stamp.verify(&paths, false, 41).is_err());
    assert!(d.verify_paste(&paths, true, 41, true).is_err());
    d.staged = Some(stamp);
    d.verify_paste(&paths, true, 41, true)?;
    assert!(d.verify_paste(&paths, true, 41, false).is_err());
    assert!(d.verify_paste(&paths, true, 0, true).is_err());
    assert!(d.verify_paste(&paths, true, 42, true).is_err());
    d.verify_paste(&paths, false, 42, false)?;
    fs::rename(&original, f.folder.join("previous.txt"))?;
    fs::write(&original, b"replacement")?;
    call(&mut d, json!({"do":"list"}))?;
    wait(&mut d)?;
    assert!(d.verify_paste(&paths, true, 41, true).is_err());
    assert!(!d.expire_staged(0));
    assert!(!d.expire_staged(41));
    assert!(d.expire_staged(42));
    assert!(d.staged.is_none());
    assert_eq!(fs::read(original)?, b"replacement");
    Ok(())
}

#[test]
fn cache_keeps_unmodified_icons_and_discards_late_worker_replies() -> Result<()> {
    let f = Fixture::make()?;
    let a = f.folder.join("a.txt");
    fs::write(&a, b"old")?;
    fs::write(f.folder.join("b.txt"), b"other")?;
    let mut d = f.desk()?;
    first(&mut d)?;
    let old = d.current.entries.clone();
    let event = |e: &Entry| {
        Event::Icon(
            e.id.clone(),
            Icon {
                stamp: e.revision(),
                uri: "icon".into(),
            },
        )
    };
    for e in &old {
        assert!(d.send.try_send(event(e)).is_ok());
    }
    d.tick(Instant::now());
    assert_eq!(d.icons.len(), 2);
    fs::write(&a, b"new revision")?;
    wait(&mut d)?;
    assert!(d.icons.contains_key(&old[1].id));
    assert!(!d.icons.contains_key(&old[0].id));
    assert!(d.send.try_send(event(&old[0])).is_ok());
    let updates = d.tick(Instant::now());
    assert!(!updates.iter().any(|event| event.get("icons").is_some()));
    assert!(!d.icons.contains_key(&old[0].id));
    Ok(())
}

#[test]
fn real_rename_takes_priority_over_previous_occupant_of_the_same_slot() -> Result<()> {
    let f = Fixture::make()?;
    let a = f.folder.join("a.txt");
    let b = f.folder.join("b.txt");
    fs::write(&a, b"A")?;
    fs::write(&b, b"B")?;
    let mut d = f.desk()?;
    let id = first(&mut d)?;
    fs::rename(&b, f.home.with_extension("outside"))?;
    fs::rename(&a, &b)?;
    call(&mut d, json!({"do":"list"}))?;
    let updates = wait(&mut d)?;
    assert!(updates.contains(&json!({"renamed":[id,d.current.entries[0].id]})));
    assert!(!updates.iter().any(|v| v.get("replaced").is_some()));
    Ok(())
}
