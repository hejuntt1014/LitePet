use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};

// A visit ends on navigation, even when the user comes back to the same
// gallery before the worker finishes. The window identity survives neither
// close nor reopen.
#[derive(Debug, PartialEq, Eq)]
struct Origin {
    request: String,
    owner: String,
    visit: (Uuid, u64),
}

impl Origin {
    fn release(&self, active: &mut Option<String>) -> bool {
        active.take_if(|id| *id == self.request).is_some()
    }
    fn current(&self, owner: &str, visit: Option<(Uuid, u64)>) -> bool {
        self.owner == owner && Some(self.visit) == visit
    }
}

pub(super) struct Activation {
    origin: Origin,
    installed: String,
}

impl Activation {
    fn claim(slot: &mut Option<Self>, msg: &Value) -> Option<Self> {
        slot.take_if(|ticket| msg["request"] == ticket.origin.request && msg["id"] == ticket.installed)
    }
}

fn add_to_gallery(vault: &mut Vault, new: packages::Imported) -> Result<String> {
    let id = Uuid::new_v4().to_string();
    vault.install(&id, new.persona, &new.book, new.habits)?;
    Ok(id)
}

fn result_message(request: &str, owner: &str, ok: bool, activate: Option<&str>) -> Value {
    json!({"request":request,"owner":owner,"ok":ok,"activate":activate})
}

impl App {
    fn may_switch(&self) -> Result<()> {
        ensure!(!self.drawing, "请等待当前绘图或小伙伴任务结束");
        ensure!(!self.games.busy(), "请先停止或完成小游戏制作");
        ensure!(!self.games.playing(), "请先结束正在玩的小游戏");
        Ok(())
    }
    fn switch_pet(&mut self, id: &str) -> Result<()> {
        self.may_switch()?;
        self.remember_position();
        self.flush()?;
        self.pet = self.vault.select(id)?;
        self.enter_pet()
    }
    pub(super) fn select(&mut self, id: &str) -> Result<()> {
        self.switch_pet(id)?;
        self.open_page("home")
    }
    fn install(&mut self, new: packages::Imported) -> Result<()> {
        self.may_switch()?;
        let id = add_to_gallery(&mut self.vault, new)?;
        self.select(&id)
    }
    fn gallery_visit(&self) -> Option<(Uuid, u64)> {
        let panel = self.panel.as_ref()?;
        (panel.ready && panel.page == "gallery").then(|| (panel.session(), panel.revision()))
    }
    fn may_activate(&self, origin: &Origin) -> bool {
        origin.current(&self.pet.id, self.gallery_visit())
            && self.panel.as_ref().is_some_and(|panel| !panel.minimized())
            && self.alive
            && self.installing.is_none()
            && self.pending.is_none()
            && !self.backing_up
            && !self.studio.busy()
            && self.may_switch().is_ok()
    }

    fn start_gallery_install(&mut self, msg: &Value, request: &str) -> Result<()> {
        ensure!(
            Uuid::parse_str(request).is_ok_and(|id| id.to_string() == request && !id.is_nil()),
            "宠物导入请求编号无效"
        );
        ensure!(self.installing.is_none(), "正在导入宠物，请稍候");
        self.may_switch()?;
        let origin = Origin {
            request: request.to_owned(),
            owner: self.pet.id.clone(),
            visit: self.gallery_visit().context("请在宠物库中导入宠物")?,
        };
        let job: Box<dyn FnOnce() -> Result<packages::Imported> + Send> = match msg["action"].as_str() {
            Some("gallery.import") => {
                let encoded = msg["src"]
                    .as_str()
                    .and_then(|s| s.split_once(','))
                    .context("请选择导入文件")?
                    .1;
                ensure!(
                    encoded.len() <= packages::MAX_PACKAGE * 4 / 3 + 4,
                    "宠物包不能大于 64 MB"
                );
                let data = STANDARD.decode(encoded).context("文件编码无效")?;
                let name = clip(msg["name"].as_str().unwrap_or("新朋友"), 48);
                let habits = msg["habits"] == true;
                Box::new(move || packages::import(&data, &name, habits))
            }
            Some("gallery.adopt") => {
                let entry = self
                    .catalog
                    .iter()
                    .find(|p| msg["id"] == p.slug)
                    .context("未找到这只宠物")?
                    .clone();
                Box::new(move || entry.adopt())
            }
            _ => bail!("未知的宠物导入方式"),
        };
        self.gallery_activation = None;
        self.installing = Some(origin.request.clone());
        self.work(job, move |app, result| app.finish_gallery_install(origin, result));
        Ok(())
    }

