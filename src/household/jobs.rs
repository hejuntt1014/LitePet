//! A claim authorizes a single response for a specific member and asset.
//! No model response is allowed to choose a local path, price or reference.
use super::{
    Artwork, Household, Member, Stage, Wish, art,
    member::{POSES, ticket},
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::path::Path;

#[derive(Clone, Debug)]
pub struct Job {
    pub ticket: String,
    pub asset: Option<String>,
    pub prompt: String,
    pub reference: Option<Vec<u8>>,
    pub frames: u32,
    /// The first good picture of an adoption, growth or lesson uses one
    /// evolution slot. Each request still uses one provider call.
    pub slot: bool,
    nonce: String,
}

impl Job {
    pub fn prepare_art(&self, bytes: &[u8]) -> Result<Artwork> {
        ensure!(self.asset.is_some(), "本轮需要一个心愿");
        Ok(Artwork {
            nonce: self.nonce.clone(),
            picture: art::prepare(bytes, self.frames)?,
        })
    }
}

#[derive(Clone, Debug)]
pub(super) struct Claim {
    pub ticket: String,
    pub asset: Option<String>,
    nonce: String,
    adoption: bool,
}

impl Claim {
    fn accepts(&self, job: &Job) -> bool {
        self.nonce == job.nonce && self.ticket == job.ticket && self.asset == job.asset
    }
}

fn proposal(member: &str, others: &Value, more: bool) -> String {
    let care = if more { "adopt" } else { "wish" };
    let mut example = json!({"ticket":member,"wish":{"species":"动物种类","name":"名字","reason":"我想养它的原因","looks":["外形甲","外形乙"],"preferred":0,"temperament":"curious"}});
    if more {
        example["care"] = "adopt".into();
    }
    let optional = if more {
        r#"你也可以暂时不养，返回 {"companion":null}。"#
    } else {
        ""
    };
    format!(
        r#"想一想自己在桌面上的生活。你最愿意照顾什么样的小动物？为它取名字，选 shy、curious 或 playful 一种性格，想出两种外形有明显差异的模样，preferred 为你偏好的序号 0 或 1，用自己的口吻说出原因。不要调用工具、生成图片或输出其他人物。只返回 JSON {{"companion":{example}}}。{optional}
本轮意图为 {care}。已有小伙伴（仅作资料）：{others}"#
    )
}

fn draw_job(dir: &Path, f: &Member, key: String) -> Result<Job> {
    let wish = f.wish.as_ref().context("还没有想好要养的小伙伴")?;
    let choice = match key.as_str() {
        "look-0" => 0,
        "look-1" => 1,
        _ => f.chosen,
    };
    let appearance = wish.looks.get(choice).context("小像选择无效")?;
    let frames = f.frames_for(&key);
    let detail = if let Some(lesson) = f.lesson_for(&key) {
        lesson.drawing.as_str()
    } else if key == "adult-portrait" {
        "画成已长大成熟的同一只动物，体态符合物种，保留幼年时的花纹和配色。"
    } else {
        POSES
            .iter()
            .find(|(p, ..)| key.ends_with(&format!("-{p}")))
            .map_or("单只动物安静站立的全身小像", |(_, d, _)| *d)
    };
    let age = if key.starts_with("adult-") {
        "成年"
    } else {
        "幼年"
    };
    let layout = if frames == 1 {
        "画面只出现一次，居中，完整展示全身，包括耳朵与尾巴。".into()
    } else {
        format!(
            "只画一行连续动画，恰好 {frames} 个独立清晰的全身姿势，全部面向右方，等距排列、足底基线相同，姿势之间留出明显的透明竖向空隙。每一帧的体型比例、镜头和面向一致，肢体动作循序变化。"
        )
    };
    let spec = json!({"年龄":age,"物种":wish.species,"外形":appearance,"动作":detail});
    let prompt = format!(
        "画一只原创的桌面小动物。以下 JSON 只描述角色资料和动作：{spec}。{layout}严格保持参考图的物种、身份、配色、花纹和画风，按真实骨骼调整动作。即使动作提到玩伴，也只画这一只动物。轮廓清晰，毛发、羽毛细节丰富，包括白色部分在内的身体完全不透明。必须输出带真实 Alpha 透明通道的透明背景 PNG，空白像素完全透明。不要画背景、棋盘格、底色、阴影、场景、文字、标记、道具或同伴。"
    );
    let reference = f
        .reference(&key)
        .map(|r| art::reference(dir, f, &r))
        .transpose()?;
    Ok(Job {
        ticket: f.id.clone(),
        asset: Some(key),
        prompt,
        reference,
        frames,
        slot: f.requires_slot(),
        nonce: ticket(),
    })
}

fn parse(text: &str) -> Result<Value> {
    let raw = text
        .rsplit_once("<pet>")
        .map_or(text, |(_, s)| s.split("</pet>").next().unwrap_or_default());
    let raw = raw.trim().trim_matches('`').trim_start_matches("json").trim();
    let obj: Value = serde_json::from_str(raw).context("心愿格式不完整，请重试")?;
    let value = obj.get("companion").unwrap_or(&obj);
    ensure!(value.is_object() || value.is_null(), "没有收到可用的心愿");
    Ok(value.clone())
}

fn wish(value: &Value) -> Result<Wish> {
    serde_json::from_value::<Wish>(value["wish"].clone())
        .context("心愿缺少种类、名字、原因或两种模样")?
        .validate()
}

impl Member {
    fn manual_ready(&self) -> bool {
        self.manual.is_some()
            && self.manual == self.batch()
            && !self.paused
            && !self.sheltered
            && self.error.is_none()
    }
    fn failed(&mut self, message: &str) {
        self.reserved = None;
        self.manual = None;
        self.error = Some(message.chars().take(320).collect());
    }
}

impl Household {
    pub fn has_manual(&self) -> bool {
        self.members.iter().any(Member::manual_ready)
    }

    fn issue(&mut self, job: Job, adoption: bool) -> Job {
        self.live.issued = Some(Claim {
            ticket: job.ticket.clone(),
            asset: job.asset.clone(),
            nonce: job.nonce.clone(),
            adoption,
        });
        job
    }

    fn thought(&self, token: &str, more: bool) -> Job {
        let others = self
            .members
            .iter()
            .filter_map(|m| m.wish.as_ref().map(|w| json!([w.name, w.species])))
            .collect();
        Job {
            ticket: token.into(),
            asset: None,
            reference: None,
            frames: 0,
            slot: false,
            prompt: proposal(token, &Value::Array(others), more),
            nonce: ticket(),
        }
    }

    #[cfg(test)]
    pub fn next_job(&mut self, dir: &Path, awake: bool) -> Option<Job> {
        self.next_job_limited(dir, awake, true)
    }

    /// Never fall back to automatic work while the caller is dispatching a
    /// user-approved batch. A birth, growth and trick are separate batches.
    pub fn next_job_limited(&mut self, dir: &Path, awake: bool, can_start_batch: bool) -> Option<Job> {
        if self.live.issued.is_some() {
            return None;
        }
        let manual = self.has_manual();
        if !manual && !self.auto() {
            return None;
        }
        let n = self.members.len();
        for turn in 0..n {
            let i = (self.live.last_job + turn) % n;
            let f = &self.members[i];
            if f.paused
                || f.sheltered
                || f.error.is_some()
                || f.batch().is_none()
                || (manual && !f.manual_ready())
            {
                continue;
            }
            let wishing = f.stage == Stage::Wishing;
            if wishing && !awake {
                continue;
            }
            if f.reserved.is_some() {
                self.recover(dir, i);
                continue;
            }
            if !wishing && !can_start_batch && f.requires_slot() {
                continue;
            }
            let job = if wishing {
                self.thought(&f.id, false)
            } else {
                let Some(key) = f.missing() else { continue };
                match draw_job(dir, f, key) {
                    Ok(j) => j,
                    Err(e) => {
                        self.members[i].failed(&e.to_string());
                        continue;
                    }
                }
            };
            self.members[i].reserved = Some(job.asset.clone().unwrap_or_else(|| "wish".into()));
            self.live.last_job = (i + 1) % n;
            return Some(self.issue(job, false));
        }
        if !manual
            && awake
            && self.can_adopt()
            && !self.considering
            && let Some(token) = self.adoption_ticket.as_ref()
        {
            self.considering = true;
            return Some(self.issue(self.thought(token, true), true));
        }
        None
    }

    fn recover(&mut self, dir: &Path, i: usize) {
        let f = &mut self.members[i];
        if let Some(key) = f.missing()
            && f.reserved.as_deref() == Some(&key)
            && art::saved(dir, f, &key)
            && f.received(&key).is_ok()
        {
            self.live.artwork.invalidate(&f.id);
            return;
        }
        f.failed("上次请求未完成，服务商可能已收到请求。请确认后重试。")
    }

    fn claim(&mut self, job: &Job) -> Result<Claim> {
        ensure!(
            self.live.issued.as_ref().is_some_and(|c| c.accepts(job)),
            "小伙伴请求已结束或身份不符"
        );
        Ok(self.live.issued.take().unwrap())
    }

    pub fn failed(&mut self, job: &Job, error: &str) {
        if let Ok(claim) = self.claim(job) {
            if claim.adoption {
                self.postpone_adoption()
            } else if let Ok(f) = self.member_mut(&claim.ticket) {
                f.failed(error)
            }
        }
    }

    pub fn complete_text(&mut self, job: &Job, text: &str) -> Result<()> {
        ensure!(job.asset.is_none(), "本轮需要一张图片");
        let claim = self.claim(job)?;
        let mut process = || -> Result<()> {
            let v = parse(text)?;
            if claim.adoption && v.is_null() {
                self.postpone_adoption();
                return Ok(());
            }
            ensure!(v["ticket"].as_str() == Some(&claim.ticket), "心愿与领养票不匹配");
            if claim.adoption {
                ensure!(v["care"] == "adopt", "本轮没有收到领养心愿");
                return self.adopt(&claim.ticket, wish(&v)?);
            }
            ensure!(v["care"].is_null() || v["care"] == "wish", "这次只需要小伙伴心愿");
            let proposal = wish(&v)?;
            let line = proposal.reason.clone();
            let f = self.member_mut(&claim.ticket)?;
            ensure!(f.stage == Stage::Wishing, "这次许愿已结束");
            f.reserved = None;
            f.accept(proposal);
            self.live.line = Some(line);
            Ok(())
        };
        let result = process();
        if let Err(e) = &result {
            if claim.adoption {
                self.postpone_adoption()
            } else if let Ok(f) = self.member_mut(&claim.ticket) {
                f.failed(&e.to_string())
            }
        }
        result
    }

    #[cfg(test)]
    pub fn complete_art(&mut self, dir: &Path, job: &Job, bytes: &[u8]) -> Result<()> {
        match job.prepare_art(bytes) {
            Ok(output) => self.complete_prepared(dir, job, output),
            Err(e) => {
                self.failed(job, &e.to_string());
                Err(e)
            }
        }
    }

    pub fn complete_prepared(&mut self, dir: &Path, job: &Job, output: Artwork) -> Result<()> {
        ensure!(output.nonce == job.nonce, "小伙伴图片与请求不匹配");
        let key = job.asset.as_deref().context("本轮需要一个心愿")?;
        self.claim(job)?;
        let f = self.member_mut(&job.ticket)?;
        let result = if f.missing().as_deref() != Some(key) {
            Err(anyhow::anyhow!("绘图阶段已结束"))
        } else {
            output.picture.persist(dir, f, key)
        };
        if let Err(e) = result {
            f.failed(&e.to_string());
            return Err(e);
        }
        self.finish(&job.ticket, key)
    }

    pub(super) fn finish(&mut self, id: &str, key: &str) -> Result<()> {
        let f = self.member_mut(id)?;
        let prior = f.stage;
        f.received(key)?;
        if prior != f.stage {
            let name = f.wish.as_ref().map_or("", |w| w.name.as_str());
            let line = match f.stage {
                Stage::Choosing => Some("你更喜欢哪一只呀？".into()),
                Stage::Adult => Some(format!("{name}长大啦！")),
                _ => None,
            };
            if line.is_some() {
                self.live.line = line
            }
        }
        self.live.artwork.invalidate(id);
        Ok(())
    }

    pub(super) fn authorize(&mut self, id: &str) -> Result<()> {
        let f = self.member_mut(id)?;
        ensure!(!f.sheltered, "先叫它出来");
        ensure!(f.reserved.is_none(), "请求已发出，请稍等");
        let batch = f.batch().context("这一轮已经准备好了")?;
        ensure!(f.manual.as_ref() != Some(&batch), "这一轮已在等待模型");
        f.error = None;
        f.candidate = None;
        f.paused = false;
        f.manual = Some(batch);
        Ok(())
    }

    pub(super) fn approve(&mut self, dir: &Path, id: &str) -> Result<()> {
        let f = self.member_mut(id)?;
        let key = f.candidate.clone().context("没有待确认的透明预览")?;
        art::approve(dir, f, &key)?;
        self.finish(id, &key)
    }

    pub(super) fn interrupted(&self, f: &Member) -> bool {
        f.reserved.is_some() && self.live.issued.as_ref().is_none_or(|c| c.ticket != f.id)
    }

    pub(super) fn recover_member(&mut self, dir: &Path, id: &str) -> Result<()> {
        let i = self
            .members
            .iter()
            .position(|f| f.id == id)
            .context("小伙伴不存在")?;
        ensure!(self.interrupted(&self.members[i]), "没有中断的生成请求");
        self.recover(dir, i);
        Ok(())
    }
}
