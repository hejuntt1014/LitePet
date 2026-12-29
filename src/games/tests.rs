use super::*;
use crate::provider::{Auth, Endpoint, Kind, Purpose};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    sync::mpsc::{self, Receiver},
    thread,
};
use tempfile::{TempDir, tempdir};

fn pet() -> Pet<'static> {
    Pet {
        name: "小可酱",
        owner: "阿禾",
        mood: 71.,
        energy: 88.,
        level: 5,
        personality: "爱下棋",
    }
}

fn no_request() -> Result<Service> {
    panic!("unexpected model call")
}

#[derive(Default)]
struct Fixture {
    games: Games,
    rt: Runtime,
}

impl Fixture {
    fn send(&mut self, root: &TempDir, msg: Value) -> Result<Effects> {
        self.rt
            .handle(&mut self.games, root.path(), pet(), &msg, no_request)
    }
    fn event(&mut self, root: &TempDir, data: Value) -> Effects {
        let session = &self.rt.session.as_ref().unwrap().key;
        self.send(
            root,
            json!({"action":"game.event","session":session,"event":data}),
        )
        .unwrap()
    }
    fn state(&self) -> Value {
        self.rt.snapshot(&self.games)
    }
    fn wait(&mut self, root: &TempDir) -> Effects {
        let start = Instant::now();
        loop {
            let effect = self.rt.poll(&mut self.games, root.path());
            if effect.changed {
                return effect;
            }
            assert!(start.elapsed().as_secs() < 10, "game worker timed out");
            thread::sleep(Duration::from_millis(10));
        }
    }
    fn run(&mut self, root: &TempDir, id: &str, reply: &str) -> (Effects, Value) {
        let (service, body) = local_model(reply);
        let msg = json!({"action":"game.build","id":id,"idea":"给我一个原创小游戏"});
        self.rt
            .handle(&mut self.games, root.path(), pet(), &msg, || Ok(service))
            .unwrap();
        assert!(self.rt.busy());
        assert!(self.state()["build"]["idea"].is_string());
        (
            self.wait(root),
            body.recv_timeout(Duration::from_secs(2)).unwrap(),
        )
    }
}

fn local_model(reply: &str) -> (Service, Receiver<Value>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = Endpoint {
        base: format!("http://{}/v1", listener.local_addr().unwrap()),
        model: "test".into(),
        provider: Kind::Compatible,
        auth: Auth::None,
        ..Default::default()
    };
    let service = endpoint.connect(Purpose::Chat, &endpoint, "").unwrap();
    let json = json!({"choices":[{"message":{"content":reply}}],"usage":{"total_tokens":175}}).to_string();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut reader = BufReader::new(&stream);
        let mut len = 0;
        for line in reader.by_ref().lines() {
            let line = line.unwrap();
            if line.is_empty() {
                break;
            }
            if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                len = n.trim().parse::<usize>().unwrap();
            }
        }
        let mut bytes = vec![0; len];
        reader.read_exact(&mut bytes).unwrap();
        let _ = tx.send(serde_json::from_slice(&bytes).unwrap());
        write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",json.len(),json).unwrap();
    });
    (service, rx)
}

const PAGE: &str = r#"<!doctype html><html><body><button>开局</button>
<script>document.querySelector("button").onclick=()=>pet.end({result:"win"});</script></body></html>"#;

fn game(name: &str) -> String {
    format!(
        "{}\n{PAGE}",
        json!({"name":name,"id":"../../evil","width":99999,"height":-1})
    )
}

