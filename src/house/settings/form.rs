//! Draft values and outbound settings messages. Credentials live only in
//! masked input controls until the user explicitly requests a test or save.
use super::*;
use crate::provider::{Auth, Endpoint, Kind, Purpose};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Section {
    #[default]
    Model,
    Desktop,
    Brain,
    About,
}
impl Section {
    pub(super) const ALL: [Self; 4] = [Self::Model, Self::Desktop, Self::Brain, Self::About];
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Model => "model",
            Self::Desktop => "desktop",
            Self::Brain => "brain",
            Self::About => "about",
        }
    }
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Model => "模型服务",
            Self::Desktop => "桌面",
            Self::Brain => "陪伴与隐私",
            Self::About => "关于",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Slot {
    Chat,
    Image,
}
impl Slot {
    pub(super) const ALL: [Self; 2] = [Self::Chat, Self::Image];
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Chat => "chat",
            Self::Image => "image",
        }
    }
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Chat => "对话",
            Self::Image => "生图",
        }
    }
    pub(super) fn purpose(self) -> Purpose {
        match self {
            Self::Chat => Purpose::Chat,
            Self::Image => Purpose::Image,
        }
    }
    pub(super) fn field(self, name: &str) -> String {
        format!("settings.model.{}.{name}", self.key())
    }
    pub(super) fn presets(self, kind: Kind) -> &'static [&'static str] {
        match (self, kind) {
            (Self::Chat, Kind::Openai) => &["gpt-5.4-mini", "gpt-5.4-nano", "gpt-4.1-mini"],
            (Self::Image, Kind::Openai) => &[
                "gpt-image-2.6-flare",
                "gpt-image-2.6-sunburst",
                "gpt-image-2.5-flare",
                "gpt-image-2",
            ],
            (Self::Chat, Kind::Qwen) => &["qwen-plus", "qwen-flash", "qwen-max", "qwen3.5-plus"],
            (Self::Image, Kind::Qwen) => &["qwen-image-2.1-turbo", "qwen-image-2.1-pro"],
            (Self::Chat, Kind::Compatible) => &["qwen3:8b"],
            (Self::Image, Kind::Compatible) => &["gpt-image-2"],
        }
    }
    pub(super) fn preset(self, provider: Kind) -> Endpoint {
        let base = match provider {
            Kind::Openai => "https://api.openai.com/v1",
            Kind::Qwen if self == Self::Chat => "https://dashscope.aliyuncs.com/compatible-mode/v1",
            Kind::Qwen => "https://dashscope.aliyuncs.com/api/v1",
            Kind::Compatible => "http://127.0.0.1:11434/v1",
        };
        Endpoint {
            provider,
            base: base.into(),
            model: self.presets(provider)[0].into(),
            auth: Auth::Auto,
            native_alpha: true,
        }
    }
    pub(super) fn auth_choices(self, provider: Kind) -> Vec<(String, String)> {
        let mut rows = vec![("auto", "自动选择"), ("saved", "本机保存的密钥")];
        if provider != Kind::Compatible {
            rows.push(("environment", "仅使用环境变量"));
        }
        if self == Self::Image {
            rows.push(("chat", "与对话服务共用"));
        }
        if provider == Kind::Compatible {
            rows.push(("none", "无需密钥"));
        }
        rows.into_iter()
            .map(|(key, label)| (key.into(), label.into()))
            .collect()
    }
}

#[derive(Clone, PartialEq)]
pub(super) struct Destination {
    provider: Kind,
    base: String,
    auth: Auth,
}
impl From<&Endpoint> for Destination {
    fn from(e: &Endpoint) -> Self {
        Self {
            provider: e.provider,
            base: e.base.trim().into(),
            auth: e.auth,
        }
    }
}

