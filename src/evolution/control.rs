use super::{
    BTreeSet, Effect, Evolution, LESSONS, Learned, ORIGINAL, ORIGINAL_LABEL, Origin, OutfitIdea, Pose,
    Suggestion, fresh, poses, slot,
};
use anyhow::{Context, Result, bail, ensure};
use litepet_core::art::{self, Book};
use serde_json::{Value, json};

fn field<'a>(v: &'a Value, name: &str) -> &'a str {
    v[name].as_str().unwrap_or("").trim()
}

impl Evolution {
    fn wear(&mut self, id: &str) -> Result<bool> {
        let id = if id.is_empty()
            || matches!(
                id.to_lowercase().as_str(),
                "默认" | "原来" | "原样" | "original" | "default" | ORIGINAL_LABEL
            ) {
            ORIGINAL.to_owned()
        } else {
            self.looks
                .iter()
                .find(|l| l.id == id || l.label == id)
                .context("找不到这套造型")?
                .id
                .clone()
        };
        let changed = self.active != id;
        self.active = id;
        Ok(changed)
    }

    fn manual(&mut self, msg: &Value, id: &str, book: &Book) -> Result<Effect> {
        let pose = if id.is_empty() {
            Pose::custom(&format!("pose_{}", &fresh()[..12]), msg)?
        } else if let Some(mut pose) = self.pose(id) {
            ensure!(id != art::LOOK, "请在画室绘制完整的环顾动作");
            if let Some(previous) = self
                .suggestions
                .iter()
                .find(|s| s.pose.id == id && s.look == self.active)
            {
                pose = previous.pose.clone();
            }
            pose.edit(msg)?;
            if let Some(&(_, _, frames)) = art::ATLAS.iter().find(|p| p.0 == id) {
                pose.frames = frames;
                pose.motion = None;
                pose.needs_companion = false;
            }
            pose
        } else {
            Pose::custom(id, msg)?
        };
        let job = Suggestion {
            look: self.active.clone(),
            pose,
            origin: Origin::Manual,
        };
        Ok(Effect::Draw(self.start(job, book, false)?))
    }

    fn shift(&mut self, id: &str, delta: i64, book: &Book) -> Result<()> {
        let mut order = self.order(book);
        let at = order.iter().position(|s| s == id).context("找不到这个动作")?;
        ensure!(matches!(delta, -1 | 1), "调整方向无效");
        let to = (at as i64 + delta).clamp(0, order.len() as i64 - 1) as usize;
        order.swap(at, to);
        let mut previous = std::mem::take(&mut self.preferences);
        previous.retain(|p| !order.contains(p));
        order.extend(previous);
        self.preferences = order;
        Ok(())
    }

    fn idle_action(&self, id: &str) -> Result<()> {
        ensure!(
            self.runtime.running.as_ref().is_none_or(|r| r.job.pose.id != id),
            "这个动作正在绘制"
        );
        Ok(())
    }

    fn edit(&mut self, id: &str, msg: &Value, book: &Book) -> Result<()> {
        self.idle_action(id)?;
        ensure!(
            book.0.contains_key(id) && id != art::LOOK && !art::ATLAS.iter().any(|p| p.0 == id),
            "无法修改这个基础动作"
        );
        let mut pose = self.pose(id).context("找不到这个动作")?;
        pose.edit(msg)?;
        if let Some(learned) = self.learned.iter_mut().find(|l| l.pose.id == id) {
            learned.pose = pose
        } else {
            self.learned.push(Learned {
                pose,
                variants: Default::default(),
            })
        }
        Ok(())
    }

