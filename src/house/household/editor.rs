use super::view::Ticket;
use super::*;

const NAME: &str = "household.name";
const SPECIES: &str = "household.species";
const REASON: &str = "household.reason";
const FIRST: &str = "household.first";
const SECOND: &str = "household.second";
const DRAWING: &str = "household.drawing";

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Edit {
    Design,
    Rename,
    Teach,
}

#[derive(Clone)]
pub(super) struct Form {
    kind: Edit,
    ticket: Ticket,
    initial: String,
    temperament: String,
    prefer_second: bool,
    paw: bool,
    frames: u32,
}

impl Edit {
    fn title(self) -> &'static str {
        match self {
            Self::Design => "一起设计小伙伴",
            Self::Rename => "给小伙伴改名",
            Self::Teach => "教新本领",
        }
    }

    fn submit(self) -> &'static str {
        match self {
            Self::Design => "许下心愿",
            Self::Rename => "保存",
            Self::Teach => "绘制动作 · 1 张",
        }
    }
}

fn input(caption: &'static str, content: AnyElement) -> Div {
    col()
        .flex_1()
        .min_w_0()
        .gap_1()
        .child(label(caption))
        .child(content)
}

fn choices(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(value, text)| (value.to_string(), text.to_string()))
        .collect()
}

fn validate(value: String, limit: usize) -> Result<String, String> {
    let clean = value.trim().replace("\r\n", "\n");
    if clean.is_empty() {
        return Err("不能为空".into());
    }
    if clean.chars().count() > limit {
        return Err(format!("不能超过 {limit} 个字"));
    }
    if clean.chars().any(|c| c.is_control() && c != '\n') {
        return Err("包含不可用的字符".into());
    }
    Ok(clean)
}

impl House {
    pub(super) fn hh_open(&mut self, kind: Edit, cx: &mut Context<Self>) {
        let Some(page) = &self.household.data else { return };
        let m = page.current(self.household.adding);
        if kind == Edit::Teach && !m.is_some_and(Member::can_teach) {
            return;
        }
        let initial = if kind == Edit::Rename {
            m.map(Member::name).unwrap_or_default().to_owned()
        } else {
            String::new()
        };
        self.household.form = Some(Form {
            kind,
            ticket: Ticket::of(page, self.household.adding),
            initial,
            temperament: "curious".into(),
            prefer_second: false,
            paw: false,
            frames: 4,
        });
        self.clear_fields("household.");
        self.modal(kind.title(), cx, |this, window, cx| this.hh_edit(window, cx));
    }

    pub(super) fn hh_close(&mut self, cx: &mut Context<Self>) {
        self.close_modal(cx);
        self.household.form = None;
        self.clear_fields("household.");
    }

