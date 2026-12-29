use super::*;
use crate::{
    evolution::Evolution,
    household::Household,
    playground::{PlayPrefs, Playground},
};
use litepet_core::art::{Book, Clip, H, W};
use physics::{Rig, Scene};
use serde_json::{Value, json};

#[test]
fn routine_edits_survive_restart_and_respect_manual_pause() {
    let mut catalog = Catalog::default();
    let first = json!({"behaviors":{"visit":{"label":"过来","steps":[{"move":"run","to":"cursor","stride":0.35},{"pose":"wave","ms":900}]}}});
    let edit = json!({"behaviors":{"visit":{"label":"问好","steps":[{"pose":"wave","ms":1700}]}}});
    assert!(catalog.apply(&first, 3));
    assert!(catalog.set_enabled("visit", false));
    assert!(catalog.apply(&edit, 6));
    assert!(!catalog.apply(&first, 5));
    assert!(catalog.start("visit", None).is_err());
    let mut loaded: Catalog = serde_json::from_value(serde_json::to_value(catalog).unwrap()).unwrap();
    assert_eq!(loaded.get("visit").unwrap().label, "问好");
    assert!(!loaded.ids().iter().any(|id| id == "visit"));
    assert!(loaded.set_enabled("visit", true));
    assert!(loaded.start("visit", None).is_ok());
    assert!(loaded.apply(&json!({"behaviors":{"visit":{"steps":[]}}}), 7));
    assert!(loaded.get("visit").is_none());
    assert!(loaded.get("cursor_visit").is_some());
}

#[test]
fn invalid_steps_cannot_trigger_unrelated_actions_or_replace_a_good_entry() {
    let mut catalog = Catalog::default();
    let valid = json!({"behaviors":{"safe":{"label":"等一下","steps":[{"wait_ms":75}]}}});
    assert!(catalog.apply(&valid, 5));
    for bad in [
        json!({"desktop":"reset"}),
        json!({"desktop":"climb", "wait_ms":250}),
        json!({"pose":"../invalid", "ms":100}),
        json!({"pose":"wave", "ms":0}),
        json!({"move":"run", "to":"ahead", "stride":4.1}),
        json!({"trick":"paw","frames":2,"drawing":"","owner_pose":"wave"}),
        json!({"trick":"paw","frames":2,"drawing":"挥爪","desktop":"push"}),
        json!({"physics":{"beats":[]}}),
        json!({"physics":{"beats":[{"actor":"owner","ms":1,"motion":{"op":"place","offset":[2.1,0]}}]}}),
        json!({"physics":{"beats":[{"actor":"owner","ms":1,"motion":{"op":"attach","at":"hand"}},
                                    {"actor":"companion","ms":1,"motion":{"op":"attach","at":"back"}}]}}),
    ] {
        assert!(
            !catalog.apply(&json!({"behaviors":{"safe":{"label":"错误","steps":[bad]}}}), 7),
            "{bad}"
        );
    }
    assert_eq!(catalog.get("safe").unwrap().label, "等一下");
    assert!(!catalog.apply(
        &json!({"behaviors":{"too_long":{"label":"超时","steps":vec![json!({"wait_ms":30_000});7]}}}),
        9
    ));
    let mut saved = serde_json::to_value(catalog).unwrap();
    saved["custom"]["broken"] = json!({"steps":[{"desktop":"unknown"}]});
    let read: Catalog = serde_json::from_value(saved).unwrap();
    assert!(read.get("safe").is_some());
    assert!(read.get("broken").is_none());
}