#[test]
fn invitation_round_save_and_session_boundaries() {
    let root = tempdir().unwrap();
    let mut f = Fixture::default();
    assert!(f.rt.invite(&f.games, &json!("missing")).is_none());
    assert!(f.rt.invite(&f.games, &json!("gomoku")).is_some());
    assert!(!f.rt.playing());
    f.rt.invitation.as_mut().unwrap().created -= Duration::from_secs(151);
    assert!(f.rt.poll(&mut f.games, root.path()).note.is_some());
    f.send(&root, json!({"action":"game.options","invitations":false}))
        .unwrap();
    assert!(f.rt.invite(&f.games, &json!("gomoku")).is_none());
    f.send(&root, json!({"action":"game.options","invitations":true}))
        .unwrap();
    f.rt.invite(&f.games, &json!({"id":"gomoku","say":"对弈吗？"}))
        .unwrap();
    let effect = f
        .send(&root, json!({"action":"game.open","id":"gomoku"}))
        .unwrap();
    assert!(effect.note.is_some() && f.rt.playing());
    let old = f.state()["session"]["key"].clone();
    f.event(&root, json!({"type":"note","text":"悔棋"}));
    f.event(&root, json!({"type":"note","text":"悔棋"}));
    let update = f.event(
        &root,
        json!({"type":"end","result":{"result":"win","summary":"五子连珠"}}),
    );
    let note = update.note.unwrap();
    assert!(note.contains("五子连珠") && note.matches("悔棋").count() == 1 && update.mood > 0.);
    assert!(
        !f.event(&root, json!({"type":"end","result":{"result":"win"}}))
            .changed
    );
    assert!(
        !f.event(&root, json!({"type":"move","name":"game:gomoku"}))
            .changed
    );
    assert!(f.event(&root, json!({"type":"save","data":{"score":9}})).changed);
    assert!(
        !f.event(&root, json!({"type":"save","data":"💙".repeat(65536)}))
            .changed
    );
    f.rt.close();
    let snapshot = serde_json::to_value(&f.games).unwrap();
    f.games = serde_json::from_value(snapshot).unwrap();
    f.send(&root, json!({"action":"game.open","id":"tictactoe"}))
        .unwrap();
    assert!(
        !f.send(
            &root,
            json!({"action":"game.event","session":old,"event":{"type":"save","data":42}})
        )
        .unwrap()
        .changed
    );
    assert!(!f.games.scores.contains_key("tictactoe"));
    assert_eq!(f.games.scores["gomoku"].saved, json!({"score":9}));
    assert_eq!(f.games.scores["gomoku"].owner_won, 1);
    f.rt.reset();
    assert!(!f.rt.playing());
    assert!(f.rt.snapshot(&Games::default())["session"].is_null());
}

