use super::*;
use image::{Rgba, RgbaImage};
use litepet_core::{
    art::png,
    world::{Body, Ground, Ledge, Rect},
};
use serde_json::{Value, json};
use tempfile::tempdir;

fn sample(n: u32, r: u8, opaque: bool) -> Vec<u8> {
    let im = RgbaImage::from_fn(130 * n, 130, |x, y| {
        let u = (x % 130) as i32 - 64;
        let v = y as i32 - 64;
        if u * u + v * v < 52 * 52 {
            Rgba([r, 35, 51, 255])
        } else {
            Rgba([250, 250, 250, if opaque { 255 } else { 0 }])
        }
    });
    png(&im).unwrap()
}

fn companion(id: &str) -> Value {
    json!({"companion":{"ticket":id,"wish":{
        "name":"布丁","species":"小兔","reason":"想和它分享一颗草莓。","looks":["白色垂耳","灰色立耳"],
        "preferred":1,"temperament":"playful"
    }}})
}

fn living(stage: Stage) -> Member {
    let mut m = Member::new();
    m.accept(Wish::from_personality("cheerful"));
    m.enter(stage);
    m.paid = true;
    m.drawings = [
        "look-0",
        "look-1",
        "young-idle",
        "young-move",
        "young-eat",
        "young-rest",
    ]
    .map(str::to_owned)
    .into();
    if stage == Stage::Adult {
        m.drawings.extend(
            [
                "adult-portrait",
                "adult-idle",
                "adult-move",
                "adult-eat",
                "adult-rest",
            ]
            .map(str::to_owned),
        );
    }
    m
}

fn act(h: &mut Household, d: &Path, id: &str, verb: &str) {
    let mut args = json!({"action":format!("house.{verb}"),"id":id});
    if verb == "start" {
        let f = h.member(id).unwrap();
        let (done, total) = f.progress();
        args["count"] = json!(total - done);
        args["asset"] = json!(f.missing());
    }
    h.command_at(d, &args).unwrap()
}

fn run_art(h: &mut Household, d: &Path, key: &str, slot: bool) -> Job {
    let j = h.next_job_limited(d, true, slot).unwrap();
    assert_eq!(j.asset.as_deref(), Some(key));
    assert_eq!(j.slot, slot);
    let r = if key == "look-1" { 200 } else { 55 };
    h.complete_art(d, &j, &sample(j.frames, r, false)).unwrap();
    j
}

#[test]
fn automatic_wish_and_choice_use_visible_time_and_keep_preferred_reference() {
    let temp = tempdir().unwrap();
    let dir = temp.path();
    let mut h = Household::default();
    h.tick(1, false, true, false, false, "calm");
    h.tick(3600, true, true, false, false, "calm");
    assert_eq!(h.members[0].stage_secs, 0);
    for _ in 0..150 {
        h.tick(12, true, true, false, false, "calm");
    }
    assert_eq!(h.members[0].stage, Stage::Wishing);
    assert!(h.next_job(dir, false).is_none());
    let job = h.next_job(dir, true).unwrap();
    assert!(job.asset.is_none() && job.prompt.contains(&job.ticket));
    assert!(h.next_job(dir, true).is_none());
    let reply = format!("好呀！<pet>{}</pet>", companion(&job.ticket));
    h.complete_text(&job, &reply).unwrap();
    assert!(h.complete_text(&job, &reply).is_err());
    assert_eq!(h.take_line().as_deref(), Some("想和它分享一颗草莓。"));
    assert!(h.next_job_limited(dir, true, false).is_none());
    let look0 = run_art(&mut h, dir, "look-0", true);
    let look1 = run_art(&mut h, dir, "look-1", false);
    assert!(look0.reference.is_none() && look1.reference.is_none());
    assert_eq!(h.members[0].stage, Stage::Choosing);
    assert!(!h.visible().contains(&job.ticket));
    let snap = h.snapshot(dir);
    let thumbnail = std::fs::read(dir.join("companions").join(&job.ticket).join("look-1.thumb.png")).unwrap();
    let thumb = litepet_core::art::decode(&thumbnail).unwrap();
    assert!(thumb.width() < thumb.height());
    assert!(
        snap["members"][0]["looks"][1]
            .as_str()
            .unwrap()
            .starts_with("data:image/png;base64,")
    );
    for _ in 0..50 {
        h.tick(12, true, true, false, false, "calm");
    }
    assert_eq!(h.members[0].chosen, 1);
    for pose in ["idle", "move", "eat", "rest"] {
        let j = run_art(&mut h, dir, &format!("young-{pose}"), false);
        let im = litepet_core::art::decode(&j.reference.unwrap()).unwrap();
        assert_eq!(im.get_pixel(64, 64)[0], 200);
    }
    assert_eq!(h.members[0].stage, Stage::Young);
    h.tick(1, true, true, false, false, "calm");
    assert!(h.take_line().unwrap().contains("布丁"));
    assert!(!h.members[0].first_meeting_pending);
    let sprite = h.frames(dir, 0, 192., false, false).pop().unwrap();
    assert_eq!(sprite.id, job.ticket);
    assert_eq!(sprite.image.dimensions(), (192, 208));
    assert_eq!(sprite.width, 192. * 0.34);
}