#[test]
fn tricks_and_nested_tracks_require_a_partner_and_collect_each_drawing_once() {
    let mut catalog = Catalog::default();
    let lesson = json!({"trick":"greet","drawing":"抬起前爪，轻轻晃动两下","frames":6});
    assert!(catalog.apply(&json!({"behaviors":{"meet":{
        "label":"见面","steps":[{"trick":"greet","drawing":"抬起前爪，轻轻晃动两下","frames":6,"owner_pose":"wave"},
        {"physics":{"beats":[{"actor":"owner","ms":700,"motion":{"op":"hold"},"owner_pose":"wave","companion_pose":lesson}]}},
        {"together":"share"}]
    }}}), 10));
    let item = catalog.get("meet").unwrap();
    assert!(item.needs_companion);
    assert_eq!(item.owner_drawings(), ["wave", "offer_paw", "eat"]);
    assert_eq!(item.lessons().len(), 1);
    assert!(catalog.start("meet", None).is_err());
    assert!(catalog.start("meet", Some("otter")).is_ok());
    let mut restored: Catalog = serde_json::from_value(serde_json::to_value(catalog).unwrap()).unwrap();
    assert_eq!(restored.get("meet").unwrap().lessons()[0].trick, "greet");
    assert!(restored.set_enabled("companion_greeting", false));
    assert!(restored.start("offer_paw", Some("otter")).is_err());
    assert!(restored.get("shoulder_visit").unwrap().needs_companion);
    assert!(
        restored
            .snapshot()
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["id"] == "meet" && r["steps"] == 3)
    );
}

fn compile(scene: Value, side: f32) -> physics::Clip {
    let stage = physics::Stage {
        home: [side * 64., 0.],
        bounds: Some([-84., -112., 84., 0.]),
        rigs: [
            Rig {
                half: 40.,
                height: 90.,
            },
            Rig {
                half: 18.,
                height: 30.,
            },
        ],
    };
    physics::Clip::compile(serde_json::from_value::<Scene>(scene).unwrap(), stage).unwrap()
}

#[test]
fn mirrored_contact_is_preserved_during_a_jump_even_at_the_edge() {
    for side in [-1., 1.] {
        let clip = compile(
            json!({"beats":[
                {"actor":"companion","ms":500,"motion":{"op":"attach","at":"shoulder","contact":[0.25,0.2]},"owner_pose":"wave","owner_frame":2,"companion_pose":"move"},
                {"actor":"owner","ms":1000,"motion":{"op":"place","offset":[0.9,0.1]},"arc":0.75,"companion_pose":"idle"},
                {"actor":"owner","ms":100,"motion":{"op":"hold"},"owner_pose":"idle"}
            ]}),
            side,
        );
        for ms in [500, 600, 900, 1000, 1300, 1499] {
            let f = clip.sample(ms);
            assert_eq!(f.facing_left, side < 0.);
            assert_eq!(f.owner_frame, Some(2));
            assert_eq!(f.elapsed, ms - 500);
            assert!((f.companion[0] - f.owner[0] - side * (0.66 * 40. + 0.25 * 18.)).abs() < 0.01);
            assert!((f.companion[1] - f.owner[1] + 0.49 * 90. - 0.2 * 30.).abs() < 0.01);
            assert!(f.owner[0].abs() <= 44.01 && f.owner[1] >= -22.01);
            assert!(f.companion[0].abs() <= 66.01);
        }
        assert_eq!(clip.sample(1550).owner_frame, None);
        assert!(!clip.finished(1600));
        let final_frame = clip.sample(2020);
        assert!(clip.finished(2020));
        assert_eq!(final_frame.owner, [0., 0.]);
        assert_eq!(final_frame.companion, [64. * side, 0.]);
    }
}

#[test]
fn releasing_before_the_last_hold_needs_no_automatic_return() {
    let clip = compile(
        json!({"beats":[
            {"actor":"owner","ms":400,"motion":{"op":"touch","at":"head","contact":"hand"}},
            {"actor":"owner","ms":400,"motion":{"op":"release"}},
            {"actor":"companion","ms":300,"motion":{"op":"hold"}}
        ]}),
        1.,
    );
    let [x, y] = clip.sample(400).owner;
    assert_eq!(x, 64. - 0.9 * 40.);
    assert!((y + 0.95 * 30. - 0.18 * 90.).abs() < 0.001);
    assert_eq!(clip.sample(1100).owner, [0., 0.]);
    assert!(clip.finished(1100));
}