    fn forget(&mut self, id: &str, all: bool) -> Result<()> {
        self.idle_action(id)?;
        let index = self
            .learned
            .iter()
            .position(|l| l.pose.id == id)
            .context("找不到这个动作")?;
        if all {
            let learned = self.learned.remove(index);
            let removed_looks = learned.variants.keys().cloned().collect::<Vec<_>>();
            self.runtime
                .garbage
                .extend(learned.variants.into_values().map(|s| s.blob));
            self.attempts
                .retain(|key, _| key.split_once('/').is_none_or(|p| p.1 != id));
            // An action supplied with the original look may be shared with
            // others. Respect the owner's removal of those extra copies.
            if self.runtime.native.contains_key(id) {
                for look in removed_looks {
                    self.attempts.insert(
                        slot(&look, id),
                        super::Attempts {
                            stopped: true,
                            ..Default::default()
                        },
                    );
                }
            }
            self.suggestions.retain(|s| s.pose.id != id);
            self.preferences.retain(|p| p != id);
        } else {
            ensure!(self.native(&self.active, id).is_some(), "这套造型没有原始动作");
            let removed = self.learned[index]
                .variants
                .remove(&self.active)
                .context("这个动作没有重画过")?;
            self.runtime.garbage.push(removed.blob);
            self.attempts.remove(&slot(&self.active, id));
            self.suggestions
                .retain(|s| s.pose.id != id || s.look != self.active);
        }
        if self
            .runtime
            .opaque
            .as_ref()
            .is_some_and(|o| o.job.pose.id == id && (all || o.job.look == self.active))
        {
            self.runtime.opaque = None;
        }
        Ok(())
    }

    pub fn handle(&mut self, msg: &Value, book: &Book) -> Result<Effect> {
        if let Some(look) = msg.get("look") {
            ensure!(look == &self.active, "造型已切换，请再选择一次");
        }
        let id = field(msg, "id");
        match field(msg, "action") {
            "evo.wear" => {
                self.wear(id)?;
                Ok(Effect::Refresh)
            }
            "evo.remove" => {
                self.remove(id)?;
                Ok(Effect::Refresh)
            }
            "evo.rename" => {
                let label = Self::outfit_name(field(msg, "label"))?;
                ensure!(
                    !self.looks.iter().any(|l| l.label == label && l.id != id),
                    "衣柜里已经有同名造型"
                );
                self.looks
                    .iter_mut()
                    .find(|l| l.id == id)
                    .context("找不到这套造型")?
                    .label = label;
                Ok(Effect::None)
            }
            "evo.outfit" => {
                let (label, prompt) = if msg["idea"] == true {
                    let idea = self.idea.as_ref().context("没有待确认的换装请求")?;
                    (idea.label.clone(), idea.prompt.clone())
                } else if msg["redraw"] == true {
                    let look = self.look(&self.active).context("请先换上需要重画的造型")?;
                    (
                        look.label.clone(),
                        format!("重绘一套「{}」，保留当前服装的主要特点。", look.label),
                    )
                } else {
                    (String::new(), String::new())
                };
                Ok(Effect::Outfit { label, prompt })
            }
            "evo.dismissOutfit" => {
                self.idea = None;
                Ok(Effect::None)
            }
            "evo.shift" => {
                self.shift(id, msg["delta"].as_i64().unwrap_or_default(), book)?;
                Ok(Effect::None)
            }
            "evo.play" => {
                ensure!(book.0.contains_key(id), "这个动作还需要补画");
                Ok(Effect::Play(id.to_owned()))
            }
            "evo.draw" => self.manual(msg, id, book),
            "evo.edit" => {
                self.edit(id, msg, book)?;
                Ok(Effect::Refresh)
            }
            "evo.reset" | "evo.forget" => {
                self.forget(id, msg["action"] == "evo.forget")?;
                Ok(Effect::Refresh)
            }
            "evo.dismiss" => {
                self.idle_action(id)?;
                self.suggestions
                    .retain(|s| s.pose.id != id || s.look != self.active);
                self.attempts.insert(
                    slot(&self.active, id),
                    super::Attempts {
                        stopped: true,
                        ..Default::default()
                    },
                );
                if self
                    .runtime
                    .opaque
                    .as_ref()
                    .is_some_and(|c| c.job.look == self.active && c.job.pose.id == id)
                {
                    self.runtime.opaque = None;
                }
                self.runtime.error.clear();
                Ok(Effect::None)
            }
            "evo.discardAlpha" => {
                self.runtime.opaque = None;
                self.runtime.error.clear();
                Ok(Effect::None)
            }
            "evo.alpha" => {
                let mut job = self
                    .runtime
                    .opaque
                    .as_ref()
                    .filter(|o| o.job.pose.id == id)
                    .context("没有可抠图的动作原图")?
                    .job
                    .clone();
                job.origin = Origin::Manual;
                Ok(Effect::Draw(self.start(job, book, true)?))
            }
            _ => bail!("未知的动作或换装请求"),
        }
    }