#[test]
fn missing_cache_rebuilds_locally_and_missing_original_waits_for_explicit_repair() {
    let tmp = tempdir().unwrap();
    let d = tmp.path();
    let mut f = living(Stage::Young);
    for key in f.drawings.clone() {
        let data = sample(f.frames_for(&key), 104, false);
        art::receive(d, &mut f, &key, &data).unwrap();
    }
    let id = f.id.clone();
    let path = d.join("companions").join(&id);
    std::fs::write(path.join("young-idle.clip.png"), b"incomplete").unwrap();
    std::fs::write(path.join("young-move.clip.png"), b"incomplete").unwrap();
    std::fs::write(path.join("young-move.png"), b"incomplete").unwrap();
    let mut h = Household::default();
    h.members.push(f);
    let frames = h.frames(d, 100, 180., false, false);
    assert_eq!(frames.len(), 1);
    assert!(std::fs::metadata(path.join("young-idle.clip.png")).unwrap().len() > 100);
    assert_eq!(h.snapshot(d)["members"][0]["stats"]["damaged"], true);
    act(&mut h, d, &id, "check");
    h.tick(1, true, true, false, false, "");
    assert!(h.next_job(d, true).is_none());
    act(&mut h, d, &id, "start");
    run_art(&mut h, d, "young-move", false);
    assert!(!h.has_manual());
    assert!(h.next_job(d, true).is_none());
    assert_eq!(h.frames(d, 200, 180., true, false).len(), 1);
    assert_eq!(h.snapshot(d)["members"][0]["stats"]["damaged"], false);
}

#[test]
fn automatic_care_waits_for_an_idle_awake_owner_and_respects_shelter() {
    let tmp = tempdir().unwrap();
    let d = tmp.path();
    let mut f = living(Stage::Young);
    f.stage_secs = 46;
    let id = f.id.clone();
    let mut h = Household::default();
    h.members.push(f);
    h.tick(1, false, false, false, false, "");
    h.tick(1, false, true, true, false, "");
    assert_eq!(h.members[0].meals, 0);
    h.tick(1, false, true, false, false, "");
    assert_eq!(h.members[0].meals, 1);
    h.tick(5, false, true, false, false, "");
    assert_eq!(h.members[0].games, 1);
    h.tick(6, false, true, false, false, "");
    assert_eq!(h.members[0].rests, 1);
    let n = h.members[0].stage_secs;
    act(&mut h, d, &id, "shelter");
    for _ in 0..60 {
        h.tick(12, false, true, false, false, "");
    }
    assert_eq!(h.members[0].stage_secs, n);
    assert_eq!(h.members[0].meals, 1);
    act(&mut h, d, &id, "recall");
    h.tick(1, false, true, false, false, "");
    assert_eq!(h.members[0].meals, 2);
}

