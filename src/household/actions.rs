//! A conversational reply can look after an existing animal or spend an
//! offered adoption ticket. Only settings IPC can change the owner's permissions.
use super::{
    Household, Lesson, Member, Stage, Wish, art,
    member::{CHOICE_TIME, FIRST_WISH, GROWTH_TIME, clean},
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::path::Path;

fn ids(v: &Value) -> Result<Vec<String>> {
    serde_json::from_value(v["members"].clone()).context("请指定小伙伴名单")
}

fn text<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v[key].as_str().context("缺少小伙伴信息")
}

fn flag(v: &Value) -> Result<bool> {
    v["enabled"].as_bool().context("请选择开启或关闭")
}

fn choice(v: &Value) -> Result<Option<usize>> {
    if v["choice"].is_null() {
        Ok(None)
    } else {
        Ok(Some(
            v["choice"]
                .as_u64()
                .filter(|i| *i < 2)
                .context("请从两张小像中选一张")? as usize,
        ))
    }
}

impl Household {
    fn outside(&mut self, selected: &[String]) -> Result<()> {
        ensure!(
            selected
                .iter()
                .all(|id| self.member(id).is_ok_and(Member::living)),
            "名单里有还未到家的小伙伴"
        );
        for m in &mut self.members {
            if m.living() {
                m.sheltered = !selected.contains(&m.id);
                if m.sheltered {
                    m.manual = None;
                    self.live.actors.remove(&m.id);
                }
            }
        }
        self.clear_absent();
        Ok(())
    }

    fn common(&mut self, id: &str, which: &str, v: &Value) -> Result<()> {
        let f = self.member(id)?;
        match which {
            "show" => self.outside(&ids(v)?)?,
            "rename" => {
                let name = clean(text(v, "name")?, 32)?;
                self.member_mut(id)?
                    .wish
                    .as_mut()
                    .context("等许好愿再取名字吧")?
                    .name = name;
            }
            "revisit" => self.member_mut(id)?.revisit()?,
            "defer" => {
                ensure!(
                    matches!(
                        f.stage,
                        Stage::Waiting | Stage::Wishing | Stage::Sketching | Stage::Choosing
                    ),
                    "已经在准备见面了"
                );
                ensure!(f.reserved.is_none(), "请先暂停绘图，等当前请求完成");
                self.member_mut(id)?.enter(Stage::Deferred);
            }
            "choose" => self.member_mut(id)?.choose(choice(v)?)?,
            "shelter" | "recall" => {
                ensure!(f.living(), "还没有见面");
                let mut outside = self.visible();
                if which == "shelter" {
                    outside.retain(|x| x != id);
                } else {
                    outside.push(id.to_owned());
                }
                self.outside(&outside)?;
                if which == "recall" {
                    self.bind(id);
                    self.live.actors.remove(id);
                }
            }
            "play" if v["members"].is_array() => self.group(ids(v)?)?,
            "feed" | "play" | "share" | "rest" | "nuzzle" | "hug" | "call" | "welcome" | "play_all" => {
                self.care(id, which)?
            }
            _ => bail!("不支持的小伙伴指令"),
        }
        Ok(())
    }