#[test]
fn clock_plays_timed_steps_in_order_and_respects_desktop_permissions() {
    let mut catalog = Catalog::default();
    assert!(catalog.apply(&json!({"behaviors":{
        "wave_twice":{"label":"挥手","steps":[{"pose":"wave","ms":300},{"wait_ms":320},{"pose":"wave","ms":200}]},
        "push_game":{"label":"推推看","steps":[{"desktop":"push"}]}
    }}), 1));
    let mut playground = Playground::default();
    let prefs = PlayPrefs::default();
    let mut house = Household::default();
    let mut evolution = Evolution::default();
    let mut book = Book::default();
    for id in ["idle", "wave"] {
        book.0.insert(
            id.into(),
            Clip {
                label: id.into(),
                strip: image::RgbaImage::new(W, H).into(),
            },
        );
    }
    let mut play = |run: &mut Runner, dt| {
        run.play(
            dt,
            Stage {
                playground: &mut playground,
                prefs: &prefs,
                house: &mut house,
                width: 150.,
                allow_drawing: false,
                evolution: &mut evolution,
                book: &book,
            },
        )
    };
    let mut run = catalog.start("wave_twice", None).unwrap();
    let mut shown = Vec::new();
    for _ in 0..24 {
        let Some(f) = play(&mut run, 0.1).unwrap() else {
            break;
        };
        if shown.last() != Some(&f.pose) {
            shown.push(f.pose);
        }
    }
    assert_eq!(shown, ["wave", "", "wave"]);
    assert!(play(&mut run, 0.1).unwrap().is_none());
    let mut delayed = catalog.start("wave_twice", None).unwrap();
    assert_eq!(play(&mut delayed, 0.).unwrap().unwrap().pose, "wave");
    assert_eq!(play(&mut delayed, 0.55).unwrap().unwrap().pose, "");
    assert_eq!(play(&mut delayed, 0.10).unwrap().unwrap().pose, "wave");
    assert!(play(&mut delayed, 0.18).unwrap().is_none());
    assert!(play(&mut catalog.start("push_game", None).unwrap(), 0.).is_err());
    assert!(play(&mut catalog.start("cursor_visit", None).unwrap(), f32::NAN).is_err());
}

#[test]
fn an_unavailable_pose_is_queued_only_with_permission_and_resumes_when_ready() {
    let mut catalog = Catalog::default();
    assert!(catalog.apply(
        &json!({"behaviors":{"clean":{"label":"洗脸","steps":[
            {"pose":"wash_face", "ms":900}
        ]}}}),
        20
    ));
    let mut playground = Playground::default();
    let prefs = PlayPrefs::default();
    let mut house = Household::default();
    let mut evolution = Evolution::default();
    let mut book = Book::default();
    let mut play = |run: &mut Runner, evolution: &mut Evolution, book: &Book, allow_drawing| {
        run.play(
            0.1,
            Stage {
                playground: &mut playground,
                prefs: &prefs,
                house: &mut house,
                width: 160.,
                allow_drawing,
                evolution,
                book,
            },
        )
        .unwrap()
        .unwrap()
        .pose
    };
    let mut local = catalog.start("clean", None).unwrap();
    assert_ne!(play(&mut local, &mut evolution, &book, false), "wash_face");
    assert!(!evolution.pending("wash_face"));
    book.0.insert(
        "waiting".into(),
        Clip {
            label: "等待".into(),
            strip: image::RgbaImage::new(W, H).into(),
        },
    );
    let mut live = catalog.start("clean", None).unwrap();
    assert_eq!(play(&mut live, &mut evolution, &book, true), "waiting");
    assert!(evolution.pending("wash_face"));
    assert_eq!(play(&mut live, &mut evolution, &book, false), "waiting");
    book.0.insert(
        "wash_face".into(),
        Clip {
            label: "洗脸".into(),
            strip: image::RgbaImage::new(W * 4, H).into(),
        },
    );
    assert_eq!(play(&mut live, &mut evolution, &book, false), "wash_face");
}