#[test]
fn author_update_bad_delivery_rollback_and_delete() {
    let root = tempdir().unwrap();
    let mut f = Fixture::default();
    let original = f.games.ids();
    let (result, request) = f.run(&root, "", &game("翻牌"));
    assert_eq!(result.tokens, 175);
    assert!(result.say.is_some());
    let item = f.games.custom[0].game.clone();
    assert_eq!(item.width, 960);
    assert!(item.id.starts_with("g-"));
    assert_eq!(item.read(root.path()).unwrap(), PAGE);
    assert!(item.read(tempdir().unwrap().path()).is_err());
    assert_eq!(request["messages"][0]["role"], "system");
    assert!(request.get("tools").is_none());
    assert!(
        f.send(&root, json!({"action":"game.remove","id":"gomoku"}))
            .is_err()
    );
    f.games.scores.insert(
        item.id.clone(),
        Stats {
            played: 4,
            ..Default::default()
        },
    );
    let (failed, _) = f.run(&root, &item.id, "not a game");
    assert!(failed.toast.is_some() && failed.tokens == 175);
    assert!(f.state()["retry"].is_object());
    assert_eq!(f.games.custom[0].game, item);
    let (_, request) = f.run(&root, &item.id, &game("翻牌大赛"));
    let prompt: Value = serde_json::from_str(request["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(prompt["original"]["html"], PAGE);
    assert_eq!(f.games.custom[0].game.version, 2);
    f.send(&root, json!({"action":"game.restore","id":item.id}))
        .unwrap();
    assert_eq!(f.games.custom[0].game, item);
    assert_eq!(f.games.scores[&item.id].played, 4);
    f.send(&root, json!({"action":"game.remove","id":item.id}))
        .unwrap();
    assert_eq!(f.games.ids(), original);
    assert!(f.games.scores.is_empty());
    assert_eq!(fs::read_dir(root.path().join("games")).unwrap().count(), 0);
}

#[test]
fn opt_in_rate_limit_and_stopped_build_never_publishes() {
    let root = tempdir().unwrap();
    let mut f = Fixture::default();
    let original = f.games.ids();
    let suggestion = json!({"idea":"配对卡片"});
    let effect =
        f.rt.suggest(&mut f.games, root.path(), pet(), &suggestion, no_request)
            .unwrap();
    assert!(!effect.changed);
    f.send(&root, json!({"action":"game.options","auto":true}))
        .unwrap();
    let (service, _) = local_model(&game("翻牌"));
    f.rt.suggest(&mut f.games, root.path(), pet(), &suggestion, || Ok(service))
        .unwrap();
    assert!(f.rt.busy());
    assert!(!f.games.auto_ready());
    f.send(&root, json!({"action":"game.stop"})).unwrap();
    assert!(!f.rt.busy());
    let result = f.wait(&root);
    assert_eq!(result.tokens, 175);
    assert_eq!(f.games.ids(), original);
    assert!(!root.path().join("games").exists());
    f.send(&root, json!({"action":"game.dismiss"})).unwrap();
    let effect =
        f.rt.suggest(&mut f.games, root.path(), pet(), &suggestion, no_request)
            .unwrap();
    assert!(!effect.changed);
    f.games.last_auto -= 7 * 86_400;
    assert!(f.games.auto_ready());
}

#[test]
fn a_question_needs_host_consent_and_returns_only_the_reply() {
    let root = tempdir().unwrap();
    let mut f = Fixture::default();
    f.send(&root, json!({"action":"game.open","id":"gomoku"}))
        .unwrap();
    let session = f.state()["session"]["key"].clone();
    let consent = json!({"action":"game.answer","session":session,"question":2,"allow":"round"});
    f.event(
        &root,
        json!({"type":"ask","id":1,"text":"走哪一步？","context":{"x":2}}),
    );
    assert_eq!(f.state()["session"]["question"]["id"], 1);
    assert!(!f.send(&root, consent.clone()).unwrap().changed);
    assert!(!f.event(&root, consent.clone()).changed);
    f.send(
        &root,
        json!({"action":"game.answer","session":session,"question":1,"allow":"deny"}),
    )
    .unwrap();
    assert_eq!(f.state()["session"]["reply"]["ok"], false);
    f.event(&root, json!({"type":"ask","id":2,"text":"下一手？"}));
    let (service, body) = local_model(
        r#"<pet>{"game_reply":{"row":3},"say":"这一步","emote":"happy","action":"game.remove"}</pet>"#,
    );
    f.rt.handle(&mut f.games, root.path(), pet(), &consent, || Ok(service))
        .unwrap();
    let result = f.wait(&root);
    assert_eq!(result.movement.as_deref(), Some("jump"));
    assert_eq!(result.say.as_deref(), Some("这一步"));
    assert_eq!(result.tokens, 175);
    let sent = body.recv().unwrap();
    assert!(!sent.to_string().contains("owner"));
    let state = f.state();
    assert_eq!(state["session"]["reply"]["value"], json!({"row":3}));
    assert_eq!(state["session"]["allowance"], 11);
    f.event(&root, json!({"type":"end","result":{"result":"draw"}}));
    assert_eq!(f.state()["session"]["allowance"], 0);
    f.event(&root, json!({"type":"ask","id":3,"text":"再试？"}));
    assert_eq!(f.state()["session"]["question"]["waiting"], false);
}

#[test]
fn revocation_detaches_in_flight_questions_but_still_reports_usage() {
    let root = tempdir().unwrap();
    let mut f = Fixture::default();
    f.send(&root, json!({"action":"game.open","id":"tictactoe"}))
        .unwrap();
    let session = f.state()["session"]["key"].clone();
    let ask = json!({"action":"game.answer","session":session,"question":1,"allow":"round"});
    f.event(&root, json!({"type":"ask","id":1,"text":"走哪一步？"}));
    let (service, body) = local_model(r#"{"game_reply":"旧回答","say":"旧台词","emote":"happy"}"#);
    f.rt.handle(&mut f.games, root.path(), pet(), &ask, || Ok(service))
        .unwrap();
    body.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(f.rt.busy());
    assert_eq!(f.state()["session"]["allowance"], 11);
    f.send(
        &root,
        json!({"action":"game.answer","session":session,"allow":"revoke"}),
    )
    .unwrap();
    assert!(!f.rt.busy());
    let revoked = f.state();
    assert_eq!(revoked["session"]["allowance"], 0);
    assert_eq!(revoked["session"]["reply"]["id"], 1);
    assert_eq!(revoked["session"]["reply"]["ok"], false);
    assert!(revoked["session"]["question"].is_null());
    f.event(&root, json!({"type":"ask","id":2,"text":"新的问题"}));
    assert!(!f.send(&root, ask).unwrap().changed);
    let update = f.wait(&root);
    assert_eq!(update.tokens, 175);
    assert!(update.say.is_none() && update.movement.is_none() && update.toast.is_none());
    let state = f.state();
    assert_eq!(state["session"]["question"]["id"], 2);
    assert_eq!(state["session"]["question"]["waiting"], false);
    assert!(state["session"]["reply"].is_null());
}

#[test]
fn changing_the_chat_service_invalidates_consent_without_closing_the_game() {
    let root = tempdir().unwrap();
    let mut f = Fixture::default();
    assert!(!f.rt.revoke_questions().changed);
    f.send(&root, json!({"action":"game.open","id":"gomoku"}))
        .unwrap();
    f.event(&root, json!({"type":"save","data":{"level":2}}));
    let key = f.state()["session"]["key"].clone();
    let old = json!({"action":"game.answer","session":key,"question":1,"allow":"round"});
    f.event(&root, json!({"type":"ask","id":1,"text":"轮到谁了？"}));
    assert!(f.rt.revoke_questions().changed);
    assert!(!f.send(&root, old).unwrap().changed);
    assert_eq!(f.state()["session"]["reply"]["ok"], false);

    f.event(&root, json!({"type":"ask","id":2,"text":"下一手？"}));
    let approve = json!({"action":"game.answer","session":key,"question":2,"allow":"round"});
    let (service, _) = local_model(r#"{"game_reply":"落在中间","say":"中间有空位！"}"#);
    f.rt.handle(&mut f.games, root.path(), pet(), &approve, || Ok(service))
        .unwrap();
    assert_eq!(f.wait(&root).tokens, 175);
    assert_eq!(f.state()["session"]["reply"]["ok"], true);
    assert_eq!(f.state()["session"]["speech"], "中间有空位！");
    assert!(f.rt.revoke_questions().changed);
    assert!(!f.rt.revoke_questions().changed);
    let revoked = f.state();
    assert_eq!(revoked["session"]["key"], key);
    assert_eq!(revoked["session"]["allowance"], 0);
    assert_eq!(revoked["session"]["reply"]["ok"], false);
    assert_ne!(revoked["session"]["reply"]["value"], "落在中间");
    assert_ne!(revoked["session"]["speech"], "中间有空位！");
    assert_eq!(f.games.scores["gomoku"].saved["level"], 2);
    assert!(!f.event(&root, json!({"type":"ask","id":1,"text":"重放"})).changed);

    // The next question must ask again, even in the same round. The fixture
    // panics if a request is dispatched without new consent.
    f.event(&root, json!({"type":"ask","id":3,"text":"还有哪些选择？"}));
    assert_eq!(f.state()["session"]["question"]["waiting"], false);
    assert!(!f.send(&root, approve).unwrap().changed);
    let (service, _) = local_model(r#"{"game_reply":"右上角"}"#);
    let once = json!({"action":"game.answer","session":key,"question":3,"allow":"once"});
    f.rt.handle(&mut f.games, root.path(), pet(), &once, || Ok(service))
        .unwrap();
    assert!(f.rt.revoke_questions().changed);
    assert_eq!(f.wait(&root).tokens, 175);
    assert_eq!(f.state()["session"]["reply"]["ok"], false);
}

#[test]
fn packages_never_use_untrusted_ids_or_external_pages() {
    let root = tempdir().unwrap();
    let id = package::custom_id();
    for source in [
        "",
        "<script>pet.end(1)",
        "<html><script>fetch('https://outside.invalid');pet.end(1)</script></html>",
    ] {
        let raw = json!({"manifest":{"name":"异常"},"html":source}).to_string();
        assert!(package::Delivery::parse(&raw, &id, 1).is_err());
    }
    let raw = format!("```json\n{}\n```\n```html\n{PAGE}\n```", json!({"name":"纸牌"}));
    let parsed = package::Delivery::parse(&raw, &id, 1).unwrap();
    assert_eq!(parsed.game.id, id);
    let standalone = PAGE.replace("<body>", "<head><title>一步棋</title></head><body>");
    let parsed = package::Delivery::parse(&standalone, &id, 1).unwrap();
    assert_eq!(parsed.game.name, "一步棋");
    assert_eq!(parsed.html, standalone);
    let model_path = package::Delivery::parse(&game("卡片"), "../../unsafe", 1).unwrap();
    assert!(model_path.publish(root.path()).is_err());
    assert!(fs::read_dir(root.path()).unwrap().next().is_none());
    let model_path = package::Delivery::parse(&game("卡片"), "gomoku", 1).unwrap();
    assert!(model_path.publish(root.path()).is_err());
}

fn delivered(f: &Fixture) -> String {
    let state = f.state();
    let session = state["session"]["key"].as_str().unwrap();
    let len = state["session"]["pageBytes"].as_u64().unwrap() as usize;
    assert!(len > 0 && state["session"].get("html").is_none());
    assert!(f.rt.page_part("another-window", 0).is_none());
    assert!(f.rt.page_part(session, len).is_none());
    let mut result = String::new();
    while result.len() < len {
        let part = f.rt.page_part(session, result.len()).unwrap();
        assert_eq!(part["session"], session);
        assert_eq!(part["offset"], result.len());
        let content = part["data"].as_str().unwrap();
        assert!(!content.is_empty() && content.len() <= 192 * 1024);
        result.push_str(content);
        assert_eq!(part["next"], result.len());
    }
    assert_eq!(result.len(), len);
    result
}

#[test]
fn builtins_stream_only_to_the_active_player_and_restore_a3_progress_offline() {
    let root = tempdir().unwrap();
    let mut f = Fixture::default();
    for id in ["gomoku", "tictactoe", "a3"] {
        f.send(&root, json!({"action":"game.open","id":id})).unwrap();
        let state = f.state();
        let key = state["session"]["key"].as_str().unwrap();
        assert!(state.to_string().len() < 16 * 1024);
        let html = delivered(&f);
        assert!(html.starts_with("<!doctype html>"));
        assert!(html.contains("connect-src 'none'"));
        assert!(html.contains("/*LP_THEME*/null"));
        assert!(html.ends_with(BUILTINS.iter().find(|(g, _)| g.id == id).unwrap().1));
        f.send(&root, json!({"action":"game.mounted","session":key}))
            .unwrap();
        assert_eq!(f.state()["session"]["pageBytes"], 0);
        assert!(f.rt.page_part(key, 0).is_none());
        if id != "a3" {
            f.rt.close();
        }
    }
    f.event(&root, json!({"type":"ask","text":"轮到谁？","id":1}));
    assert!(f.state()["session"]["question"].is_null());
    assert_eq!(f.state()["session"]["reply"]["ok"], false);
    f.event(
        &root,
        json!({"type":"save","data":{"contract":"saved-a3-test","turn":19}}),
    );
    f.event(&root, json!({"type":"end","result":{"result":"win"}}));
    let key = f.state()["session"]["key"].clone();
    f.send(&root, json!({"action":"game.resume","session":key}))
        .unwrap();
    assert!(delivered(&f).contains("saved-a3-test"));
    f.rt.close();
    let mut reopened = Fixture {
        games: serde_json::from_value(serde_json::to_value(&f.games).unwrap()).unwrap(),
        ..Default::default()
    };
    reopened
        .send(&root, json!({"action":"game.open","id":"a3"}))
        .unwrap();
    assert!(delivered(&reopened).contains("saved-a3-test"));
    assert_eq!(reopened.games.scores["a3"].owner_won, 1);
    assert!(fs::read_dir(root.path()).unwrap().next().is_none());
}

#[test]
fn large_multibyte_documents_keep_their_utf8_boundaries_out_of_live_updates() {
    let root = tempdir().unwrap();
    let mut f = Fixture::default();
    let html = PAGE.replace("开局", &"海岛🃏".repeat(43_000));
    let id = package::custom_id();
    let raw = json!({"name":"本地牌局","html":html}).to_string();
    let game = package::Delivery::parse(&raw, &id, 1)
        .unwrap()
        .publish(root.path())
        .unwrap();
    f.games.custom.push(Slot { game, previous: None });
    f.send(&root, json!({"action":"game.open","id":id})).unwrap();
    let result = delivered(&f);
    assert!(result.ends_with(&html));
    let offset = result.find("海岛🃏").unwrap() + 1;
    assert!(
        f.rt.page_part(f.state()["session"]["key"].as_str().unwrap(), offset)
            .is_none()
    );
    assert!(f.state().to_string().len() < 16 * 1024);
}

#[test]
fn local_inference_is_bound_to_the_active_a3_session() -> Result<()> {
    crate::a3_inference::tests::isolated(|cache| {
        use base64::{Engine, engine::general_purpose::STANDARD};
        let root = tempdir().unwrap();
        let mut f = Fixture::default();
        let sample = STANDARD.encode([0u8; 80 * 4]);
        let mut msg = json!({"id":1,"payload":{"model":"grand-declare","inputs":{
            "hand_feat":{"dtype":"float32","shape":[1,80],"data":sample}
        }}});
        f.send(&root, json!({"action":"game.open","id":"gomoku"}))
            .unwrap();
        msg["session"] = f.state()["session"]["key"].clone();
        assert!(f.rt.infer(cache, &msg).is_none());
        assert!(f.rt.session.as_ref().unwrap().table.is_none());
        f.rt.close();
        f.send(&root, json!({"action":"game.open","id":"a3"})).unwrap();
        assert!(f.rt.infer(cache, &msg).is_none());
        assert!(f.rt.session.as_ref().unwrap().table.is_none());
        let key = f.state()["session"]["key"].clone();
        msg["session"] = key.clone();
        let mut invalid = msg.clone();
        invalid["payload"]["model"] = "../../unavailable".into();
        assert!(f.rt.infer(cache, &invalid).unwrap()["error"].is_string());
        assert!(f.rt.session.as_ref().unwrap().table.is_none());
        assert!(f.rt.infer(cache, &msg).is_none());
        let start = Instant::now();
        let reply = loop {
            if let Some(reply) = f.rt.inference_reply() {
                break reply;
            }
            assert!(
                start.elapsed() < Duration::from_secs(25),
                "local A3 prediction timed out"
            );
            thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(reply["session"], key);
        assert_eq!(reply["id"], 1);
        assert!(
            reply["outputs"].as_object().is_some_and(|o| !o.is_empty()),
            "{reply}"
        );
        assert!(!f.state().to_string().contains("hand_feat"));
        msg["id"] = 2.into();
        assert!(f.rt.infer(cache, &msg).is_none());
        f.send(&root, json!({"action":"game.resume","session":key}))
            .unwrap();
        assert!(f.rt.session.as_ref().unwrap().table.is_none());
        assert!(f.rt.infer(cache, &msg).is_none());
        assert!(f.rt.inference_reply().is_none());
        assert!(!f.rt.busy());
        Ok(())
    })
}

#[test]
fn builtin_adaptations_share_public_rules_only() {
    let root = tempdir().unwrap();
    for id in ["a3", "gomoku", "tictactoe"] {
        let mut f = Fixture::default();
        f.rt.errors.insert(id.into(), "private runtime data".into());
        let (_, request) = f.run(&root, id, &game("新游戏"));
        let prompt: Value =
            serde_json::from_str(request["messages"][1]["content"].as_str().unwrap()).unwrap();
        assert_eq!(prompt["original"], json!({"manifest":f.games.get(id).unwrap()}));
        assert!(!request.to_string().contains("private runtime data"));
        assert!(request.to_string().len() < 32 * 1024);
        assert_ne!(f.games.custom[0].game.id, id);
    }
}

#[test]
fn reload_keeps_the_last_valid_save_and_expires_the_old_page() {
    let root = tempdir().unwrap();
    let mut f = Fixture::default();
    f.send(&root, json!({"action":"game.open","id":"tictactoe"}))
        .unwrap();
    let old = f.state()["session"]["key"].clone();
    f.event(&root, json!({"type":"save","data":{"difficulty":"hard","w":2}}));
    let deep = (0..64).fold(Value::Null, |value, _| Value::Array(vec![value]));
    assert!(!f.event(&root, json!({"type":"save","data":deep})).changed);
    f.event(&root, json!({"type":"ask","id":1,"text":"下一手？"}));
    f.send(&root, json!({"action":"game.resume","session":old}))
        .unwrap();
    assert_ne!(f.state()["session"]["key"], old);
    assert_eq!(f.games.scores["tictactoe"].saved["difficulty"], "hard");
    assert!(f.state()["session"]["question"].is_null());
    assert!(
        !f.send(
            &root,
            json!({"action":"game.answer","session":old,"question":1,"allow":"round"})
        )
        .unwrap()
        .changed
    );
    f.send(&root, json!({"action":"game.close","session":old}))
        .unwrap();
    assert!(f.rt.playing());
}
