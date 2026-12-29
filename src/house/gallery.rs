//! A pet switch changes the active identity. Sharing, importing a public
//! character and restoring a private copy have separate consent controls.
use super::*;
use gpui::ExternalPaths;

mod catalog;
mod input;

struct Installing {
    request: String,
    owner: String,
    activate: bool,
}

#[derive(Default)]
pub(super) struct State {
    archived: bool,
    take: bool,
    give: bool,
    format: Format,
    online: bool,
    catalog: catalog::Catalog,
    installing: Option<Installing>,
}

impl State {
    fn abandon_switch(&mut self) {
        if let Some(job) = &mut self.installing {
            job.activate = false;
        }
    }

    fn completion(&mut self, report: &Value, owner: &str, here: bool) -> Option<Value> {
        let job = self
            .installing
            .take_if(|job| report["request"] == job.request && report["owner"] == job.owner)?;
        if !here || !job.activate || job.owner != owner || report["ok"] != true {
            return None;
        }
        let id = report["activate"].as_str().filter(|s| !s.is_empty())?;
        Some(json!({"request":job.request,"id":id}))
    }

    fn export(&mut self) -> Value {
        let habits = self.format == Format::Pet && self.give;
        self.give = false;
        json!({"format":self.format.code(),"habits":habits})
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Format {
    #[default]
    Pet,
    Hermes,
    Png,
    Webp,
}

impl Format {
    const CHOICES: [(Self, &'static str); 4] = [
        (Self::Pet, "LitePet 宠物包"),
        (Self::Hermes, "Hermes ZIP"),
        (Self::Png, "PNG 动画图集"),
        (Self::Webp, "WebP 动画图集"),
    ];

    fn code(self) -> &'static str {
        match self {
            Self::Pet => "litepet",
            Self::Hermes => "hermes",
            Self::Png => "png",
            Self::Webp => "webp",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::Pet => "包含名字、性格、口头禅和当前造型的动作，不包含对话、日记、记忆或密钥。",
            Self::Hermes => "包含名字和九行基础动作图集。自定义动作可用 LitePet 宠物包分享。",
            Self::Png | Self::Webp => "透明背景的标准动作图集。基础动作需要完整，环顾动作可选。",
        }
    }
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

fn archivable(id: &str, current: &str) -> bool {
    !id.is_empty() && id != "xiaoke" && id != current
}

const TILE_GAP: f32 = 13.;
const MIN_TILE: f32 = 164.;

fn column_count(width: f32) -> u16 {
    ((width + TILE_GAP) / (MIN_TILE + TILE_GAP)).floor().max(1.) as u16
}

fn heading(text: impl Into<SharedString>) -> Div {
    label(text)
        .text_size(px(13.5))
        .line_height(px(19.5))
        .font_weight(FontWeight::SEMIBOLD)
}

fn habit_check(p: Palette, id: &'static str, caption: &'static str, checked: bool) -> gpui::Stateful<Div> {
    let (fill, ink) = p.button_pair();
    let square = div()
        .flex_none()
        .size(px(16.))
        .flex()
        .justify_center()
        .items_center()
        .rounded(px(2.))
        .border_1()
        .border_color(if checked { fill } else { p.muted })
        .bg(if checked { fill } else { p.field })
        .when(checked, |b| b.child(icon("check", 13., ink)));
    quiet(p, id, caption)
        .role(gpui::Role::CheckBox)
        .aria_label(caption)
        .aria_toggled(checked.into())
        .min_h(px(22.))
        .h(px(22.))
        .px(px(3.))
        .py_0()
        .gap(px(13.))
        .text_size(px(13.))
        .line_height(px(19.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.ink)
        .flex_row_reverse()
        .child(square)
}

impl House {
    fn gallery_busy(&self) -> bool {
        self.gallery.installing.is_some() || self.state["galleryInstalling"] == true
    }

    fn gallery_submit(&mut self, action: &str, mut args: Value, cx: &mut Context<Self>) {
        if self.gallery_busy() || self.page != "gallery" || self.closing || self.target.is_some() {
            return;
        }
        let request = uuid::Uuid::new_v4().to_string();
        let owner = text(&self.state, "id").to_owned();
        self.gallery.installing = Some(Installing {
            request: request.clone(),
            owner,
            activate: true,
        });
        args["request"] = Value::String(request);
        self.send(action, args);
        cx.notify();
    }
    pub(super) fn render_gallery(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let body = if self.gallery.online {
            self.render_petdex(window, cx)
        } else {
            self.local_gallery(window, cx)
        };
        body.drag_over::<ExternalPaths>(move |style, _, _, _| style.bg(p.selection).rounded_lg())
            .on_drop(
                cx.listener(|this, paths: &ExternalPaths, window, cx| this.gallery_drop(paths, window, cx)),
            )
    }

    pub(super) fn receive_gallery(
        &mut self,
        event: &str,
        payload: &Value,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            "catalog" => self.gallery.catalog.load(payload),
            "petdex" => self.gallery.catalog.received(payload),
            "gallery.catalogFailed" => self.gallery.catalog.failed(),
            "gallery.result" => {
                let here = self.page == "gallery"
                    && self.target.is_none()
                    && !self.closing
                    && !self.picking
                    && !self.overlays.active();
                if let Some(activation) = self.gallery.completion(payload, text(&self.state, "id"), here) {
                    self.send("gallery.activate", activation);
                }
            }
            "input" | "submit" => {
                if let Some(key) = payload.as_str() {
                    self.gallery_search(key, cx);
                }
                return;
            }
            "leave" | "closing" if self.page == "gallery" => {
                self.gallery.abandon_switch();
                self.gallery.take = false;
                self.gallery.give = false;
                self.gallery.online = false;
                return;
            }
            _ => return,
        }
        if self.page == "gallery" {
            cx.notify();
        }
    }

    fn local_gallery(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let profiles = self.state["gallery"].as_array().map_or(&[][..], Vec::as_slice);
        let visible = profiles.iter().filter(|pet| pet["hidden"] != true).count();
        let hidden = profiles.len() - visible;
        let head = row().justify_between().child(title("我的宠物")).child(
            primary(p, "gallery-create", "创建宠物")
                .flex_row_reverse()
                .child(icon("plus", 14., p.button_pair().1))
                .on_click(cx.listener(|this, _, _, cx| this.go("studio", cx))),
        );
        let mut tiles = div()
            .grid()
            .grid_cols(column_count(self.content_width(window)))
            .w_full()
            .gap(px(TILE_GAP))
            .flex_shrink_0();
        for pet in profiles.iter().filter(|pet| pet["hidden"] != true) {
            tiles = tiles.child(self.gallery_tile(pet, cx));
        }
        let mut page = col().gap(px(12.)).child(head).child(tiles);
        if hidden > 0 {
            page = page.child(self.gallery_archive(profiles, hidden, cx));
        }
        page.child(self.gallery_share(window, cx))
            .child(self.gallery_backup(cx))
            .child(self.petdex_entry(cx))
    }

    fn petdex_entry(&self, cx: &Context<Self>) -> Div {
        let p = self.theme;
        card(p).child(
            row()
                .justify_between()
                .gap(px(10.))
                .child(
                    col()
                        .flex_1()
                        .child(heading("Petdex"))
                        .child(hint(p, "在线浏览社区分享的宠物。预览或领养时下载对应图集。")),
                )
                .child(
                    btn(p, "gallery-browse", "浏览宠物")
                        .on_click(cx.listener(|this, _, _, cx| this.browse_petdex(cx))),
                ),
        )
    }

    fn gallery_tile(&self, pet: &Value, cx: &Context<Self>) -> Div {
        let p = self.theme;
        let current = text(&self.state, "id");
        let id = text(pet, "id");
        let selected = id == current;
        let name = text(pet, "name");
        let portrait = if selected && !text(&self.state, "portrait").is_empty() {
            text(&self.state, "portrait")
        } else {
            text(pet, "src")
        };
        let image = self.picture(portrait, 110., 114.);
        let mut controls = row().gap(px(10.)).justify_center().flex_wrap();
        if selected {
            controls = controls.child(
                btn(p, "gallery-edit", "编辑资料")
                    .bg(p.selection)
                    .text_color(p.link)
                    .on_click(cx.listener(|this, _, _, cx| this.go("persona", cx))),
            );
        } else {
            let target = id.to_owned();
            controls = controls.child(
                btn(p, format!("gallery-select-{id}"), "切换")
                    .aria_label(format!("切换到{name}"))
                    .on_click(cx.listener(move |this, _, _, _| {
                        this.gallery.abandon_switch();
                        this.send("gallery.select", json!({"id":target}));
                    })),
            );
            if archivable(id, current) {
                let target = id.to_owned();
                controls = controls.child(
                    quiet(p, format!("gallery-hide-{id}"), "收起")
                        .aria_label(format!("收起{name}"))
                        .on_click(cx.listener(move |this, _, _, _| {
                            if archivable(&target, text(&this.state, "id")) {
                                this.send("gallery.archive", json!({"id":target,"hidden":true}));
                            }
                        })),
                );
            }
        }
        card(p)
            .items_center()
            .gap(px(11.))
            .when(selected, |tile| tile.border_color(p.primary))
            .child(image)
            .child(
                label(name.to_owned())
                    .w_full()
                    .text_center()
                    .font_weight(FontWeight::BOLD)
                    .line_height(px(18.))
                    .line_clamp(2)
                    .overflow_hidden(),
            )
            .child(controls)
    }

    fn gallery_archive(&self, profiles: &[Value], hidden: usize, cx: &Context<Self>) -> Div {
        let p = self.theme;
        let mut view = card(p).child(
            row()
                .justify_between()
                .child(label(format!("已收起的宠物 · {hidden}")))
                .child(
                    quiet(
                        p,
                        "gallery-archived",
                        if self.gallery.archived { "折叠" } else { "展开" },
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.gallery.archived = !this.gallery.archived;
                        cx.notify();
                    })),
                ),
        );
        if self.gallery.archived {
            for pet in profiles.iter().filter(|p| p["hidden"] == true) {
                let id = text(pet, "id").to_owned();
                let name = text(pet, "name");
                view = view.child(sep(p)).child(
                    row().child(label(name.to_owned()).flex_1().truncate()).child(
                        quiet(p, format!("gallery-show-{id}"), "恢复")
                            .aria_label(format!("恢复{name}"))
                            .on_click(cx.listener(move |this, _, _, _| {
                                this.send("gallery.archive", json!({"id":id,"hidden":false}));
                            })),
                    ),
                );
            }
        }
        view
    }

    fn gallery_share(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let format = self.gallery.format;
        let choices = Format::CHOICES
            .iter()
            .map(|(kind, label)| (kind.code().into(), (*label).into()))
            .collect();
        let pick = self.select(
            "gallery.format",
            format.code(),
            choices,
            window,
            cx,
            |this, code, _, cx| {
                if let Some((format, _)) = Format::CHOICES.iter().find(|(kind, _)| kind.code() == code) {
                    this.gallery.format = *format;
                    this.gallery.give = false;
                    cx.notify();
                }
            },
        );
        let actions = row()
            .flex_none()
            .gap(px(10.))
            .child(div().w(px(200.)).flex_none().child(pick))
            .child(
                btn(p, "gallery-export", "导出")
                    .flex_row_reverse()
                    .child(icon("download", 14., p.ink))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let options = this.gallery.export();
                        this.send("gallery.export", options);
                        cx.notify();
                    })),
            );
        let share = row()
            .justify_between()
            .gap(px(10.))
            .child(
                heading(format!("分享{}", text(&self.state, "name")))
                    .flex_1()
                    .truncate(),
            )
            .child(actions);
        card(p)
            .gap(px(12.))
            .child(self.import_card(cx))
            .child(sep(p).bg(p.line))
            .child(share)
            .when(format == Format::Pet, |view| {
                view.child(row().child(
                    habit_check(p, "gallery-give", "同时分享动作习惯", self.gallery.give).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.gallery.give = !this.gallery.give;
                            cx.notify();
                        }),
                    ),
                ))
            })
            .child(hint(p, format.description()))
    }

    fn gallery_backup(&self, cx: &Context<Self>) -> Div {
        let p = self.theme;
        let actions = if self.state["backupBusy"] == true {
            row().child(hint(p, "正在处理备份…"))
        } else {
            row().child(btn(p,"gallery-restore","从备份恢复").on_click(cx.listener(|this,_,_,cx|{
                this.confirm("请只选择自己保存的可信备份。恢复后会新增一只独立宠物，原来的宠物保持不变。继续选择文件？",
                    cx,|this,_,_|this.send("gallery.restore",json!({})));
            }))).child(btn(p,"gallery-backup","备份当前宠物").on_click(cx.listener(|this,_,_,cx|{
                let owner=text(&this.state,"id").to_owned();
                this.confirm("备份包含个人资料、对话、记忆和小游戏。文件未加密，请妥善保管。确定备份？",cx,
                    move|this,_,_|{
                        if this.state["id"]==owner{
                            this.send("gallery.backup",json!({}));
                        }
                    });
            })))
        };
        card(p)
            .gap(px(12.))
            .child(
                row()
                    .justify_between()
                    .gap(px(10.))
                    .child(heading("本机备份"))
                    .child(actions.gap(px(10.)).flex_none()),
            )
            .child(hint(
                p,
                "保留对话、记忆、造型、动作、小伙伴和游戏进度。备份文件未加密，请只恢复自己的备份。",
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sharing_habits_is_a_single_explicit_choice_for_litepet_only() {
        let mut state = State::default();
        assert_eq!(state.export(), json!({"format":"litepet","habits":false}));
        state.take = true;
        assert_eq!(state.export()["habits"], false);
        for (kind, _) in Format::CHOICES {
            state.format = kind;
            state.give = true;
            assert_eq!(state.export()["habits"], kind == Format::Pet);
            assert!(!state.give);
            assert!(state.take);
        }
    }

    #[test]
    fn current_pet_and_bundled_character_stay_available() {
        assert!(!archivable("xiaoke", "other"));
        assert!(!archivable("me", "me"));
        assert!(archivable("friend", "me"));
    }

    fn waiting() -> State {
        State {
            installing: Some(Installing {
                request: "current".into(),
                owner: "me".into(),
                activate: true,
            }),
            ..State::default()
        }
    }

    #[test]
    fn only_the_matching_completion_unlocks_the_install_button() {
        let mut state = waiting();
        let report = json!({"request":"current","owner":"me","ok":true,"activate":"friend"});
        for unrelated in [
            json!("unrelated error"),
            json!({"request":"previous","owner":"me","ok":false}),
            json!({"request":"current","owner":"other","ok":false}),
        ] {
            assert!(state.completion(&unrelated, "me", true).is_none());
            assert!(state.installing.is_some());
        }
        assert_eq!(
            state.completion(&report, "me", true),
            Some(json!({"request":"current","id":"friend"}))
        );
        assert!(state.installing.is_none());
        assert!(state.completion(&report, "me", true).is_none());
        let mut failed = waiting();
        assert!(
            failed
                .completion(&json!({"request":"current","owner":"me","ok":false}), "me", true)
                .is_none()
        );
        assert!(failed.installing.is_none());
    }

    #[test]
    fn leaving_or_switching_pet_revokes_activation_even_after_returning() {
        let report = json!({"request":"current","owner":"me","ok":true,"activate":"friend"});
        let mut left = waiting();
        left.abandon_switch();
        assert!(left.installing.is_some());
        assert!(left.completion(&report, "me", true).is_none());
        assert!(left.installing.is_none());
        assert!(waiting().completion(&report, "me", false).is_none());
        assert!(waiting().completion(&report, "different", true).is_none());
        assert!(
            waiting()
                .completion(
                    &json!({"request":"current","owner":"me","ok":true,"activate":null}),
                    "me",
                    true
                )
                .is_none()
        );
    }
}
