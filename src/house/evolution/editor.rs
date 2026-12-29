use super::*;

const NAME: &str = "evolution.move.name";
const PROMPT: &str = "evolution.move.prompt";
const STRIDE: &str = "evolution.move.stride";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Edit {
    Draw,
    Properties,
    Rename,
}

#[derive(Clone)]
pub(super) struct Editor {
    mode: Edit,
    id: String,
    label: String,
    prompt: String,
    frames: usize,
    standard: bool,
    paired: bool,
    travel: String,
    stride: String,
}

impl Editor {
    fn new(mode: Edit, item: &Value) -> Self {
        let pose = if mode == Edit::Draw && item["backup"].is_object() {
            &item["backup"]
        } else {
            &item["pose"]
        };
        let motion = &pose["motion"];
        let travel = if !motion.is_object() {
            "stay"
        } else {
            match list(&motion["surfaces"]) {
                [single] if single == "ground" => "ground",
                [single] if single == "window_top" => "window_top",
                _ => "both",
            }
        };
        Self {
            mode,
            id: word(&pose["id"]).into(),
            label: word(&pose["label"]).into(),
            prompt: word(&pose["prompt"]).into(),
            standard: item["standard"] == true,
            paired: pose["needs_companion"] == true,
            frames: pose["frames"].as_u64().unwrap_or(4).clamp(2, 8) as usize,
            travel: travel.into(),
            stride: motion["stride_per_cycle"]
                .as_f64()
                .map_or_else(|| "0.45".to_owned(), |s| format!("{}", s as f32)),
        }
    }

    fn locked_pair(&self) -> bool {
        matches!(self.id.as_str(), "offer_paw" | "hold_companion")
    }

    fn payload(&self, name: &str, prompt: &str, stride: &str) -> Result<Value, &'static str> {
        let label = name.trim();
        if label.is_empty() || label.chars().count() > 32 || label.chars().any(char::is_control) {
            return Err("名称请填 1 至 32 个字");
        }
        let mut data = json!({"id":self.id,"label":label});
        if self.mode == Edit::Rename {
            return Ok(data);
        }
        if self.mode == Edit::Draw {
            let text = prompt.trim();
            if text.is_empty() || text.chars().count() > 600 || text.contains('\0') {
                return Err("动作描述请填 1 至 600 个字");
            }
            data["frames"] = self.frames.into();
            data["prompt"] = text.into();
        }
        if !self.standard {
            data["needs_companion"] = (self.paired || self.locked_pair()).into();
            data["motion"] = if self.travel == "stay" {
                Value::Null
            } else {
                let distance = stride
                    .trim()
                    .parse::<f32>()
                    .ok()
                    .filter(|s| (0.05..=4.).contains(s))
                    .ok_or("每轮前进距离应为 0.05 至 4 个身宽")?;
                let surfaces = match self.travel.as_str() {
                    "both" => json!(["ground", "window_top"]),
                    "ground" | "window_top" => json!([self.travel]),
                    _ => return Err("请选择移动范围"),
                };
                json!({"kind":"along_surface","stride_per_cycle":distance,"surfaces":surfaces})
            }
        }
        Ok(data)
    }
}

impl House {
    pub(super) fn ev_open_edit(&mut self, mode: Edit, id: &str, cx: &mut Context<Self>) {
        let item = self.ev_item(id).cloned().unwrap_or(Value::Null);
        let e = &self.state["evolution"];
        if !id.is_empty() && (!item.is_object() || id == "look" || item["running"] == true) {
            return;
        }
        let mut draft = Editor::new(mode, &item);
        let caption = match mode {
            Edit::Rename => {
                draft.label = word(&e["name"]).to_owned();
                draft.id = word(&e["active"]).to_owned();
                "造型名称"
            }
            Edit::Properties => "编辑动作",
            Edit::Draw if id.is_empty() => "自定义动作",
            Edit::Draw if item["kind"] == "ready" => "重画动作",
            Edit::Draw if item["kind"] == "missing" => "为当前造型补画",
            Edit::Draw => "学习动作",
        };
        self.clear_fields("evolution.move.");
        self.evolution.preview = None;
        self.evolution.editor = Some(draft);
        self.modal(caption, cx, |this, window, cx| this.ev_edit_form(window, cx));
    }

