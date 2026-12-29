use super::form::{
    Destination,
    Key::{Play, Pref, Sense},
};
use super::*;

fn snapshot() -> Value {
    json!({
        "prefs":{
            "chat":Slot::Chat.preset(Kind::Openai),
            "image":Slot::Image.preset(Kind::Openai),
            "ai":true, "size":150,"hd":false, "habits":true,
            "play":{"quiet":true,"roam":true,"prank":false},
            "auto_limit":12, "art_limit":6, "auto_draw":false, "memories":true,
            "quiet_start":23, "quiet_end":8,
        },
        "senses":{"prefs":{
            "window":false,"screenshot":false,"reflection":false,
            "report_secs":0,"focus_minutes":25,"break_minutes":5,
        }}
    })
}

#[test]
fn service_presets_match_the_backend_and_only_offer_valid_sources() {
    for slot in Slot::ALL {
        for provider in [Kind::Openai, Kind::Qwen, Kind::Compatible] {
            let mut endpoint = slot.preset(provider);
            for &id in slot.presets(provider) {
                endpoint.model = id.into();
                assert!(endpoint.normalized(slot.purpose()).is_ok());
            }
            let choices = slot.auth_choices(provider);
            let offered = |source: &str| choices.iter().any(|(key, _)| key == source);
            assert_eq!(offered("environment"), provider != Kind::Compatible);
            assert_eq!(offered("none"), provider == Kind::Compatible);
            assert_eq!(offered("chat"), slot == Slot::Image);
        }
    }
}

#[test]
fn image_tests_take_only_the_selected_credential_and_reject_cross_origin_reuse() {
    let mut model = Models::read(&snapshot());
    assert!(!model.needed(Some(Slot::Image), Slot::Chat));
    assert!(model.needed(Some(Slot::Image), Slot::Image));
    assert!(!model.needed(Some(Slot::Chat), Slot::Image));
    model.endpoints[1].auth = Auth::Chat;
    assert!(model.needed(Some(Slot::Image), Slot::Chat));
    assert!(!model.needed(Some(Slot::Image), Slot::Image));
    assert!(model.payload(Some(Slot::Image)).is_ok());
    model.endpoints[0] = Slot::Chat.preset(Kind::Qwen);
    assert!(model.payload(Some(Slot::Image)).is_err());
    assert!(model.payload(None).is_err());
    assert!(model.payload(Some(Slot::Chat)).is_ok());
    model.endpoints[1] = Slot::Image.preset(Kind::Qwen);
    model.endpoints[1].auth = Auth::Chat;
    assert!(model.payload(None).is_ok());
}

#[test]
fn a_typed_key_is_bound_to_one_destination_and_one_source() {
    let state = snapshot();
    let mut model = Models::read(&state);
    assert!(!model.changed(&state));
    model.endpoints[0] = Slot::Chat.preset(Kind::Compatible);
    model.destinations[0] = Some(Destination::from(&model.endpoints[0]));
    assert!(model.pending_key(Slot::Chat));
    let original = model.endpoints[0].clone();
    model.endpoints[0].base = "http://localhost:8888/v1".into();
    assert!(!model.pending_key(Slot::Chat));
    model.endpoints[0] = original;
    model.endpoints[0].auth = Auth::None;
    assert!(!model.pending_key(Slot::Chat));
}

#[test]
fn stale_results_from_old_services_cannot_replace_the_active_test() {
    let mut model = Models::read(&snapshot());
    model.endpoints[1].auth = Auth::Chat;
    let mut state = State {
        testing: Some(Probe {
            slot: Slot::Image,
            id: 7,
            stale: false,
        }),
        ..Default::default()
    };
    state.report(&json!({"purpose":"image","testId":6,"ok":true,"text":"早先的结果"}));
    assert!(state.testing.is_some());
    state.update_model(model, Slot::Chat);
    state.report(&json!({"purpose":"image","testId":7,"ok":true,"text":"旧连接"}));
    assert!(state.testing.is_none());
    assert!(state.results[1].is_none());
    state.testing = Some(Probe {
        slot: Slot::Chat,
        id: 8,
        stale: false,
    });
    state.report(&json!({"purpose":"chat","testId":8,"ok":true,"text":"连接成功"}));
    assert_eq!(state.results[0], Some((true, "连接成功".into())));
}