#[test]
fn only_the_approved_member_can_dispatch_when_other_animals_are_waiting() {
    let tmp = tempdir().unwrap();
    let d = tmp.path();
    let mut h = Household::default();
    for _ in 0..2 {
        let mut f = living(Stage::Young);
        f.drawings.retain(|a| a != "young-rest");
        art::receive(d, &mut f, "look-0", &sample(1, 91, false)).unwrap();
        h.members.push(f);
    }
    let id = h.members[1].id.clone();
    act(&mut h, d, &id, "start");
    let j = run_art(&mut h, d, "young-rest", false);
    assert_eq!(j.ticket, id);
    assert!(!h.has_manual());
    assert!(h.next_job(d, true).is_none());
    assert_eq!(h.members[0].missing().as_deref(), Some("young-rest"));
}

#[test]
fn manual_permission_ends_at_each_batch_and_does_not_leak_after_restart() {
    let temp = tempdir().unwrap();
    let d = temp.path();
    let mut h = Household::default();
    act(&mut h, d, "", "ask");
    let id = h.members[0].id.clone();
    assert!(h.has_manual());
    assert!(h.next_job(d, false).is_none());
    let j = h.next_job(d, true).unwrap();
    h.complete_text(&j, &companion(&id).to_string()).unwrap();
    assert!(!h.has_manual());
    assert!(h.next_job(d, true).is_none());
    act(&mut h, d, &id, "start");
    run_art(&mut h, d, "look-0", true);
    let mut restored: Household = serde_json::from_value(serde_json::to_value(&h).unwrap()).unwrap();
    assert!(!restored.has_manual());
    assert!(restored.next_job(d, true).is_none());
    run_art(&mut h, d, "look-1", false);
    act(&mut h, d, &id, "defer");
    assert!(h.next_job(d, true).is_none());
    act(&mut h, d, &id, "revisit");
    act(&mut h, d, &id, "choose");
    assert!(!h.has_manual());
    assert!(h.next_job(d, true).is_none());
    assert!(
        h.command_at(
            d,
            &json!({"action":"house.start","id":id,"count":1,"asset":"look-1"})
        )
        .is_err()
    );
    assert!(!h.has_manual());
    act(&mut h, d, &id, "start");
    run_art(&mut h, d, "young-idle", false);
    act(&mut h, d, &id, "stop");
    assert!(!h.has_manual());
    assert!(h.next_job(d, true).is_none());
}

#[test]
fn failed_and_stale_requests_cannot_get_automatic_retries_or_consume_other_tickets() {
    let tmp = tempdir().unwrap();
    let d = tmp.path();
    let mut h = Household::default();
    h.tick(1, true, true, false, true, "snarky");
    let j = h.next_job(d, true).unwrap();
    assert!(h.complete_text(&j, &companion("another").to_string()).is_err());
    assert!(h.next_job(d, true).is_none());
    h.members[0].active_secs = WISH_DUE;
    h.members[0].stage_secs = 120;
    h.tick(1, true, true, false, true, "snarky");
    assert_eq!(h.members[0].wish.as_ref().unwrap().species, "小雀");
    let draw = h.next_job(d, true).unwrap();
    h.failed(&draw, "服务不可用");
    assert!(h.next_job(d, true).is_none());
    act(&mut h, d, &draw.ticket, "start");
    let retry = h.next_job(d, true).unwrap();
    assert!(h.complete_art(d, &draw, &sample(1, 190, false)).is_err());
    assert!(h.complete_art(d, &retry, &sample(1, 190, true)).is_err());
    assert!(h.next_job(d, true).is_none());
    let preview = h.snapshot(d);
    assert!(preview["members"][0]["batch"]["preview"].is_string());
    act(&mut h, d, &draw.ticket, "approve");
    assert_eq!(h.members[0].missing().as_deref(), Some("look-1"));
    assert!(
        h.command_at(d, &json!({"action":"house.approve","id":draw.ticket}))
            .is_err()
    );
}

#[test]
fn successful_asset_survives_a_crash_before_state_commit_without_resubmission() {
    let tmp = tempdir().unwrap();
    let d = tmp.path();
    let mut h = Household::default();
    h.tick(1, true, true, false, false, "");
    act(&mut h, d, "", "local");
    let j = h.next_job(d, true).unwrap();
    let pending = serde_json::to_string(&h).unwrap();
    let mut interrupted: Household = serde_json::from_str(&pending).unwrap();
    act(&mut interrupted, d, &j.ticket, "recover");
    assert!(interrupted.members[0].error.is_some());
    h.complete_art(d, &j, &sample(1, 12, false)).unwrap();
    let mut saved: Household = serde_json::from_str(&pending).unwrap();
    act(&mut saved, d, &j.ticket, "recover");
    assert_eq!(saved.members[0].missing().as_deref(), Some("look-1"));
    assert!(!saved.members[0].requires_slot());
}

