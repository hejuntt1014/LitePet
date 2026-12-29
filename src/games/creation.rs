use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::path::Path;

use crate::provider::{Answer, Service};

use super::{
    Effects, Games, Pet, Runtime, clip, line, now,
    package::{Delivery, Manifest, Slot, custom_id},
    worker::Task,
};

pub(super) struct Request<'a> {
    pub idea: String,
    pub edit: &'a str,
    pub automatic: bool,
}

pub(super) struct Build {
    pub task: Task,
    pub automatic: bool,
    started: i64,
    id: String,
    version: u32,
    source: String,
    idea: String,
    title: String,
}

impl Build {
    pub fn snapshot(&self) -> Value {
        json!({"started":self.started,"id":self.id,"source":self.source,
            "idea":self.idea,"title":self.title,"auto":self.automatic})
    }
}

impl Runtime {
    pub fn suggest(
        &mut self,
        games: &mut Games,
        dir: &Path,
        pet: Pet,
        value: &Value,
        service: impl FnOnce() -> Result<Service>,
    ) -> Result<Effects> {
        if !games.auto_ready() || self.busy() || self.playing() || self.retry.is_some() {
            return Ok(Effects::default());
        }
        let idea = value
            .as_str()
            .map_or_else(|| line(value, "idea", 2000), |s| clip(s, 2000));
        if idea.is_empty() {
            return Ok(Effects::default());
        }
        let edit = value["edit"].as_str().unwrap_or_default();
        if !edit.is_empty() && !games.custom.iter().any(|s| s.game.id == edit) {
            return Ok(Effects::default());
        }
        self.start_build(
            games,
            dir,
            pet,
            Request {
                idea,
                edit,
                automatic: true,
            },
            service,
        )
    }

    pub(super) fn start_build(
        &mut self,
        games: &mut Games,
        dir: &Path,
        pet: Pet,
        req: Request<'_>,
        service: impl FnOnce() -> Result<Service>,
    ) -> Result<Effects> {
        ensure!(self.build.is_none(), "已有游戏正在制作");
        ensure!(self.discarded.len() < 3, "上一批模型请求还在结束中，请稍后再试");
        let source = if req.edit.is_empty() {
            None
        } else {
            Some(games.get(req.edit)?)
        };
        let original = source.map(|game| self.original(game, dir)).transpose()?;
        let slot = games.custom.iter().find(|s| s.game.id == req.edit);
        let (id, version) = if let Some(slot) = slot {
            let current = slot.game.version;
            let last = slot.previous.as_ref().map_or(current, |m| m.version.max(current));
            (slot.game.id.clone(), last.checked_add(1).context("游戏版本已满")?)
        } else {
            (custom_id(), 1)
        };
        let title = match source {
            None => "制作新游戏".into(),
            Some(m) if m.builtin() => format!("以「{}」为原型创作", m.name),
            Some(m) => format!("修改「{}」", m.name),
        };
        let task = Task::build(service()?, pet, &req.idea, original)?;
        let started = now();
        self.build = Some(Build {
            task,
            automatic: req.automatic,
            started,
            id,
            version,
            source: req.edit.to_owned(),
            idea: req.idea,
            title,
        });
        self.retry = None;
        if req.automatic {
            games.last_auto = started;
        }
        Ok(Effects::refresh())
    }

    fn original(&self, game: &Manifest, dir: &Path) -> Result<Value> {
        if game.builtin() {
            // A built-in game is a local asset. An adaptation can use its public
            // rules, never its source, embedded artwork, logs or saved state.
            return Ok(json!({"manifest":game}));
        }
        let html = game.read(dir)?;
        Ok(json!({"manifest":game,"html":html,"errors":self.errors.get(&game.id)}))
    }

    pub(super) fn stop_build(&mut self) -> Effects {
        let Some(job) = self.build.take() else {
            return Effects::default();
        };
        self.discarded.push(job.task);
        self.retry = Some(
            json!({"idea":job.idea,"id":job.source,"message":"已停止制作。已发出的模型请求仍可能计费。"}),
        );
        Effects::refresh()
    }

    pub(super) fn finish_build(&mut self, games: &mut Games, dir: &Path, result: Result<Answer>) -> Effects {
        let Some(job) = self.build.take() else {
            return Effects::default();
        };
        let tokens = result.as_ref().map_or(0, |a| a.tokens);
        let delivery = result
            .and_then(|answer| Delivery::parse(&answer.text, &job.id, job.version))
            .and_then(|delivery| delivery.publish(dir));
        let mut effects = match delivery {
            Ok(game) => {
                self.errors.remove(&game.id);
                let name = game.name.clone();
                let id = game.id.clone();
                if let Some(slot) = games.custom.iter_mut().find(|s| s.game.id == id) {
                    // Retain one known version in case the new page has runtime errors.
                    let previous = std::mem::replace(&mut slot.game, game);
                    if let Some(old) = slot.previous.replace(previous) {
                        let _ = old.remove(dir);
                    }
                } else {
                    games.custom.insert(0, Slot { game, previous: None });
                }
                let mut result = Effects::toast(format!("「{name}」可以玩了"));
                result.note = Some(format!("游戏「{name}」已就绪，编号 {id}。"));
                result.say = self.invite(games, &json!({"id":id,"say":format!("来试试「{name}」吗？")}));
                result
            }
            Err(error) => {
                let message = format!("制作未完成。{error}");
                self.retry = Some(json!({"idea":job.idea,"id":job.source,"message":message}));
                Effects::toast(message)
            }
        };
        effects.tokens = tokens;
        effects
    }

    pub(super) fn manage(
        &mut self,
        games: &mut Games,
        dir: &Path,
        id: &str,
        restore: bool,
    ) -> Result<Effects> {
        ensure!(
            self.session.as_ref().is_none_or(|s| s.game.id != id),
            "请先结束当前游戏"
        );
        ensure!(self.build.as_ref().is_none_or(|b| b.id != id), "请先停止制作");
        let index = games
            .custom
            .iter()
            .position(|s| s.game.id == id)
            .context("请选择自制游戏")?;
        let slot = &mut games.custom[index];
        if restore {
            let previous = slot.previous.as_mut().context("没有其他版本")?;
            previous.read(dir)?;
            std::mem::swap(&mut slot.game, previous);
        } else {
            if let Some(previous) = &slot.previous {
                previous.remove(dir)?;
            }
            slot.game.remove(dir)?;
            games.custom.remove(index);
            games.scores.remove(id);
            if self.invitation.as_ref().is_some_and(|invite| invite.id == id) {
                self.invitation = None;
            }
            if self.retry.as_ref().is_some_and(|r| r["id"] == id) {
                self.retry = None;
            }
        }
        self.errors.remove(id);
        Ok(Effects::toast(if restore {
            "已切换游戏版本"
        } else {
            "已删除游戏和存档"
        }))
    }
}
