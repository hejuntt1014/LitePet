use super::*;

fn draft() -> Value {
    json!({"id":0,"revision":1,"prompt":"蓝色小海獭","style":"plush","count":3,"selected":0,
        "candidates":[null,null,null],"rows":[{"key":"idle","label":"待机"},{"key":"jump","label":"跳跃"}],
        "persona":{"name":"小蓝","personality":"gentle"},"corrections":{},"job":null})
}

#[test]
fn typing_and_manual_save_survive_snapshots_and_late_replies() {
    let mut d = draft();
    let mut editor = State::default();
    assert!(editor.load(&d, true));
    assert!(editor.form.input("studio.prompt", "蓝色小海獭，戴帽子", 0));
    editor.form.count = 4;
    assert!(!editor.load(&d, false));
    assert_eq!(editor.data()["prompt"], "蓝色小海獭，戴帽子");
    editor.pending = Some(Pending {
        sequence: 9,
        manual: true,
        typed: true,
        accepted: None,
    });
    editor.result(&json!({"request":8,"ok":false}));
    assert!(editor.pending.is_some() && editor.can_edit());
    editor.result(&json!({"request":9,"ok":true,"id":7,"revision":2}));
    d["id"] = 7.into();
    d["revision"] = 2.into();
    assert!(!editor.load(&d, false));
    assert!(editor.pending.is_none());
    assert_eq!(editor.form.count, 4);
    assert_eq!(editor.data()["prompt"], "蓝色小海獭，戴帽子");
    d["id"] = 8.into();
    d["revision"] = 3.into();
    assert!(editor.load(&d, false));
    assert_eq!(editor.form.count, 3);
    assert_eq!(editor.data()["prompt"], "蓝色小海獭");
}

#[test]
fn costs_count_only_missing_drawings_and_notes_are_variant_scoped() {
    let mut d = draft();
    let mut form = Form::read(&d);
    assert_eq!(form.preview_calls(&d), 3);
    assert!(!has_looks(&d));
    d["candidates"][0] = json!({"ready":true});
    d["candidates"][1] = json!({"ready":false,"opaque":true});
    d["rows"][0]["result"] = json!({"ready":true});
    d["rows"][1]["result"] = json!({"error":"不透明"});
    assert_eq!(form.preview_calls(&d), 2);
    assert!(has_rows(&d));
    assert_eq!(missing_rows(&d), 1);
    assert!(form.input("studio.repair.0.jump", "跳高些", 0));
    assert!(!form.input("studio.repair.1.jump", "低头", 0));
    assert_eq!(form.payload()["corrections"]["jump"], "跳高些");
    assert!(form.payload()["source"].is_null());
    assert!(form.payload()["calls"].is_null());
}

#[test]
fn partial_adoption_and_overwriting_an_outfit_require_the_correct_owner() {
    let mut d = draft();
    let form = Form::read(&d);
    d["outfit"] = true.into();
    d["owner"] = "海獭".into();
    d["outfitFor"] = "otter".into();
    let looks = json!(["小蓝"]);
    assert!(adoption(&d, &form, &json!("elsewhere"), &looks, true).is_err());
    assert!(adoption(&d, &form, &json!("otter"), &looks, false).is_err());
    let dialog = adoption(&d, &form, &json!("otter"), &looks, true).unwrap();
    assert!(dialog.replace && dialog.question.contains("静态立绘") && dialog.question.contains("专属动作"));
    let mut invalid = form;
    invalid.persona["name"] = "默认造型".into();
    assert!(adoption(&d, &invalid, &json!("otter"), &looks, true).is_err());
}

#[test]
fn direction_playback_can_pause_and_resume_at_the_selected_frame() {
    let mut player = review::Playback::default();
    player.select("look_b".into(), 8);
    assert_eq!(player.tick(7, 16), 8);
    assert_eq!(player.tick(8, 16), 9);
    player.seek(15);
    assert_eq!(player.tick(12, 16), 15);
    player.toggle();
    assert_eq!(player.tick(3, 16), 15);
    assert_eq!(player.tick(4, 16), 0);
    player.select("jump".into(), 0);
    assert_eq!(player.tick(4, 5), 0);
}

#[test]
fn a_rejected_request_unlocks_the_existing_form_without_switching_history() {
    let d = draft();
    let mut editor = State::default();
    editor.load(&d, true);
    editor.form.input("studio.prompt", "新描述", 0);
    editor.pending = Some(Pending {
        sequence: 11,
        manual: false,
        typed: false,
        accepted: None,
    });
    assert!(editor.locked());
    editor.result(&json!({"request":11,"ok":false,"id":0,"revision":1}));
    assert!(!editor.locked());
    assert!(!editor.load(&d, false));
    assert_eq!(editor.form.prompt, "新描述");
    assert_eq!(editor.data()["id"], 0);
}

#[test]
fn newly_committed_form_can_report_the_save_before_the_acknowledgement() {
    let mut d = draft();
    let mut editor = State::default();
    editor.load(&d, true);
    editor.pending = Some(Pending {
        sequence: 12,
        manual: true,
        typed: true,
        accepted: None,
    });
    editor.form.input("studio.name", "小蓝莓", 0);
    d["id"] = 15.into();
    d["revision"] = 2.into();
    d["savedRequest"] = 12.into();
    assert!(!editor.load(&d, false));
    editor.result(&json!({"request":12,"ok":true,"id":15,"revision":2}));
    assert_eq!(editor.form.name(), "小蓝莓");
    assert_eq!(editor.data()["id"], 15);
    assert!(!editor.locked());
}