#[test]
fn growth_redraws_learned_tricks_from_the_adult_portrait_only_once() {
    let tmp = tempdir().unwrap();
    let d = tmp.path();
    let mut h = Household::default();
    let mut m = living(Stage::Young);
    m.stage_secs = 10800;
    m.meals = 2;
    m.games = 1;
    m.rests = 1;
    let id = m.id.clone();
    art::receive(d, &mut m, "look-0", &sample(1, 110, false)).unwrap();
    h.members.push(m);
    h.live.ready = true;
    assert!(!h.teach(&id, "paw", "伸出一只前爪", 4).unwrap());
    assert!(!h.teach(&id, "paw", "伸出一只前爪", 4).unwrap());
    assert!(h.teach(&id, "../paw", "举爪", 4).is_err());
    assert!(h.pending_trick(&id, "paw"));
    h.tick(1, true, true, true, false, "");
    assert_eq!(h.members[0].stage, Stage::Young);
    run_art(&mut h, d, "young-trick-paw", true);
    assert!(h.teach(&id, "paw", "伸出一只前爪", 4).unwrap());
    assert!(!h.pending_trick(&id, "paw"));
    h.tick(1, true, true, true, false, "");
    assert_eq!(h.members[0].stage, Stage::Growing);
    let portrait = run_art(&mut h, d, "adult-portrait", true);
    assert_eq!(
        litepet_core::art::decode(&portrait.reference.unwrap())
            .unwrap()
            .get_pixel(64, 64)[0],
        110
    );
    for name in ["idle", "move", "eat", "rest", "trick-paw"] {
        let job = run_art(&mut h, d, &format!("adult-{name}"), false);
        assert_eq!(
            litepet_core::art::decode(&job.reference.unwrap())
                .unwrap()
                .get_pixel(64, 64)[0],
            55
        );
    }
    assert_eq!(h.members[0].stage, Stage::Adult);
    assert_eq!(h.size(&id, 100.), Some(47.));
    h.play_trick(&id, "paw").unwrap();
    assert_eq!(h.frames(d, 0, 175., false, false).len(), 1);
}