    fn submit_gallery_install(&mut self, msg: &Value) -> Result<()> {
        let request = msg["request"].as_str().unwrap_or_default();
        if self.installing.as_deref() == Some(request) {
            return Ok(());
        }
        let result = self.start_gallery_install(msg, request);
        if result.is_err() {
            self.send(
                "gallery.result",
                result_message(request, &self.pet.id, false, None),
            );
        }
        result
    }

    fn finish_gallery_install(&mut self, origin: Origin, result: Result<packages::Imported>) -> Result<()> {
        if !origin.release(&mut self.installing) {
            return Ok(());
        }
        self.changed = true;
        let installed = result.and_then(|new| add_to_gallery(&mut self.vault, new));
        let in_visit = origin.current(&self.pet.id, self.gallery_visit());
        let activate = installed.as_deref().ok().filter(|_| self.may_activate(&origin));
        if self
            .panel
            .as_ref()
            .is_some_and(|panel| panel.session() == origin.visit.0)
            && self.pet.id == origin.owner
        {
            self.send(
                "gallery.result",
                result_message(&origin.request, &origin.owner, installed.is_ok(), activate),
            );
        }
        if let Some(id) = activate {
            self.gallery_activation = Some(Activation {
                origin,
                installed: id.to_owned(),
            });
        }
        // A late failure must not address another window or interrupt a chat.
        if in_visit {
            installed?;
        }
        Ok(())
    }