    pub(super) fn ev_save_edit(&mut self, cx: &mut Context<Self>) {
        let Some(form) = self.evolution.editor.as_ref() else {
            return;
        };
        let name = if form.standard {
            form.label.clone()
        } else {
            self.value(NAME, cx)
        };
        let prompt = if form.mode == Edit::Draw {
            self.value(PROMPT, cx)
        } else {
            String::new()
        };
        let stride = if form.travel != "stay" && !form.standard {
            self.value(STRIDE, cx)
        } else {
            String::new()
        };
        let data = match form.payload(&name, &prompt, &stride) {
            Ok(data) => data,
            Err(text) => {
                self.toast(text, cx);
                return;
            }
        };
        let e = &self.state["evolution"];
        match form.mode {
            Edit::Rename => {
                let label = word(&data["label"]);
                if let Err(error) = crate::evolution::Evolution::outfit_name(label) {
                    self.toast(error.to_string(), cx);
                    return;
                }
                if list(&e["looks"])
                    .iter()
                    .any(|l| l["label"] == label && l["id"] != form.id)
                {
                    self.toast("衣柜里已经有同名造型", cx);
                    return;
                }
                self.ev_send("evo.rename", data);
                self.ev_close(cx);
            }
            Edit::Properties => {
                self.ev_send("evo.edit", data);
                self.ev_close(cx);
            }
            Edit::Draw => {
                if self.state["imageReady"] != true {
                    self.toast("请先配置生图服务", cx);
                    return;
                }
                if self.ev_busy() {
                    self.toast("请等待当前绘图完成", cx);
                    return;
                }
                let message = format!(
                    "为「{}」绘制 {} 帧「{}」？将发送角色形象、动作描述和可用的动作参考图，调用一次生图服务，服务商可能收费。",
                    word(&e["name"]),
                    form.frames,
                    word(&data["label"])
                );
                self.ev_confirm(message, "evo.draw", data, true, cx);
            }
        }
    }

    fn ev_edit_form(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let Some(draft) = self.evolution.editor.clone() else {
            return col();
        };
        let rename = draft.mode == Edit::Rename;
        let drawing = draft.mode == Edit::Draw;
        let name = if draft.standard {
            label(draft.label.clone())
                .font_weight(FontWeight::SEMIBOLD)
                .into_any_element()
        } else {
            self.field(
                NAME,
                &draft.label,
                if rename {
                    "如，雨天散步"
                } else {
                    "如，鞠躬"
                },
                window,
                cx,
            )
        };
        let mut first =
            row()
                .items_start()
                .child(field_cell(p, if rename { "造型名称" } else { "动作名称" }, name));
        if !rename {
            let (title, field) = if !drawing {
                ("动作代号", label(draft.id.clone()).into_any_element())
            } else if draft.standard {
                (
                    "动作帧数",
                    label(format!("{} 帧", draft.frames)).into_any_element(),
                )
            } else {
                let options = (2..=8).map(|n| (n.to_string(), format!("{n} 帧"))).collect();
                let frames = self.select(
                    "evolution.move.frames",
                    &draft.frames.to_string(),
                    options,
                    window,
                    cx,
                    |this, value, _, cx| {
                        if let Some(edit) = this.evolution.editor.as_mut()
                            && let Ok(count) = value.parse::<usize>()
                        {
                            edit.frames = count.clamp(2, 8);
                            cx.notify();
                        }
                    },
                );
                ("动作帧数", frames)
            };
            first = first.child(field_cell(p, title, field));
        }
        let mut form = col().gap_3().child(first);
        if drawing {
            let prompt = self.area(
                PROMPT,
                &draft.prompt,
                "双手放在身侧，低头弯腰，再抬头微笑。",
                3,
                window,
                cx,
            );
            form = form.child(col().gap_1().child(hint(p, "动作描述")).child(prompt));
        }
        if !draft.standard && !rename {
            form = form.child(self.ev_motion_fields(&draft, window, cx));
        }
        if drawing {
            form = form.child(hint(
                p,
                format!(
                    "「{}」 · 1 次生图，服务商可能收费。",
                    word(&self.state["evolution"]["name"])
                ),
            ));
        } else if !rename {
            form = form.child(hint(p, "名称和互动方式会应用到所有造型。"));
        }
        let mut footer = row().justify_end().child(
            btn(p, "evolution.edit.cancel", "取消").on_click(cx.listener(|this, _, _, cx| this.ev_close(cx))),
        );
        if drawing && self.state["imageReady"] != true {
            footer = footer.child(
                primary(p, "evolution.edit.settings", "配置生图").on_click(cx.listener(|this, _, _, cx| {
                    this.ev_close(cx);
                    this.go("settings", cx);
                })),
            );
        } else if drawing && self.ev_busy() {
            footer = footer.child(hint(p, "请等待当前绘图完成"));
        } else {
            footer = footer.child(
                primary(
                    p,
                    "evolution.edit.save",
                    if drawing { "开始绘制" } else { "保存" },
                )
                .on_click(cx.listener(|this, _, _, cx| this.ev_save_edit(cx))),
            );
        }
        form.child(sep(p)).child(footer)
    }