    fn suggestion(&self, proposal: &Value) -> Option<Pose> {
        let id = proposal
            .as_str()
            .or_else(|| proposal["id"].as_str())
            .or_else(|| proposal["name"].as_str())?
            .trim();
        if id == art::LOOK
            || self.drawn(&self.active, id)
            || self.attempts.contains_key(&slot(&self.active, id))
        {
            return None;
        }
        // Learned IDs keep their semantics on every look. A model can propose
        // a new gesture but cannot replace a drawing or override its metadata.
        self.pose(id).or_else(|| Pose::custom(id, proposal).ok())
    }

    /// No model-generated paths, image strings, costs or success claims
    /// are consumed here. An outfit always opens as a proposal in the UI.
    pub fn observe(&mut self, reply: &Value, level: usize, book: &Book) -> bool {
        let wanted = field(reply, "wear");
        let changed = !wanted.is_empty() && self.wear(wanted).unwrap_or(false);
        let outfit = &reply["outfit"];
        if let (Ok(label), Ok(prompt)) = (
            Self::outfit_name(field(outfit, "label")),
            poses::description(field(outfit, "prompt")),
        ) {
            self.idea = Some(OutfitIdea { label, prompt })
        }
        let raw = reply
            .get("teach")
            .or_else(|| reply.get("learn"))
            .unwrap_or(&reply["learned"]);
        let mut proposed = false;
        for proposal in raw
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_else(|| std::slice::from_ref(raw))
            .iter()
            .take(3)
        {
            if let Some(pose) = self.suggestion(proposal)
                && (changed || !book.0.contains_key(&pose.id))
            {
                proposed |= self.suggest(pose, Origin::Brain);
            }
        }
        if proposed {
            self.suggestions
                .retain(|s| s.origin != Origin::Level || s.look != self.active);
        }
        if level > self.level {
            self.level = level;
            if !proposed
                && let Some(pose) = LESSONS.iter().filter(|p| !poses::paired(p.0)).find_map(|p| {
                    self.suggestion(&Value::String(p.0.into()))
                        .filter(|p| !self.suggestions.iter().any(|s| s.pose.id == p.id))
                })
            {
                self.suggest(pose, Origin::Level);
            }
        }
        changed
    }

    pub fn brief(&self) -> String {
        let snapshots = json!({
            "当前造型":self.look_name(), "衣柜":self.looks.iter().map(|l|&l.label).collect::<Vec<_>>(),
            "跨造型动作":self.transferable(), "可学姿势":LESSONS.iter().filter(|p|!self.drawn(&self.active,p.0)).map(|p|[p.0,p.1]).collect::<Vec<_>>(),
        });
        let milestone = if self.suggestions.iter().any(|s| {
            s.origin == Origin::Level
                && s.look == self.active
                && !self.attempts.contains_key(&slot(&s.look, &s.pose.id))
        }) {
            "好感刚刚升级，可以挑一个符合自己性格的新动作作为纪念。"
        } else {
            ""
        };
        format!(
            r#"
{snapshots}
{milestone}主人想学新动作时可用 teach 提议，例如 {{"teach":{{"id":"bow","label":"鞠躬","prompt":"低头弯腰鞠躬再直起身","frames":4}}}}。动作代号用小写英文、数字和下划线，2 至 8 帧。可选 needs_companion:true 和 motion:{{"kind":"along_surface","stride_per_cycle":0.45,"surfaces":["ground","window_top"]}}。可学姿势直接填 teach:"sit"。只提出需要的动作，只有可用动作才能表演，等待确认后再说学会。已有造型用 wear 填造型名或“默认”。主人想换新衣服时填 outfit:{{"label":"夏装","prompt":"浅蓝色短袖和草帽"}} 交给主人在画室确认。"#
        )
    }

