use super::form::Destination;
use super::*;
use gpui_component::{
    IconName, Sizable, Size,
    button::{Button, ButtonVariants},
    menu::{DropdownMenu, PopupMenuItem},
};
use std::sync::atomic::{AtomicU64, Ordering};
use zeroize::Zeroizing;

// A test can outlive a tab, pet, or panel. Its result belongs to the initiating form.
static NEXT_TEST: AtomicU64 = AtomicU64::new(1);

const PROVIDERS: [(&str, &str); 3] = [
    ("openai", "OpenAI"),
    ("qwen", "千问 · 阿里云百炼"),
    ("compatible", "OpenAI 兼容接口"),
];

fn provider_id(kind: Kind) -> &'static str {
    match kind {
        Kind::Openai => "openai",
        Kind::Qwen => "qwen",
        Kind::Compatible => "compatible",
    }
}
fn auth_id(auth: Auth) -> &'static str {
    match auth {
        Auth::Auto => "auto",
        Auth::Saved => "saved",
        Auth::Environment => "environment",
        Auth::Chat => "chat",
        Auth::None => "none",
    }
}
fn auth_help(provider: Kind, auth: Auth) -> String {
    let names = match provider {
        Kind::Openai => "OPENAI_API_KEY、OPENIAI_API 或 OPENAI_API",
        Kind::Qwen => "DASHSCOPE_API_KEY 或 QWEN_API_KEY",
        Kind::Compatible => "",
    };
    match auth {
        Auth::Chat => "对话和生图须使用相同服务商、协议、域名和端口。".into(),
        Auth::Environment => format!("读取 {names}。"),
        Auth::None => "仅适用于无需身份验证的服务。".into(),
        Auth::Auto if provider != Kind::Compatible => format!("优先读取本机密钥，其次读取 {names}。"),
        _ => "输入新密钥可以替换本机保存的密钥。".into(),
    }
}

fn field_caption(text: &'static str) -> Div {
    label(text).text_size(px(12.)).line_height(px(18.))
}

impl House {
    pub(super) fn settings_model_input(&mut self, key: &str, cx: &mut Context<Self>) {
        for slot in Slot::ALL {
            let mut form = self.settings.form(&self.state);
            let i = slot as usize;
            if key == slot.field("secret") {
                let secret = Zeroizing::new(self.value(key, cx));
                self.settings
                    .key_input(&mut form, slot, !secret.trim().is_empty());
            } else if key == slot.field("model") {
                form.endpoints[i].model = self.value(key, cx);
            } else if key == slot.field("base") {
                let base = self.value(key, cx);
                if form.endpoints[i].base != base {
                    self.clear_fields(&slot.field("secret"));
                    form.destinations[i] = None;
                    form.endpoints[i].base = base;
                }
            } else {
                continue;
            }
            self.settings.update_model(form, slot);
            break;
        }
        cx.notify();
    }

    pub(super) fn settings_model_payload(&self, purpose: Option<Slot>, cx: &App) -> Result<Value, String> {
        let form = self.settings.form(&self.state);
        let mut msg = form.payload(purpose)?;
        for slot in Slot::ALL {
            if !form.needed(purpose, slot) || !form.pending_key(slot) {
                continue;
            }
            let secret = Zeroizing::new(self.value(&slot.field("secret"), cx));
            let key = secret.trim();
            if key.len() > 1200 || !key.bytes().all(|b| b.is_ascii_graphic()) {
                return Err(format!("{}服务的密钥格式有误，请检查后重试。", slot.label()));
            }
            msg[format!("{}Key", slot.key())] = Value::String(key.to_owned());
        }
        Ok(msg)
    }

    fn settings_start_probe(&mut self, slot: Slot, cx: &mut Context<Self>) {
        if self.settings.busy() || self.settings.testing.is_some() || self.state["testing"] == true {
            return;
        }
        let mut data = match self.settings_model_payload(Some(slot), cx) {
            Ok(data) => data,
            Err(reason) => {
                self.settings_error(reason, cx);
                return;
            }
        };
        let id = NEXT_TEST.fetch_add(1, Ordering::Relaxed);
        data["testId"] = id.into();
        data["purpose"] = slot.key().into();
        self.settings.testing = Some(Probe {
            slot,
            id,
            stale: false,
        });
        self.settings.results[slot as usize] = None;
        self.settings.errors.remove(&Section::Model);
        self.send("model.test", data);
        cx.notify();
    }

    fn settings_probe(&mut self, slot: Slot, cx: &mut Context<Self>) {
        if slot == Slot::Chat {
            self.confirm(
                "向当前对话模型发送一条简短的测试消息？会消耗少量模型额度，消息不含私人对话或记忆。",
                cx,
                move |this, _, cx| this.settings_start_probe(slot, cx),
            );
        } else {
            self.settings_start_probe(slot, cx);
        }
    }