    fn ev_motion_fields(&mut self, draft: &Editor, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let options = choices(&[
            ("stay", "原地表演"),
            ("both", "地面和窗沿"),
            ("ground", "只在地面"),
            ("window_top", "只在窗沿"),
        ]);
        let travel = self.select(
            "evolution.move.travel",
            &draft.travel,
            options,
            window,
            cx,
            |this, value, _, cx| {
                if let Some(form) = this.evolution.editor.as_mut() {
                    form.travel = value;
                    cx.notify();
                }
            },
        );
        let mut movement = row().items_start().child(field_cell(p, "移动范围", travel));
        if draft.travel != "stay" {
            let stride = self.field(STRIDE, &draft.stride, "0.05 至 4", window, cx);
            movement = movement.child(field_cell(p, "每轮前进的身宽", stride));
        }
        let mut pair = row().justify_between().child(label("需要小伙伴"));
        if draft.locked_pair() {
            pair = pair.child(hint(p, "互动动作"));
        } else {
            pair = pair.child(
                toggle(p, "evolution.move.pair", draft.paired)
                    .aria_label("需要小伙伴")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(form) = this.evolution.editor.as_mut() {
                            form.paired = !form.paired;
                            cx.notify();
                        }
                    })),
            );
        }
        col().gap_2().child(movement).child(pair)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn travel_round_trips_and_invalid_input_cannot_start_a_paid_job() {
        let action = json!({"pose":{"id":"tiptoe","frames":6,"label":"轻步","motion":{"kind":"along_surface","stride_per_cycle":0.45,"surfaces":["window_top"]}}});
        let form = Editor::new(Edit::Draw, &action);
        assert!(form.payload("轻步", "", "0.45").is_err());
        assert!(form.payload("轻步", "踮脚", "NaN").is_err());
        let payload = form.payload("轻步", "踮脚", "0.45").unwrap();
        assert_eq!(payload["motion"]["surfaces"], json!(["window_top"]));
        assert_eq!(payload["frames"], 6);
        assert_eq!(payload["id"], "tiptoe");
    }

    #[test]
    fn edits_keep_partner_requirements_without_requesting_new_frames() {
        let form = Editor::new(Edit::Properties, &json!({"pose":{"id":"offer_paw"}}));
        let payload = form.payload("碰爪", "", "").unwrap();
        assert_eq!(payload["needs_companion"], true);
        assert!(payload.get("prompt").is_none() && payload.get("frames").is_none());
    }
}