const FRIEND: &str = "aaaaaaaaaa1111111111111111111111";

fn partner() -> Household {
    serde_json::from_value(json!({
        "members": [{"id":FRIEND, "stage":"adult", "drawings":["adult-idle"]}]
    }))
    .unwrap()
}

#[test]
fn the_companion_window_follows_the_owner_once_then_returns_to_its_station() {
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let folder = dir.path().join("companions").join(FRIEND);
    std::fs::create_dir_all(&folder).unwrap();
    let stripe = image::RgbaImage::from_fn(4 * W, H, |x, y| {
        if (55..135).contains(&(x % W)) && (35..180).contains(&y) {
            image::Rgba([10, 30, 120, 255])
        } else {
            image::Rgba([0; 4])
        }
    });
    std::fs::write(
        folder.join("adult-idle.clip.png"),
        litepet_core::art::png(&stripe).unwrap(),
    )
    .unwrap();
    let mut book = Book::default();
    for id in ["idle", "wave", "offer_paw", "right"] {
        book.0.insert(
            id.into(),
            Clip {
                label: id.into(),
                strip: stripe.clone().into(),
            },
        );
    }
    let mut house = partner();
    let mut evolution = Evolution::default();
    let mut playground = Playground::default();
    let prefs = PlayPrefs::default();
    let mut run = Catalog::default().start("shoulder_visit", Some(FRIEND)).unwrap();
    let mut now = 0;
    let mut tick = |dt: u64| {
        now += dt;
        let owner = run
            .play(
                dt as f32 / 1000.,
                Stage {
                    playground: &mut playground,
                    prefs: &prefs,
                    house: &mut house,
                    width: 150.,
                    allow_drawing: false,
                    evolution: &mut evolution,
                    book: &book,
                },
            )
            .unwrap();
        let buddy = house.frames(dir.path(), now, 150., false, false).pop().unwrap();
        (owner, [buddy.dx, buddy.dy])
    };
    let (greeting, station) = tick(0);
    assert_eq!(greeting.unwrap().pose, "wave");
    let (ready, _) = tick(16);
    assert_eq!(ready.unwrap().hold, Some(2));
    let (_, shoulder) = tick(1500);
    assert!(shoulder[1] < -15.);
    let (walking, carried) = tick(1300);
    assert!(walking.unwrap().offset[0] > 4.);
    assert!((shoulder[0] - carried[0]).abs() < 0.01 && (shoulder[1] - carried[1]).abs() < 0.01);
    let (done, resting) = tick(3500);
    assert!(done.is_none());
    assert_eq!(resting, station);
}

#[test]
fn cancelled_sharing_cannot_consume_another_snack_or_play_an_eating_pose() {
    let mut house = partner();
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let mut run = Catalog::default().start("family.share", Some(FRIEND)).unwrap();
    let mut evolution = Evolution::default();
    let mut playground = Playground::default();
    let mut tick = |house: &mut Household| {
        run.play(
            0.1,
            Stage {
                playground: &mut playground,
                prefs: &PlayPrefs::default(),
                house,
                width: 150.,
                allow_drawing: false,
                evolution: &mut evolution,
                book: &Book::default(),
            },
        )
        .unwrap()
    };
    assert!(tick(&mut house).is_some());
    house.frames(dir.path(), 0, 150., false, false);
    assert!(tick(&mut house).is_some());
    assert!(house.take_share());
    assert!(!house.take_share());
    house.cancel_share();
    assert!(tick(&mut house).is_none());
    assert!(!house.take_share());
}