    fn hh_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let Some(form) = self.household.form.clone() else {
            return col();
        };
        let key = if form.kind == Edit::Teach { DRAWING } else { NAME };
        let first_render = !self.has_field(key);
        let body = match form.kind {
            Edit::Design => self.hh_design(&form, window, cx),
            Edit::Rename => col().child(input(
                "名字",
                self.field(NAME, &form.initial, "小伙伴的名字", window, cx),
            )),
            Edit::Teach => self.hh_lesson(&form, window, cx),
        };
        if first_render {
            self.focus_field(key, window, cx);
        }
        body.gap_3().child(
            row()
                .w_full()
                .justify_end()
                .child(control(p, "close", "取消", Tone::Plain, cx))
                .child(control(p, "submit", form.kind.submit(), Tone::Primary, cx)),
        )
    }

    fn hh_design(&mut self, form: &Form, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let top = row()
            .w_full()
            .gap_3()
            .child(input("名字", self.field(NAME, "", "团团", window, cx)))
            .child(input("种类", self.field(SPECIES, "", "小熊猫", window, cx)));
        let reason = input(
            "为什么想养它？",
            self.area(REASON, "", "想和它一起爬上窗沿看风景。", 2, window, cx),
        );
        let looks = row()
            .w_full()
            .gap_3()
            .child(input(
                "模样一",
                self.area(FIRST, "", "栗色毛发，尾巴有白色环纹", 3, window, cx),
            ))
            .child(input(
                "模样二",
                self.area(SECOND, "", "浅金色毛发，黑耳尖，尾巴有棕色环纹", 3, window, cx),
            ));
        let personality = self.select(
            "household.temperament",
            &form.temperament,
            choices(&[("curious", "好奇"), ("shy", "慢热"), ("playful", "爱玩")]),
            window,
            cx,
            |this, choice, _, cx| {
                if let Some(form) = &mut this.household.form {
                    form.temperament = choice;
                }
                cx.notify();
            },
        );
        let preference = self.select(
            "household.preference",
            if form.prefer_second { "1" } else { "0" },
            choices(&[("0", "模样一"), ("1", "模样二")]),
            window,
            cx,
            |this, choice, _, cx| {
                if let Some(form) = &mut this.household.form {
                    form.prefer_second = choice == "1";
                }
                cx.notify();
            },
        );
        col().child(top).child(reason).child(looks).child(
            row()
                .w_full()
                .gap_3()
                .child(input("性格", personality))
                .child(input("偏爱", preference)),
        )
    }

    fn hh_lesson(&mut self, form: &Form, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let detail = input(
            "动作描述",
            self.area(DRAWING, "", "伸出一只前爪和我击掌", 3, window, cx),
        );
        let mut modes = choices(&[("custom", "专属动作")]);
        if self
            .household
            .data
            .as_ref()
            .and_then(|d| d.current(false))
            .is_some_and(|m| !m.has_trick("paw"))
        {
            modes.push(("paw".into(), "抬爪接球".into()));
        }
        let trick = self.select(
            "household.trick",
            if form.paw { "paw" } else { "custom" },
            modes,
            window,
            cx,
            |this, choice, _, cx| {
                if let Some(form) = &mut this.household.form {
                    form.paw = choice == "paw";
                }
                cx.notify();
            },
        );
        let frames = self.select(
            "household.frames",
            &form.frames.to_string(),
            choices(&[("4", "4 帧"), ("6", "6 帧"), ("8", "8 帧")]),
            window,
            cx,
            |this, choice, _, cx| {
                if let Some(form) = &mut this.household.form {
                    form.frames = choice.parse().unwrap_or(4);
                }
                cx.notify();
            },
        );
        col().child(detail).child(
            row()
                .w_full()
                .gap_3()
                .child(input("动作", trick))
                .child(input("帧数", frames)),
        )
    }

    fn hh_content(
        &mut self,
        key: &str,
        caption: &str,
        limit: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        match validate(self.value(key, cx), limit) {
            Ok(value) => Some(value),
            Err(error) => {
                self.focus_field(key, window, cx);
                self.toast(format!("{caption}{error}"), cx);
                None
            }
        }
    }

    pub(super) fn hh_submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(form), Some(page)) = (self.household.form.clone(), self.household.data.clone()) else {
            return;
        };
        if form.ticket != Ticket::of(&page, self.household.adding) {
            self.toast("小伙伴的状态已变化，请重新选择", cx);
            return;
        }
        if form.kind == Edit::Teach {
            let Some(m) = page.current(false).filter(|m| m.can_teach()) else {
                self.toast("等小伙伴准备好后再教新本领吧", cx);
                return;
            };
            let Some(drawing) = self.hh_content(DRAWING, "动作描述", 500, window, cx) else {
                return;
            };
            let trick = if form.paw { "paw".to_owned() } else { m.new_trick() };
            self.hh_request(
                "teach",
                json!({"trick":trick,"drawing":drawing,"frames":form.frames}),
                cx,
            );
            return;
        }
        let Some(name) = self.hh_content(NAME, "名字", 32, window, cx) else {
            return;
        };
        if form.kind == Edit::Rename {
            self.hh_request("rename", json!({"name":name}), cx);
            return;
        }
        let Some(species) = self.hh_content(SPECIES, "种类", 48, window, cx) else {
            return;
        };
        let Some(reason) = self.hh_content(REASON, "心愿", 280, window, cx) else {
            return;
        };
        let Some(a) = self.hh_content(FIRST, "模样一", 360, window, cx) else {
            return;
        };
        let Some(b) = self.hh_content(SECOND, "模样二", 360, window, cx) else {
            return;
        };
        if a == b {
            self.focus_field(SECOND, window, cx);
            self.toast("请设计两种不同的模样", cx);
            return;
        }
        self.hh_request(
            "design",
            json!({"wish":{
                "name":name,"species":species,"reason":reason,"looks":[a,b],
                "preferred":usize::from(form.prefer_second),"temperament":form.temperament,
            }}),
            cx,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::validate;

    #[test]
    fn descriptions_match_model_limits_and_keep_multiline_chinese() {
        assert_eq!(validate("  伸爪\r\n接球  ".into(), 5).unwrap(), "伸爪\n接球");
        assert!(validate("兔".repeat(33), 32).is_err());
        assert!(validate("  ".into(), 32).is_err());
    }
}