    fn item(&self, mut pose: Pose, book: &Book, kind: &str) -> Value {
        let id = pose.id.clone();
        let learned = self.learned(&id);
        let attempt = self.attempts.get(&slot(&self.active, &id));
        let suggestion = self
            .suggestions
            .iter()
            .find(|s| s.look == self.active && s.pose.id == id);
        let running = self
            .runtime
            .running
            .as_ref()
            .is_some_and(|r| r.job.look == self.active && r.job.pose.id == id);
        // A portrait can have just one idle frame. Its first fully animated
        // redraw still needs the six frames used by the standard atlas.
        if let Some((_, _, count)) = art::ATLAS.iter().find(|p| p.0 == id) {
            pose.frames = *count;
        } else if let Some(clip) = book.0.get(&id) {
            pose.frames = clip.len().max(2);
        }
        json!({"pose":pose,"kind":kind,"running":running,
            "reason":suggestion.map(|s|s.origin),
            "retry":!running && attempt.is_some_and(|a|a.count>0),
            "stopped":attempt.is_some_and(|a|a.stopped),
            "standard":art::ATLAS.iter().any(|p|p.0==id) || id==art::LOOK,
            "native":self.native(&self.active,&id).is_some(),
            "learned":learned.is_some(),
            "override":learned.is_some_and(|l|l.variants.contains_key(&self.active)),
            "backup":suggestion.filter(|s|s.origin==Origin::Manual).map(|s|&s.pose),
        })
    }

    pub fn snapshot(&self, book: &Book) -> Value {
        let mut looks = vec![json!({"id":ORIGINAL,"label":ORIGINAL_LABEL,"thumb":self.runtime.base_thumb})];
        looks.extend(
            self.looks
                .iter()
                .map(|l| json!({"id":l.id,"label":l.label,"thumb":l.thumb})),
        );
        let mut seen = BTreeSet::new();
        let mut items = Vec::new();
        for id in self.order(book) {
            let clip = &book.0[&id];
            let pose = self
                .pose(&id)
                .unwrap_or_else(|| Pose::named(&id, &clip.label, clip.len()));
            items.push(self.item(pose, book, "ready"));
            seen.insert(id);
        }
        for suggestion in self.suggestions.iter().filter(|s| s.look == self.active) {
            if seen.insert(suggestion.pose.id.clone()) {
                items.push(self.item(suggestion.pose.clone(), book, "idea"))
            }
        }
        for id in self.transferable() {
            if seen.insert(id.to_owned())
                && let Some(pose) = self.pose(id)
            {
                items.push(self.item(pose, book, "missing"))
            }
        }
        for &id in art::ATLAS
            .iter()
            .map(|p| &p.0)
            .chain(LESSONS.iter().map(|p| &p.0))
        {
            if seen.insert(id.to_owned())
                && let Some(pose) = self.pose(id)
            {
                items.push(self.item(pose, book, "lesson"))
            }
        }
        let running = self
            .runtime
            .running
            .as_ref()
            .map(|r| json!({"id":r.job.pose.id,"label":r.job.pose.label,"look":self.label(&r.job.look)}));
        let opaque=self.runtime.opaque.as_ref().map(|c|json!({"id":c.job.pose.id,"label":c.job.pose.label,"look":self.label(&c.job.look),"thumb":c.thumb}));
        json!({"looks":looks,"active":self.active,"name":self.look_name(),"items":items,"idea":self.idea,
            "running":running,"opaque":opaque,"notice":self.runtime.notice,"error":self.runtime.error})
    }
}