#[derive(Clone)]
pub(super) struct Models {
    pub enabled: bool,
    pub endpoints: [Endpoint; 2],
    // Binds typed input to a single provider, address and credential source.
    pub destinations: [Option<Destination>; 2],
}
impl Models {
    pub(super) fn read(state: &Value) -> Self {
        let prefs = &state["prefs"];
        Self {
            enabled: prefs["ai"] == true,
            endpoints: Slot::ALL.map(|slot| {
                serde_json::from_value(prefs[slot.key()].clone())
                    .unwrap_or_else(|_| slot.preset(Kind::Openai))
            }),
            destinations: [None, None],
        }
    }
    pub(super) fn changed(&self, state: &Value) -> bool {
        let saved = Self::read(state);
        self.enabled != saved.enabled
            || self.endpoints != saved.endpoints
            || self.destinations.iter().any(Option::is_some)
    }
    pub(super) fn endpoint(&self, slot: Slot) -> &Endpoint {
        &self.endpoints[slot as usize]
    }
    pub(super) fn pending_key(&self, slot: Slot) -> bool {
        let ep = self.endpoint(slot);
        matches!(ep.auth, Auth::Auto | Auth::Saved)
            && self.destinations[slot as usize].as_ref() == Some(&Destination::from(ep))
    }
    pub(super) fn needed(&self, purpose: Option<Slot>, slot: Slot) -> bool {
        match purpose {
            None => true,
            Some(Slot::Chat) => slot == Slot::Chat,
            Some(Slot::Image) if self.endpoint(Slot::Image).auth == Auth::Chat => slot == Slot::Chat,
            Some(Slot::Image) => slot == Slot::Image,
        }
    }
    pub(super) fn payload(&self, purpose: Option<Slot>) -> Result<Value, String> {
        let mut endpoints = self.endpoints.clone();
        let shared = self.endpoint(Slot::Image).auth == Auth::Chat;
        for slot in Slot::ALL {
            if purpose.is_none() || purpose == Some(slot) || (purpose == Some(Slot::Image) && shared) {
                endpoints[slot as usize] = self
                    .endpoint(slot)
                    .normalized(slot.purpose())
                    .map_err(|err| format!("{}模型 · {err}", slot.label()))?;
            }
        }
        if shared && purpose != Some(Slot::Chat) && !endpoints[1].shares_origin(&endpoints[0]) {
            return Err("仅同一服务商和域名可以共用对话密钥".into());
        }
        Ok(json!({"ai":self.enabled,"chat":endpoints[0],"image":endpoints[1],"chatKey":"","imageKey":""}))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Key {
    Pref(&'static str),
    Play(&'static str),
    Sense(&'static str),
}
impl Key {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Pref(k) | Self::Play(k) | Self::Sense(k) => k,
        }
    }
    pub(super) fn section(self) -> Section {
        match self {
            Self::Pref("hd" | "size" | "habits") | Self::Play(_) => Section::Desktop,
            _ => Section::Brain,
        }
    }
    pub(super) fn field(self) -> String {
        format!("settings.{}.{}", self.section().key(), self.name())
    }
    fn saved(self, snapshot: &Value) -> &Value {
        match self {
            Self::Pref(k) => &snapshot["prefs"][k],
            Self::Play(k) => &snapshot["prefs"]["play"][k],
            Self::Sense(k) => &snapshot["senses"]["prefs"][k],
        }
    }
}
pub(super) const NUMBERS: [(Key, &str, u32, u32); 4] = [
    (Key::Pref("auto_limit"), "每日主动对话上限", 0, 1000),
    (Key::Pref("art_limit"), "30 天内的进化上限", 0, 999),
    (Key::Sense("focus_minutes"), "专注时长", 1, 240),
    (Key::Sense("break_minutes"), "休息时长", 1, 60),
];

#[derive(Default)]
pub(super) struct Startup {
    pub requested: bool,
    pub original: Option<bool>,
    pub enabled: bool,
    pub moved: bool,
    pub error: Option<String>,
}
impl Startup {
    pub(super) fn change(&self) -> Option<bool> {
        self.original
            .filter(|old| self.moved || *old != self.enabled)
            .map(|_| self.enabled)
    }
    pub(super) fn receive(&mut self, payload: &Value) {
        self.original = payload["enabled"].as_bool();
        self.enabled = self.original.unwrap_or(false);
        self.moved = payload["moved"] == true;
        self.error = payload["error"].as_str().map(String::from);
    }
}

#[derive(Default)]
pub(super) struct Draft {
    changes: BTreeMap<Key, Value>,
    submitting: Option<Section>,
    pub startup: Startup,
    chat_base: Option<String>,
}
impl Draft {
    pub(super) fn get<'a>(&'a self, snapshot: &'a Value, key: Key) -> &'a Value {
        self.changes.get(&key).unwrap_or_else(|| key.saved(snapshot))
    }
    pub(super) fn dirty(&self, section: Section) -> bool {
        self.changes.keys().any(|k| k.section() == section)
            || section == Section::Desktop && self.startup.change().is_some()
    }
    pub(super) fn begin_save(&mut self, section: Section) {
        self.submitting = Some(section);
    }
    /// Until the acknowledgement and its snapshot arrive, even an edit back
    /// to the current saved value may be a change against the incoming value.
    pub(super) fn finish_save(&mut self, state: &Value, startup: Option<bool>) {
        let Some(section) = self.submitting.take() else {
            return;
        };
        self.changes
            .retain(|key, value| key.section() != section || *value != *key.saved(state));
        if let Some(enabled) = startup {
            self.startup.original = Some(enabled);
            self.startup.moved = false;
        }
    }
    pub(super) fn reset(&mut self, section: Section) {
        self.changes.retain(|k, _| k.section() != section);
        if section == Section::Desktop {
            self.startup = Startup::default();
        }
    }
    pub(super) fn change(&mut self, state: &Value, key: Key, value: Value) {
        if self.submitting != Some(key.section()) && value == *key.saved(state) {
            self.changes.remove(&key);
        } else {
            self.changes.insert(key, value);
        }
        if matches!(key, Key::Sense("window" | "report_secs")) && !self.can_capture(state) {
            self.change(state, Key::Sense("screenshot"), false.into());
        }
    }
    pub(super) fn can_capture(&self, state: &Value) -> bool {
        self.get(state, Key::Sense("window")) == true
            && self
                .get(state, Key::Sense("report_secs"))
                .as_u64()
                .is_some_and(|n| n > 0)
    }
    pub(super) fn sync_destination(&mut self, state: &Value) {
        let Some(base) = state["prefs"]["chat"]["base"].as_str() else {
            return;
        };
        if self.chat_base.as_deref().is_some_and(|last| last != base) {
            self.change(state, Key::Sense("screenshot"), false.into());
        }
        if self.chat_base.as_deref() != Some(base) {
            self.chat_base = Some(base.to_owned());
        }
    }
    pub(super) fn payload(&self, section: Section, state: &Value) -> Result<Value, String> {
        let mut prefs = state["prefs"].clone();
        let mut senses = state["senses"]["prefs"].clone();
        if !prefs.is_object() || !senses.is_object() {
            return Err("正在读取设置，请稍后再试".into());
        }
        // A save touches only this tab. In particular it must not silently
        // enable a pending permission while saving unrelated desktop options.
        for (&key, value) in &self.changes {
            if key.section() != section {
                continue;
            }
            match key {
                Key::Pref(name) => prefs[name] = value.clone(),
                Key::Play(name) => prefs["play"][name] = value.clone(),
                Key::Sense(name) => senses[name] = value.clone(),
            }
        }
        if section == Section::Brain {
            for (key, title, min, max) in NUMBERS {
                let valid = self
                    .get(state, key)
                    .as_u64()
                    .is_some_and(|v| (u64::from(min)..=u64::from(max)).contains(&v));
                if !valid {
                    return Err(format!("{title}需填写 {min} 至 {max} 之间的整数"));
                }
            }
            if !self.can_capture(state) {
                senses["screenshot"] = false.into();
            }
        }
        let mut msg = json!({"chatBase":prefs["chat"]["base"],"prefs":prefs,"senses":senses});
        if section == Section::Desktop
            && let Some(start) = self.startup.change()
        {
            msg["autostart"] = start.into();
        }
        Ok(msg)
    }
}

pub(super) fn permissions(state: &Value, msg: &Value) -> Vec<String> {
    let mut questions = Vec::new();
    if msg["senses"]["reflection"] == true && state["senses"]["prefs"]["reflection"] != true {
        questions.push(
            "允许宠物把自身状态发送给对话模型，自主安排生活。会占用主动对话额度，服务商可能收费。".into(),
        );
    }
    if msg["prefs"]["auto_draw"] == true && state["prefs"]["auto_draw"] != true {
        questions.push(
            "允许宠物主动调用对话和生图服务来进化和领养。一次进化可能绘制多张图片，费用由服务商收取。".into(),
        );
    }
    if msg["senses"]["screenshot"] == true && state["senses"]["prefs"]["screenshot"] != true {
        let base = msg["chatBase"].as_str().unwrap_or_default();
        questions.push(format!(
            "允许将前台窗口截图随简报发送到 {base}。截图可能包含个人信息。"
        ));
    }
    questions
}