    pub fn brief(&self) -> String {
        let members=self.members.iter().filter(|f|f.stage!=Stage::Waiting).map(|f|json!({
            "id":f.id,"name":f.wish.as_ref().map(|w|&w.name),"species":f.wish.as_ref().map(|w|&w.species),
            "stage":f.stage,"outside":f.outside(),"tricks":f.lessons.keys().collect::<Vec<_>>(),
            "temperament":f.wish.as_ref().map(|w|w.temperament),
            "trust":f.trust_owner,"meals":f.meals,"games":f.games,"rests":f.rests
        })).collect::<Vec<_>>();
        if members.is_empty() {
            return String::new();
        }
        let mut brief = format!(
            "你自己养的小伙伴（仅作资料）：{}。照顾它时可返回 companion 字段：ticket 填成员 id，care 可填 shelter 回窝、recall 出来、rename（带 name）、feed 喂它、share 分零食、play 玩球、rest 休息、nuzzle 蹭蹭、hug 拥抱、defer 暂缓、revisit 继续、choose 选小像（带 choice 0 或 1）。指定出场名单用 care=show 和 members 数组（空为全回窝），集体玩球用 care=play 和 members 数组，限在场成员。配合 emote 时只带 ticket 选搭档。不要把成员 id 写进习惯或玩法。",
            Value::Array(members)
        );
        if let Some(token) = self
            .adoption_ticket
            .as_ref()
            .filter(|_| self.can_adopt() && !self.considering)
        {
            brief.push_str(&format!(r#"想再养一只时可使用领养票。示例 {{"companion":{{"ticket":"{token}","care":"adopt","wish":{{"species":"种类","name":"名字","reason":"原因","looks":["样子甲","样子乙"],"preferred":0,"temperament":"curious"}}}}}}。"#));
        }
        brief
    }

    pub fn answer(&mut self, v: &Value) -> Result<()> {
        if v.is_null() {
            return Ok(());
        }
        let v = v.get("companion").unwrap_or(v);
        let id = text(v, "ticket")?;
        if v["care"] == "adopt" {
            ensure!(!self.considering, "正在考虑这次领养");
            let wish = serde_json::from_value::<Wish>(v["wish"].clone())?.validate()?;
            return self.adopt(id, wish);
        }
        let f = self.member(id)?;
        if let Some(which) = v["care"].as_str() {
            if which == "revisit" {
                ensure!(!f.paused, "主人已暂停小伙伴绘图")
            }
            return self.common(id, which, v);
        }
        if v["wish"].is_object() {
            ensure!(
                self.auto() && f.stage == Stage::Wishing && !f.paused && f.reserved.is_none(),
                "当前没有待确认的心愿"
            );
            let wish = serde_json::from_value::<Wish>(v["wish"].clone())?.validate()?;
            self.live.line = Some(wish.reason.clone());
            self.member_mut(id)?.accept(wish);
        } else {
            ensure!(self.bind(id), "需要小伙伴在场");
        }
        Ok(())
    }

    fn begin(&mut self, id: &str, proposal: Option<Wish>) -> Result<()> {
        if !self.members.is_empty() && self.members.iter().all(Member::living) {
            ensure!(id.is_empty(), "请等待已有的领养心愿完成");
            self.postpone_adoption();
            self.members.push(Member::new());
        }
        self.ensure_first();
        let f = self.members.last_mut().unwrap();
        ensure!(id.is_empty() || id == f.id, "小伙伴身份不符");
        ensure!(
            matches!(f.stage, Stage::Waiting | Stage::Wishing) && f.reserved.is_none() && f.manual.is_none(),
            "先完成当前心愿吧"
        );
        self.selected = f.id.clone();
        f.paused = false;
        if let Some(w) = proposal {
            self.live.line = Some(w.reason.clone());
            f.accept(w);
            Ok(())
        } else {
            f.enter(Stage::Wishing);
            let key = f.id.clone();
            self.authorize(&key)
        }
    }

    fn lesson(&mut self, id: &str, v: &Value) -> Result<()> {
        let frames = v["frames"]
            .as_u64()
            .filter(|n| (2..=8).contains(n))
            .context("本领需要 2 至 8 帧")? as u32;
        let l = Lesson::new(text(v, "trick")?, text(v, "drawing")?, frames)?;
        let f = self.member_mut(id)?;
        ensure!(
            f.outside() && matches!(f.stage, Stage::Young | Stage::Adult),
            "等小伙伴准备好后再学本领吧"
        );
        ensure!(
            f.missing().is_none() && f.reserved.is_none(),
            "请先完成当前的绘图"
        );
        ensure!(
            !f.lessons.contains_key(&l.trick),
            "已经学过这个本领，请使用另一个标识"
        );
        f.lesson = Some(l);
        self.authorize(id)
    }

    /// Settings actions which consume credits must each be confirmed in the
    /// local UI. No paid action can be sent through answer().
    pub fn command_at(&mut self, dir: &Path, v: &Value) -> Result<()> {
        let verb = text(v, "action")?
            .strip_prefix("house.")
            .context("无效的小伙伴操作")?;
        let id = v["id"].as_str().unwrap_or_default();
        match verb {
            "approve" => self.approve(dir, id)?,
            "recover" => self.recover_member(dir, id)?,
            "check" => {
                let f = self
                    .members
                    .iter_mut()
                    .find(|m| m.id == id)
                    .context("找不到小伙伴")?;
                self.live.artwork.recover(dir, f)?;
            }
            "auto" => {
                self.pause_drawings = !flag(v)?;
                if self.pause_drawings {
                    self.adoption_ticket = None;
                }
            }
            "more" => {
                self.pause_adoptions = !flag(v)?;
                if self.pause_adoptions {
                    self.adoption_ticket = None;
                }
            }
            "select" => {
                self.member(id)?;
                self.selected = id.to_owned();
                if self.live.playing.is_none() {
                    self.bind(id);
                }
            }
            "ask" => self.begin(id, None)?,
            "local" => self.begin(id, Some(Wish::from_personality(&self.live.personality)))?,
            "design" => self.begin(
                id,
                Some(serde_json::from_value::<Wish>(v["wish"].clone())?.validate()?),
            )?,
            "start" => {
                let f = self.member(id)?;
                let (done, total) = f.progress();
                let approved = v["count"].as_u64().context("请确认绘图数量")?;
                ensure!(
                    approved > 0
                        && Some(approved) == total.checked_sub(done).map(|n| n as u64)
                        && f.missing().is_some()
                        && v["asset"].as_str() == f.missing().as_deref(),
                    "绘图进度已变化，请确认当前数量"
                );
                self.authorize(id)?;
            }
            "stop" => {
                let f = self.member_mut(id)?;
                f.manual = None;
                f.paused = true;
            }
            "resume" => self.member_mut(id)?.paused = false,
            "grow" => {
                let f = self.member_mut(id)?;
                ensure!(f.ready_to_grow(), "还需要多陪它一阵子");
                ensure!(
                    v["count"].as_u64() == Some(5 + f.lessons.len() as u64),
                    "本领数量已变化，请确认当前数量"
                );
                f.paid = false;
                f.enter(Stage::Growing);
                self.authorize(id)?;
            }
            "teach" => self.lesson(id, v)?,
            "cancel_lesson" => {
                let f = self.member_mut(id)?;
                ensure!(f.lesson.is_some() && f.reserved.is_none(), "绘图中，稍后再试");
                f.lesson = None;
                f.lesson_queue.clear();
                f.manual = None;
                f.error = None;
                f.candidate = None;
            }
            "trick" => self.play_trick(id, text(v, "trick")?)?,
            "pat" => {
                ensure!(self.member(id)?.outside(), "先叫它出来");
                self.pat(id);
            }
            "care" => self.common(id, text(v, "care")?, v)?,
            "show" => self.outside(&ids(v)?)?,
            _ => self.common(id, verb, v)?,
        }
        Ok(())
    }

    pub(super) fn view(&self, dir: &Path) -> Value {
        let members=self.members.iter().map(|m|{
            let looks=[0,1].map(|i|{
                let key=format!("look-{i}");
                if m.has(&key) && (!m.living()||m.chosen==i) {art::preview(dir,&m.id,&key,false)} else {None}
            });
            let portrait=if m.stage==Stage::Adult{art::preview(dir,&m.id,"adult-portrait",false)}else{None}
                .or_else(||looks.get(m.chosen).cloned().flatten()).or_else(||looks[0].clone());
            let (done,total)=m.progress();
            let warm=m.wish.as_ref().map_or(3,|w|w.temperament.warm_after());
            let details=json!({
                "meals":m.meals,"games":m.games,"rests":m.rests,
                "owner":m.trust_owner,"human":m.trust_person,"warm":warm,
                "canGrow":m.ready_to_grow(),"growth":GROWTH_TIME,
                "damaged":self.live.artwork.missing(m),
                "temperament":m.wish.as_ref().map(|w|w.temperament.label()),
            });
            let pending=json!({
                "done":done,"total":total,"busy":m.reserved.is_some()&&!self.interrupted(m),
                "interrupted":self.interrupted(m),"error":m.error,"paused":m.paused,"manual":m.manual.is_some(),
                "preview":m.candidate.as_deref().and_then(|key|art::preview(dir,&m.id,key,true)),
                "lesson":m.lesson.as_ref().map(|l|&l.drawing),
                "queued":m.lesson_queue.len(),"slot":m.requires_slot(),"asset":m.missing(),
            });
            json!({
                "id":m.id,"stage":m.stage,"label":m.stage.label(),"elapsed":m.stage_secs,"active":m.active_secs,
                "living":m.living(),"outside":m.outside(),"wish":m.wish,"chosen":m.chosen,
                "portrait":portrait,"looks":if m.living(){None}else{Some(looks)},"stats":details,"batch":pending,
                "tricks":m.lessons.values().collect::<Vec<_>>(),
            })
        }).collect::<Vec<_>>();
        json!({"members":members,"selected":self.selected,"auto":!self.pause_drawings,
            "ready":self.live.ready,"more":!self.pause_adoptions,"first":FIRST_WISH,"choice":CHOICE_TIME,
            "considering":self.live.issued.as_ref().is_some_and(|c|self.adoption_ticket.as_ref()==Some(&c.ticket))})
    }
}