    fn settings_delete_key(&mut self, slot: Slot, cx: &mut Context<Self>) {
        if self.settings.busy() {
            return;
        }
        let endpoint = match self
            .settings
            .form(&self.state)
            .endpoint(slot)
            .normalized(slot.purpose())
        {
            Ok(endpoint) => endpoint,
            Err(reason) => {
                self.settings_error(reason.to_string(), cx);
                return;
            }
        };
        let prompt = format!(
            "清除以下{}服务的本机密钥？环境变量会保留。\n{}",
            slot.label(),
            endpoint.base
        );
        self.confirm(prompt, cx, move |this, _, cx| {
            if this.settings.busy() || this.settings.tab != Section::Model {
                return;
            }
            let mut draft = this.settings.form(&this.state);
            if draft.endpoint(slot).normalized(slot.purpose()).as_ref().ok() != Some(&endpoint) {
                return;
            }
            this.clear_fields(&slot.field("secret"));
            draft.destinations[slot as usize] = None;
            this.settings.update_model(draft, slot);
            this.settings.clearing = Some(slot);
            this.send("model.clear", json!({"endpoint":endpoint,"purpose":slot.key()}));
            cx.notify();
        });
    }

    fn settings_model_field(
        &mut self,
        slot: Slot,
        provider: Kind,
        model: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let editor = self.field(&slot.field("model"), model, "填写模型 ID", window, cx);
        let house = cx.weak_entity();
        let selected = model.trim().to_owned();
        let trigger = Button::new(SharedString::from(slot.field("presets")))
            .accessibility_id(slot.field("presets"))
            .accessibility_label(format!("选择{}模型预设", slot.label()))
            .ghost()
            .with_size(Size::Size(px(24.)))
            .icon(IconName::ChevronDown)
            .dropdown_menu_with_anchor(gpui::Anchor::TopRight, move |mut menu, _, _| {
                menu = menu.min_w(px(226.));
                for &name in slot.presets(provider) {
                    let owner = house.clone();
                    menu = menu.item(PopupMenuItem::new(name).checked(name == selected).on_click(
                        move |_, _, cx| {
                            let _ = owner.update(cx, |this, cx| {
                                if !matches!(this.page.as_str(), "settings" | "brain")
                                    || this.settings.tab != Section::Model
                                {
                                    return;
                                }
                                let mut form = this.settings.form(&this.state);
                                let endpoint = &mut form.endpoints[slot as usize];
                                if endpoint.provider != provider || endpoint.model == name {
                                    return;
                                }
                                this.clear_fields(&slot.field("model"));
                                endpoint.model = name.into();
                                this.settings.update_model(form, slot);
                                cx.notify();
                            });
                        },
                    ));
                }
                menu
            });
        col()
            .relative()
            .child(editor)
            .child(div().absolute().right(px(4.)).top(px(5.)).child(trigger))
    }

    fn settings_service(&mut self, slot: Slot, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let form = self.settings.form(&self.state);
        let ep = form.endpoint(slot);
        let current = Models::read(&self.state);
        let same = Destination::from(ep) == Destination::from(current.endpoint(slot));
        let src_key = format!("{}Source", slot.key());
        let saved_source = self.state[&src_key].as_str().unwrap_or("未设置密钥");
        let saved_here = same && saved_source == "已保存到本机";
        let changed = !same || form.pending_key(slot);
        let source = if changed { "待保存" } else { saved_source };
        let heading = if slot == Slot::Image {
            "生图模型"
        } else {
            "对话模型"
        };
        let mut section = card(p).gap(px(12.)).child(
            row()
                .w_full()
                .justify_between()
                .child(settings_heading(p, slot.key(), heading))
                .child(settings_tag(p, source.to_owned())),
        );
        let provider = self.select(
            &slot.field("provider"),
            provider_id(ep.provider),
            PROVIDERS
                .iter()
                .map(|(id, text)| (id.to_string(), text.to_string()))
                .collect(),
            window,
            cx,
            move |this, value, _, cx| {
                let Ok(kind) = serde_json::from_value::<Kind>(Value::String(value)) else {
                    return;
                };
                let mut form = this.settings.form(&this.state);
                if form.endpoint(slot).provider == kind {
                    return;
                }
                this.clear_fields(&slot.field(""));
                form.endpoints[slot as usize] = slot.preset(kind);
                form.destinations[slot as usize] = None;
                this.settings.update_model(form, slot);
                cx.notify();
            },
        );
        let model = self.settings_model_field(slot, ep.provider, &ep.model, window, cx);
        let inner = self.content_width(window) - 32.;
        let provider_width = (inner - 13.) * 4. / 9.;
        section = section.child(
            row()
                .w_full()
                .items_start()
                .gap(px(13.))
                .child(
                    col()
                        .w(px(provider_width))
                        .flex_none()
                        .gap(px(5.))
                        .child(field_caption("服务商"))
                        .child(provider),
                )
                .child(
                    col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(5.))
                        .child(field_caption("模型 ID"))
                        .child(model),
                ),
        );
        if ep.provider != Kind::Openai {
            let helper = if ep.provider == Kind::Qwen {
                "可使用对应地域的百炼业务空间地址。"
            } else {
                "填写接口基础地址，程序会自动添加请求路径。"
            };
            section = section.child(
                col()
                    .gap(px(5.))
                    .child(field_caption("服务地址"))
                    .child(self.field(&slot.field("base"), &ep.base, "https://…", window, cx))
                    .child(hint(p, helper)),
            );
        }