    // The worker queue is drained before the control's input queue. Waiting
    // for a correlated acknowledgment gives earlier close/page commands
    // priority without presenting another confirmation to the user.
    fn activate_gallery_install(&mut self, msg: &Value) -> Result<()> {
        let Some(ticket) = Activation::claim(&mut self.gallery_activation, msg) else {
            return Ok(());
        };
        if !self.may_activate(&ticket.origin)
            || !self
                .vault
                .gallery
                .iter()
                .any(|p| p["id"] == ticket.installed && p["hidden"] != true)
        {
            return Ok(());
        }
        self.switch_pet(&ticket.installed)?;
        if let Some(panel) = self.panel.as_mut() {
            panel.set_page("home");
        }
        Ok(())
    }
    pub(super) fn gallery(&mut self, msg: &Value) -> Result<()> {
        let id = msg["id"].as_str().unwrap_or_default();
        let action = msg["action"].as_str().unwrap_or_default();
        let habits = msg["habits"] == true;
        match action {
            "gallery.select" => self.select(id)?,
            "gallery.archive" => self.vault.archive(id, msg["hidden"] == true)?,
            "gallery.backup" => {
                self.may_switch()?;
                ensure!(!self.backing_up, "正在备份宠物");
                self.flush()?;
                let dir = self.pet.dir.clone();
                let name = self.pet.soul.persona.name.clone();
                self.backing_up = true;
                self.work(
                    move || crate::backup::backup(&dir),
                    move |app, result| {
                        app.backing_up = false;
                        app.changed = true;
                        let bytes = result?;
                        let owner = app.panel.as_ref().map_or(app.desktop.main.hwnd, Control::hwnd);
                        if native::save_as(owner, &name, "litebackup", &bytes)? {
                            app.toast("本机备份已保存");
                        }
                        Ok(())
                    },
                );
            }
            "gallery.restore" => {
                ensure!(!self.backing_up, "正在备份或恢复宠物，请稍候。");
                let owner = self.panel.as_ref().context("需要打开宠物设置")?.hwnd();
                let Some(path) = native::choose_backup(owner)? else {
                    return Ok(());
                };
                let id = Uuid::new_v4().to_string();
                let home = self.vault.home.clone();
                self.backing_up = true;
                self.work(
                    move || {
                        use std::io::Read;
                        let mut data = Vec::new();
                        std::fs::File::open(path)?
                            .take(crate::backup::MAX_BACKUP as u64 + 1)
                            .read_to_end(&mut data)?;
                        ensure!(data.len() <= crate::backup::MAX_BACKUP, "备份超出大小限制");
                        crate::backup::restore(&home, &id, &data)?;
                        Pet::open(&home, &id)
                    },
                    |app, result| {
                        app.backing_up = false;
                        app.changed = true;
                        app.vault.card(&result?)?;
                        app.toast("已恢复成一只独立宠物，小伙伴绘图和桌面感知已暂停。");
                        Ok(())
                    },
                );
            }
            "gallery.export" => {
                let s = &self.pet.soul;
                let (extension, bytes) = match msg["format"].as_str().unwrap_or_default() {
                    "png" => ("png", packages::sheet(&self.pet.book, false)?),
                    "webp" => ("webp", packages::sheet(&self.pet.book, true)?),
                    "hermes" => ("zip", packages::hermes(&s.persona, &self.pet.book)?),
                    _ => (
                        "litepet",
                        packages::export(&s.persona, &self.pet.book, habits.then_some(s.rules.as_slice()))?,
                    ),
                };
                if let Some(panel) = &self.panel
                    && native::save_as(panel.hwnd(), &s.persona.name, extension, &bytes)?
                {
                    self.toast("宠物已导出");
                }
            }
            "gallery.import" | "gallery.adopt" => self.submit_gallery_install(msg)?,
            "gallery.activate" => self.activate_gallery_install(msg)?,
            "gallery.catalog" => {
                if self.catalog_busy {
                    return Ok(());
                }
                if self.catalog.is_empty() {
                    self.catalog_busy = true;
                    self.work(packages::catalog, |app, result| {
                        app.catalog_busy = false;
                        app.changed = true;
                        if result.is_err() {
                            app.send("gallery.catalogFailed", Value::Null);
                        }
                        app.catalog = result?;
                        app.send("catalog", json!(app.catalog));
                        Ok(())
                    });
                } else {
                    self.send("catalog", json!(self.catalog));
                }
            }
            "gallery.preview" => {
                let Some(entry) = self.catalog.iter().find(|e| e.slug == id).cloned() else {
                    self.send("petdex", json!({"id":id}));
                    bail!("未找到这只宠物")
                };
                let slug = entry.slug.clone();
                self.work(
                    move || entry.thumbnail(),
                    move |app, result| {
                        app.send("petdex", json!({"src":result.as_ref().ok(),"id":slug}));
                        result.map(|_| ())
                    },
                );
            }
            _ => bail!("未知宠物操作"),
        }
        self.changed = true;
        Ok(())
    }
    pub(super) fn studio_action(&mut self, msg: &Value) -> Result<()> {
        let result = self.apply_studio_action(msg);
        if let Some(request) = msg["request"].as_u64() {
            let (id, revision) = self.studio.editor();
            self.send(
                "studio.result",
                json!({"request":request,"ok":result.is_ok(),"id":id,"revision":revision}),
            );
        }
        result
    }
    fn apply_studio_action(&mut self, msg: &Value) -> Result<()> {
        let paid = crate::studio::paid_calls(msg) > 0;
        if paid {
            ensure!(!self.drawing, "请等待当前绘图完成");
        }
        let service = if paid {
            Some(self.vault.prefs.service(Purpose::Image)?)
        } else {
            None
        };
        let adopt = self.studio.action(msg, service)?;
        if msg["action"] == "studio.autosave" {
            return Ok(());
        }
        self.changed = true;
        if let Some(new) = adopt {
            self.may_switch()?;
            if let Some(id) = new.outfit_for {
                ensure!(id == self.pet.id, "请切换到这套造型所属的宠物，再试一次。");
                let label = &new.persona.name;
                let e = &mut self.pet.soul.evolution;
                ensure!(
                    !e.has_outfit(label) || msg["replaceOutfit"] == true,
                    "同名造型已存在，请改名或确认替换"
                );
                e.install_outfit(&self.pet.dir, label, &new.book, &new.reference, &self.pet.base)?;
                self.stop_play();
                self.refresh_book()?;
                self.flush()?;
                self.open_page("evolution")?;
            } else {
                self.install(packages::Imported {
                    book: new.book,
                    persona: new.persona,
                    habits: vec![],
                })?;
            }
            self.studio.finish()?;
            self.emote("wave", 2300);
        }
        Ok(())
    }
    pub(super) fn evolve(&mut self, msg: &Value) -> Result<()> {
        if matches!(msg["action"].as_str(), Some("evo.draw" | "evo.alpha")) {
            ensure!(!self.drawing && !self.studio.busy(), "已有绘图任务进行中");
        }
        let effect = self.pet.soul.evolution.handle(msg, &self.pet.book)?;
        self.changed();
        use evolution::Effect;
        match effect {
            Effect::Refresh => {
                self.stop_play();
                self.refresh_book()?;
                self.flush()?;
            }
            Effect::Play(id) => self.play(&id, true)?,
            Effect::Outfit { label, prompt } => {
                let png = art::png(&self.pet.book.first())?;
                let name = &self.pet.soul.persona.name;
                if label.is_empty() && prompt.is_empty() {
                    self.studio.outfit(&self.pet.id, name, &png)?;
                } else {
                    self.studio
                        .outfit_idea(&self.pet.id, name, &png, &label, &prompt)?;
                }
                self.open_page("studio")?;
            }
            Effect::Draw(task) => self.draw_move(task, false)?,
            Effect::None => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod gallery_tests {
    use super::*;

    fn origin() -> Origin {
        Origin {
            owner: "xiaoke".into(),
            request: Uuid::new_v4().to_string(),
            visit: (Uuid::new_v4(), 7),
        }
    }

    #[test]
    fn stale_workers_cannot_release_another_job_or_replay_an_activation() {
        let pending = origin();
        let mut active = Some(pending.request.clone());
        assert!(!origin().release(&mut active));
        assert!(pending.release(&mut active));
        assert!(!pending.release(&mut active));
        let id = Uuid::new_v4().to_string();
        let message = json!({"request":pending.request,"id":id});
        let mut ticket = Some(Activation {
            origin: pending,
            installed: id.clone(),
        });
        assert!(Activation::claim(&mut ticket, &json!({"request":"old","id":id})).is_none());
        assert!(
            Activation::claim(&mut ticket, &json!({"request":message["request"],"id":"other"})).is_none()
        );
        assert!(Activation::claim(&mut ticket, &message).is_some());
        assert!(Activation::claim(&mut ticket, &message).is_none());
    }

    #[test]
    fn late_install_is_independent_of_the_active_pet_and_control_window() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let (mut vault, owner) = Vault::open(temp.path().to_owned())?;
        owner.log("memory", "别忘了这杯茶")?;
        let job = origin();
        assert!(job.current(&owner.id, Some(job.visit)));
        assert!(!job.current(&owner.id, None));
        assert!(!job.current("other", Some(job.visit)));
        assert!(!job.current(&owner.id, Some((Uuid::new_v4(), job.visit.1))));
        assert!(!job.current(&owner.id, Some((job.visit.0, job.visit.1 + 2))));
        let raw = art::png(&owner.book.first())?;
        let incoming = packages::import(&raw, "新朋友", false)?;
        let installed = add_to_gallery(&mut vault, incoming)?;
        assert_eq!(vault.prefs.current, owner.id);
        assert!(
            vault
                .gallery
                .iter()
                .any(|p| p["id"] == installed && p["name"] == "新朋友")
        );
        let friend = Pet::open(temp.path(), &installed)?;
        assert!(friend.records("memory", 1)?.is_empty());
        drop((vault, owner, friend));
        let (_, active) = Vault::open(temp.path().to_owned())?;
        assert_eq!(active.id, "xiaoke");
        assert_eq!(active.records("memory", 1)?[0]["text"], "别忘了这杯茶");
        Ok(())
    }
}