#[test]
fn more_adoptions_are_optional_and_a_ticket_is_revoked_on_pause_or_use() {
    let tmp = tempdir().unwrap();
    let d = tmp.path();
    let mut h = Household::default();
    h.members.push(living(Stage::Adult));
    h.tick(1, true, true, false, false, "");
    let old = h.adoption_ticket.clone().unwrap();
    let command = |token: &str| {
        let mut a = companion(token)["companion"].clone();
        a["care"] = "adopt".into();
        a
    };
    h.command_at(d, &json!({"action":"house.more","enabled":false}))
        .unwrap();
    assert!(h.answer(&command(&old)).is_err());
    h.command_at(d, &json!({"action":"house.more","enabled":true}))
        .unwrap();
    h.tick(1, true, true, false, false, "");
    let j = h.next_job(d, true).unwrap();
    assert_ne!(j.ticket, old);
    let mut after_restart: Household = serde_json::from_value(serde_json::to_value(&h).unwrap()).unwrap();
    after_restart.tick(1, true, true, false, false, "");
    assert!(after_restart.next_job(d, true).is_none());
    assert!(h.answer(&command(&j.ticket)).is_err());
    h.complete_text(&j, r#"{"companion":null}"#).unwrap();
    assert!(h.adoption_ticket.is_none());
    h.members[0].active_secs = h.next_adoption;
    h.tick(1, true, true, true, false, "");
    let token = h.adoption_ticket.clone().unwrap();
    let a = command(&token);
    h.answer(&a).unwrap();
    assert_ne!(h.members[1].id, token);
    assert!(h.answer(&a).is_err());
    assert_eq!(h.members.len(), 2);
    assert!(
        h.answer(&json!({"ticket":old,"care":"show","members":[]}))
            .is_err()
    );
    assert_eq!(h.visible().len(), 1);
}

#[test]
fn group_games_shelter_pet_trust_and_treat_costs_are_isolated_per_member() {
    let tmp = tempdir().unwrap();
    let d = tmp.path();
    let mut h = Household {
        members: vec![living(Stage::Young), living(Stage::Young)],
        ..Default::default()
    };
    let ids = h.visible();
    let id = &ids[0];
    act(&mut h, d, &ids[1], "select");
    h.care(id, "share").unwrap();
    assert_eq!(h.visible()[0], *id);
    assert_eq!(h.snapshot(d)["selected"], ids[1]);
    assert_eq!(h.contact(id, "share"), Contact::Waiting);
    assert!(h.take_share());
    assert!(!h.take_share());
    h.cancel_share();
    assert_eq!(h.members[0].meals, 0);
    h.care(id, "feed").unwrap();
    h.care(id, "family.play_all").unwrap();
    assert_eq!(h.contact(id, "play_all"), Contact::Waiting);
    h.frames(d, 0, 190., false, false);
    h.frames(d, 3400, 190., false, false);
    assert!(matches!(
        h.contact(id, "play_all"),
        Contact::Active { pass: Some(_), .. }
    ));
    assert_eq!(h.members[0].meals, 1);
    assert_eq!(h.members[1].meals, 0);
    assert!(h.members.iter().all(|m| m.games == 1));
    act(&mut h, d, id, "shelter");
    assert_eq!(h.contact(id, "play_all"), Contact::Done);
    assert!(h.care(id, "nuzzle").is_err());
    assert!(
        h.answer(&json!({"ticket":ids[1],"care":"show","members":[id,"stranger"]}))
            .is_err()
    );
    assert_eq!(h.visible(), vec![ids[1].clone()]);
    h.pat(id);
    assert_eq!(h.members[0].trust_person, 0);
    act(&mut h, d, id, "recall");
    h.care(id, "feed").unwrap();
    assert_eq!(h.members[0].meals, 1);
    h.pat(id);
    h.pat(id);
    assert_eq!(h.members[0].trust_person, 1);
    h.members[0].active_secs += 61;
    h.pat(id);
    assert_eq!(h.members[0].trust_person, 2);
}

#[test]
fn multiple_actors_follow_ledge_edges_and_direct_offsets_expire_after_one_frame() {
    let tmp = tempdir().unwrap();
    let d = tmp.path();
    let mut h = Household::default();
    for n in 0..3 {
        let mut f = living(Stage::Young);
        art::receive(d, &mut f, "young-idle", &sample(4, 70 + n * 30, false)).unwrap();
        h.members.push(f);
    }
    let ground = Ground::Window(42);
    h.scene(
        &[Ledge {
            ground,
            left: 0.,
            right: 650.,
            y: 400.,
        }],
        Rect {
            left: 0.,
            right: 820.,
            top: 0.,
            bottom: 750.,
        },
        Body {
            x: 600.,
            y: 400.,
            ..Default::default()
        },
        Some(ground),
    );
    let mut frames = h.frames(d, 10, 130., false, false);
    assert_eq!(frames.len(), 3);
    assert!(frames.iter().all(|f| f.dx < 0. && f.dy == 0.));
    assert!(frames.windows(2).all(|p| p[0].dx > p[1].dx));
    let id = frames.remove(0).id;
    let home = h.home(&id, 130.);
    h.direct(&id, "idle", 25., -81., true, 142);
    let frame = &h.frames(d, 30, 130., false, false)[0];
    assert_eq!((frame.dx, frame.dy), (25., -81.));
    assert_eq!(h.home(&id, 130.), home);
    assert!(h.frames(d, 50, 130., false, false)[0].dx < 0.);
    h.drag(&id, 500., 200., true);
    assert_eq!(h.frames(d, 60, 130., false, false)[0].dy, -200.);
    h.drag(&id, 500., 200., false);
    for i in 1..40 {
        h.frames(d, 60 + 20 * i, 130., false, false);
    }
    assert!(h.frames(d, 900, 130., false, false)[0].dy.abs() < 1.);
}