#[test]
fn separate_tabs_merge_with_current_state_without_granting_unrelated_permissions() {
    let mut state = snapshot();
    let mut draft = Draft::default();
    draft.change(&state, Pref("size"), 320.into());
    draft.change(&state, Play("prank"), true.into());
    draft.change(&state, Pref("auto_draw"), true.into());
    draft.change(&state, Sense("reflection"), true.into());
    let desktop = draft.payload(Section::Desktop, &state).unwrap();
    assert_eq!(desktop["prefs"]["size"], 320);
    assert_eq!(desktop["prefs"]["play"]["prank"], true);
    assert_eq!(desktop["prefs"]["auto_draw"], false);
    assert_eq!(desktop["senses"]["reflection"], false);
    assert!(permissions(&state, &desktop).is_empty());
    state["prefs"] = desktop["prefs"].clone();
    draft.reset(Section::Desktop);
    assert!(!draft.dirty(Section::Desktop));
    assert!(draft.dirty(Section::Brain));
    let brain = draft.payload(Section::Brain, &state).unwrap();
    assert_eq!(brain["prefs"]["size"], 320);
    assert_eq!(brain["prefs"]["play"]["prank"], true);
    assert_eq!(permissions(&state, &brain).len(), 2);
}

#[test]
fn screenshot_permission_follows_window_and_report_switches_and_destination() {
    let mut state = snapshot();
    let mut draft = Draft::default();
    draft.sync_destination(&state);
    assert!(!draft.can_capture(&state));
    draft.change(&state, Sense("window"), true.into());
    draft.change(&state, Sense("report_secs"), 300.into());
    draft.change(&state, Sense("screenshot"), true.into());
    assert!(draft.can_capture(&state));
    let message = draft.payload(Section::Brain, &state).unwrap();
    assert_eq!(message["senses"]["screenshot"], true);
    assert_eq!(message["chatBase"], state["prefs"]["chat"]["base"]);
    assert_eq!(permissions(&state, &message).len(), 1);
    draft.change(&state, Sense("window"), false.into());
    draft.change(&state, Sense("window"), true.into());
    assert_eq!(draft.get(&state, Sense("screenshot")), false);
    draft.change(&state, Sense("screenshot"), true.into());
    draft.change(&state, Sense("report_secs"), 0.into());
    assert_eq!(draft.get(&state, Sense("screenshot")), false);
    draft.change(&state, Sense("report_secs"), 60.into());
    draft.change(&state, Sense("screenshot"), true.into());
    state["prefs"]["chat"]["base"] = "https://example.invalid/v1".into();
    draft.sync_destination(&state);
    let message = draft.payload(Section::Brain, &state).unwrap();
    assert_eq!(message["senses"]["screenshot"], false);
    assert!(permissions(&state, &message).is_empty());
}

#[test]
fn numeric_boundaries_and_startup_changes_have_precise_scope() {
    let state = snapshot();
    let mut draft = Draft::default();
    for (key, _, min, max) in NUMBERS {
        draft.change(&state, key, (max + 1).into());
        assert!(draft.payload(Section::Brain, &state).is_err());
        assert!(draft.payload(Section::Desktop, &state).is_ok());
        for valid in [min, max] {
            draft.change(&state, key, valid.into());
            assert!(draft.payload(Section::Brain, &state).is_ok());
        }
    }
    draft.startup.receive(&json!({"enabled":true,"moved":false}));
    assert!(
        draft
            .payload(Section::Desktop, &state)
            .unwrap()
            .get("autostart")
            .is_none()
    );
    draft.startup.enabled = false;
    assert_eq!(
        draft.payload(Section::Desktop, &state).unwrap()["autostart"],
        false
    );
    assert!(
        draft
            .payload(Section::Brain, &state)
            .unwrap()
            .get("autostart")
            .is_none()
    );
    draft.startup.receive(&json!({"enabled":true,"moved":true}));
    assert_eq!(
        draft.payload(Section::Desktop, &state).unwrap()["autostart"],
        true
    );
    draft.startup.receive(&json!({"error":"不可用"}));
    assert!(draft.startup.change().is_none());
}

fn edit(settings: &mut State, state: &Value, key: Key, value: Value) {
    settings.draft.change(state, key, value);
    settings.touch(key.section());
}

#[test]
fn a_revert_during_save_is_an_edit_against_the_new_snapshot() {
    let mut state = snapshot();
    let mut tab = State::default();
    tab.draft.startup.receive(&json!({"enabled":false,"moved":false}));
    tab.draft.startup.enabled = true;
    edit(&mut tab, &state, Pref("size"), 320.into());
    edit(&mut tab, &state, Play("roam"), false.into());
    edit(&mut tab, &state, Pref("hd"), true.into());
    let submitted = tab.draft.payload(Section::Desktop, &state).unwrap();
    tab.begin_save(tab.submission(Section::Desktop));

    // Before "saved" the previous size is still 150. Keep the explicit edit.
    edit(&mut tab, &state, Pref("size"), 150.into());
    edit(&mut tab, &state, Pref("auto_draw"), true.into());
    tab.draft.startup.enabled = false;
    tab.touch(Section::Desktop);
    tab.acknowledged("settings");
    assert!(tab.busy());
    // A subsequent input can also arrive between "saved" and "state".
    edit(&mut tab, &state, Play("roam"), true.into());
    state["prefs"] = submitted["prefs"].clone();
    assert!(tab.saved_snapshot(&state).is_none());
    assert!(!tab.busy());

    let next = tab.draft.payload(Section::Desktop, &state).unwrap();
    assert_eq!(next["prefs"]["size"], 150);
    assert_eq!(next["prefs"]["play"]["roam"], true);
    assert_eq!(next["prefs"]["hd"], true);
    assert_eq!(next["prefs"]["auto_draw"], false);
    assert_eq!(next["autostart"], false);
    assert!(tab.dirty(Section::Brain, &state));
    // A field that the user did not touch after submitting follows the server.
    state["prefs"]["hd"] = false.into();
    assert_eq!(tab.draft.get(&state, Pref("hd")), false);
    tab.begin_save(tab.submission(Section::Desktop));
    tab.acknowledged("settings");
    state["prefs"] = next["prefs"].clone();
    assert!(tab.saved_snapshot(&state) == Some(Section::Desktop));
    assert!(!tab.dirty(Section::Desktop, &state));
    assert!(tab.dirty(Section::Brain, &state));
}

