use super::*;
use litepet_core::life::Persona;

const NAME: &str = "home.persona.name";
const ADDRESS: &str = "home.persona.address";
const TRAIT: &str = "home.persona.custom";
const PHRASE: &str = "home.persona.phrase";
const NOTES: &str = "home.persona.notes";
const CUSTOM: &str = "custom";

pub(super) fn choice(profile: &Value) -> &'static str {
    let selected = profile["personality"].as_str().unwrap_or_default();
    PERSONALITIES
        .iter()
        .find(|(id, ..)| *id == selected)
        .map_or(CUSTOM, |(id, ..)| *id)
}

fn check(person: &Persona) -> Option<(&'static str, String)> {
    for (key, caption, value, limit) in [
        (NAME, "宠物名字", &person.name, 48),
        (ADDRESS, "称呼", &person.call_user, 32),
        (TRAIT, "性格", &person.personality, 160),
        (PHRASE, "口头禅", &person.catchphrase, 120),
        (NOTES, "喜好和故事", &person.notes, 1000),
    ] {
        if matches!(key, NAME | TRAIT) && value.trim().is_empty() {
            return Some((key, format!("请填写{caption}")));
        }
        if value.trim().chars().count() > limit {
            return Some((key, format!("{caption}最多可填写 {limit} 个字")));
        }
    }
    None
}

fn field_row(caption: &'static str, input: AnyElement) -> Div {
    col()
        .min_w_0()
        .gap(px(6.))
        .child(
            label(caption)
                .text_size(px(12.5))
                .line_height(px(18.1))
                .font_weight(FontWeight::NORMAL),
        )
        .child(input)
}

impl House {
    pub(super) fn save_companion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let read = |key| self.value(key, cx).trim().to_owned();
        let personality = if self.home.personality == CUSTOM {
            read(TRAIT)
        } else {
            self.home.personality.clone()
        };
        let person = Persona {
            name: read(NAME),
            call_user: read(ADDRESS),
            personality,
            catchphrase: read(PHRASE),
            notes: read(NOTES),
        };
        if let Some((key, reason)) = check(&person) {
            self.toast(reason, cx);
            self.focus_field(key, window, cx);
            return;
        }
        self.send("persona", json!({"persona":person}));
        self.go("home", cx);
    }

    pub(super) fn render_companion_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let profile = &self.state["persona"];
        let text = |key: &str| profile[key].as_str().unwrap_or_default().to_owned();
        let name = text("name");
        let address = text("call_user");
        let phrase = text("catchphrase");
        let notes = text("notes");
        let initial = choice(profile);
        let custom = if initial == CUSTOM {
            text("personality")
        } else {
            String::new()
        };
        if self.home.personality.is_empty() {
            self.home.personality = initial.to_owned();
        }
        let selection = self.home.personality.clone();
        let mut choices = PERSONALITIES
            .iter()
            .map(|&(key, label, ..)| (key.to_owned(), label.to_owned()))
            .collect::<Vec<_>>();
        choices.push((CUSTOM.to_owned(), "自定义".to_owned()));
        let portrait = self.picture(self.state["portrait"].as_str().unwrap_or_default(), 48., 52.);
        let head = row()
            .gap(px(10.))
            .child(
                icon_btn(p, "home.persona.back", "arrowLeft")
                    .tooltip(|w, cx| Tooltip::new("返回陪伴").build(w, cx))
                    .on_click(cx.listener(|this, _, _, cx| this.go("home", cx))),
            )
            .child(title("宠物资料"));
        let identity = row().w_full().gap(px(10.)).child(portrait).child(
            label(name.clone())
                .text_size(px(13.5))
                .line_height(px(19.6))
                .font_weight(FontWeight::SEMIBOLD)
                .truncate(),
        );
        let names = row()
            .w_full()
            .gap(px(15.))
            .child(field_row("宠物名字", self.field(NAME, &name, "宠物名字", window, cx)).flex_1())
            .child(
                field_row(
                    "怎么称呼你",
                    self.field(ADDRESS, &address, "例如，主人", window, cx),
                )
                .flex_1(),
            );
        let picker = self.select(
            "home.persona.trait",
            &selection,
            choices,
            window,
            cx,
            |this, value, _, cx| {
                this.home.personality = value;
                cx.notify();
            },
        );
        let mut traits = field_row("性格", picker);
        if selection == CUSTOM {
            traits = traits.child(self.field(TRAIT, &custom, "希望它有怎样的性格？", window, cx));
        }
        let biography = self.area(
            NOTES,
            &notes,
            "喜欢什么、有什么小习惯，或一起经历过的事",
            5,
            window,
            cx,
        );
        let phrase = self.field(PHRASE, &phrase, "它常说的一句话", window, cx);
        let actions = row().w_full().justify_end().child(
            primary(p, "home.persona.save", "保存资料")
                .on_click(cx.listener(|this, _, window, cx| this.save_companion(window, cx))),
        );
        let form = card(p)
            .gap(px(12.))
            .child(identity)
            .child(names)
            .child(traits)
            .child(field_row("口头禅", phrase))
            .child(field_row("喜好和故事", biography))
            .child(actions);
        col().gap(px(12.)).child(head).child(form)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn labels_custom_personalities_and_counts_unicode_as_the_backend_does() {
        assert_eq!(choice(&json!({"personality":"gentle"})), "gentle");
        let profile = json!({"personality":"喜欢观察雨滴","call_user":"阿温","catchphrase":"喵！"});
        assert_eq!(choice(&profile), CUSTOM);
        assert_eq!(about(&profile), "喜欢观察雨滴 · 叫你「阿温」 · 口头禅「喵！」");
        let mut person = Persona {
            name: "小".repeat(48),
            personality: "重视朋友".into(),
            ..Default::default()
        };
        assert!(check(&person).is_none());
        person.name.push('猫');
        assert_eq!(check(&person).unwrap().0, NAME);
        person.name = "小猫".into();
        person.personality = "  ".into();
        assert_eq!(check(&person).unwrap().0, TRAIT);
    }
}