        let auth = self.select(
            &slot.field("auth"),
            auth_id(ep.auth),
            slot.auth_choices(ep.provider),
            window,
            cx,
            move |this, value, _, cx| {
                let Ok(auth) = serde_json::from_value::<Auth>(Value::String(value)) else {
                    return;
                };
                let mut form = this.settings.form(&this.state);
                if form.endpoint(slot).auth == auth {
                    return;
                }
                this.clear_fields(&slot.field("secret"));
                form.destinations[slot as usize] = None;
                form.endpoints[slot as usize].auth = auth;
                this.settings.update_model(form, slot);
                cx.notify();
            },
        );
        let mut credential = row()
            .w_full()
            .gap(px(8.))
            .child(col().w(relative(0.47)).flex_none().child(auth));
        if matches!(ep.auth, Auth::Saved | Auth::Auto) {
            let placeholder = if saved_here {
                "留空保留现有密钥"
            } else {
                "粘贴密钥，仅保存在本机"
            };
            credential = credential.child(col().min_w_0().flex_1().child(self.secret(
                &slot.field("secret"),
                "",
                placeholder,
                window,
                cx,
            )));
        }
        section = section.child(
            col()
                .gap(px(5.))
                .child(field_caption("API Key"))
                .child(credential)
                .child(hint(p, auth_help(ep.provider, ep.auth))),
        );
        if slot == Slot::Image {
            if ep.provider == Kind::Qwen {
                section = section.child(hint(
                    p,
                    "绘制新动作需要支持参考图编辑的模型。千问图像 2.1 支持生成透明 PNG。",
                ));
            } else {
                let alpha = toggle(p, slot.field("alpha"), ep.native_alpha)
                    .aria_label("请求透明背景")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let mut form = this.settings.form(&this.state);
                        let ep = &mut form.endpoints[slot as usize];
                        ep.native_alpha = !ep.native_alpha;
                        this.settings.update_model(form, slot);
                        cx.notify();
                    }));
                section = section.child(settings_row(
                    p,
                    "请求透明背景",
                    "发送 background 和 output_format 参数。服务不支持时可关闭。",
                    alpha,
                ));
            }
        }
        let checking = self.settings.testing.is_some_and(|probe| probe.slot == slot);
        let can_test =
            !self.settings.busy() && self.settings.testing.is_none() && self.state["testing"] != true;
        let text = if checking {
            "正在连接…"
        } else if slot == Slot::Chat {
            "测试对话"
        } else {
            "检查模型列表"
        };
        let test = btn(p, slot.field("test"), text)
            .flex_row_reverse()
            .child(icon("refresh", 14., p.ink))
            .when(!can_test, |b| b.opacity(0.52))
            .when(can_test, |b| {
                b.on_click(cx.listener(move |this, _, _, cx| this.settings_probe(slot, cx)))
            });
        let clear = quiet(p, slot.field("clear"), "清除本机密钥").when(!self.settings.busy(), |b| {
            b.on_click(cx.listener(move |this, _, _, cx| this.settings_delete_key(slot, cx)))
        });
        section = section.child(row().w_full().justify_between().child(test).child(clear));
        if let Some((ok, message)) = &self.settings.results[slot as usize] {
            section =
                section.child(hint(p, message.clone()).text_color(if *ok { p.positive } else { p.red }));
        }
        section
    }

    pub(super) fn settings_models(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let active = self.settings.form(&self.state).enabled;
        let ai = toggle(p, "settings.model.enabled", active)
            .aria_label("AI 大脑")
            .on_click(cx.listener(|this, _, _, cx| {
                let mut form = this.settings.form(&this.state);
                form.enabled = !form.enabled;
                this.settings.models = Some(form);
                this.settings.touch(Section::Model);
                cx.notify();
            }));
        col()
            .gap(px(12.))
            .child(card(p).child(settings_row(
                p,
                "AI 大脑",
                "打开后可聊天、学习习惯，主动汇报需另行开启。",
                ai,
            )))
            .child(self.settings_service(Slot::Chat, window, cx))
            .child(self.settings_service(Slot::Image, window, cx))
            .child(hint(
                p,
                "手动输入的密钥保存在 Windows 凭据管理器中。兼容接口使用 Chat Completions、Images Generations 和 Images Edits。",
            ))
    }
}