#[test]
fn revoking_a_pending_permission_keeps_dependent_screenshots_off() {
    let mut state = snapshot();
    let mut tab = State::default();
    edit(&mut tab, &state, Sense("window"), true.into());
    edit(&mut tab, &state, Sense("report_secs"), 300.into());
    edit(&mut tab, &state, Sense("screenshot"), true.into());
    let submitted = tab.draft.payload(Section::Brain, &state).unwrap();
    tab.begin_save(tab.submission(Section::Brain));
    edit(&mut tab, &state, Sense("report_secs"), 0.into());
    tab.acknowledged("settings");
    state["senses"]["prefs"] = submitted["senses"].clone();
    assert!(tab.saved_snapshot(&state).is_none());
    let next = tab.draft.payload(Section::Brain, &state).unwrap();
    assert_eq!(next["senses"]["report_secs"], 0);
    assert_eq!(next["senses"]["screenshot"], false);
    assert!(permissions(&state, &next).is_empty());
}

#[test]
fn a_failed_save_releases_the_form_and_keeps_the_latest_draft_for_retry() {
    let state = snapshot();
    let mut tab = State::default();
    edit(&mut tab, &state, Pref("size"), 224.into());
    tab.begin_save(tab.submission(Section::Desktop));
    edit(&mut tab, &state, Pref("size"), 150.into());
    edit(&mut tab, &state, Play("quiet"), false.into());
    assert!(tab.failed_save(&state) == Some(Section::Desktop));
    assert!(!tab.busy());
    assert_eq!(tab.draft.get(&state, Play("quiet")), false);
    edit(&mut tab, &state, Play("quiet"), true.into());
    assert!(!tab.dirty(Section::Desktop, &state));
    edit(&mut tab, &state, Pref("size"), 300.into());
    assert_eq!(
        tab.draft.payload(Section::Desktop, &state).unwrap()["prefs"]["size"],
        300
    );
}

#[test]
fn a_model_save_retires_only_the_submitted_secret_editors() {
    let mut state = snapshot();
    let mut tab = State::default();
    let mut form = tab.form(&state);
    for slot in Slot::ALL {
        tab.key_input(&mut form, slot, true);
    }
    tab.update_model(form, Slot::Chat);
    tab.begin_save(tab.submission(Section::Model));
    let mut later = tab.form(&state);
    later.endpoints[0].model = "next-model".into();
    tab.key_input(&mut later, Slot::Image, true);
    tab.update_model(later, Slot::Image);
    assert_eq!(tab.acknowledged("settings"), [false, false]);
    assert!(tab.busy());
    assert_eq!(tab.acknowledged("model"), [true, false]);
    state["prefs"]["chat"]["auth"] = "saved".into();
    state["prefs"]["image"]["auth"] = "saved".into();
    assert!(tab.saved_snapshot(&state).is_none());
    let form = tab.form(&state);
    assert_eq!(form.endpoint(Slot::Chat).auth, Auth::Saved);
    assert_eq!(form.endpoint(Slot::Chat).model, "next-model");
    assert!(!form.pending_key(Slot::Chat));
    assert!(form.pending_key(Slot::Image));
    assert!(tab.dirty(Section::Model, &state));

    tab.begin_save(tab.submission(Section::Model));
    assert!(tab.failed_save(&state) == Some(Section::Model));
    assert!(!tab.busy());
    assert!(tab.form(&state).pending_key(Slot::Image));
    tab.begin_save(tab.submission(Section::Model));
    assert_eq!(tab.acknowledged("model"), [true, true]);
    assert!(!tab.form(&state).pending_key(Slot::Image));
    // An edit after acknowledgement must also survive the incoming state.
    let mut replacement = tab.form(&state);
    tab.key_input(&mut replacement, Slot::Image, true);
    tab.update_model(replacement, Slot::Image);
    assert!(tab.saved_snapshot(&state).is_none());
    assert!(tab.form(&state).pending_key(Slot::Image));
}
