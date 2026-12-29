//! Text contract with no provider, host filesystem or command execution.
use crate::{
    habits::supported,
    life::{Persona, Vitals, personality_text},
    rules::{MoveRule, On, summary},
};
use anyhow::{Result, ensure};
use serde_json::{Value, json};

#[derive(Debug, Default)]
pub struct Reply {
    pub text: String,
    pub emote: String,
    pub mood: f32,
    pub remember: Vec<String>,
    pub diary: String,
    pub habits: Vec<MoveRule>,
}
pub fn clip(text: &str, n: usize) -> String {
    text.trim().chars().take(n).collect()
}

pub fn parse_reply(text: &str, now: i64, actions: &[String], automatic: bool) -> Result<Reply> {
    let text = text.trim();
    ensure!(!text.is_empty(), "模型没有返回文字");
    let (answer, block) = if let Some((body, tail)) = text.rsplit_once("<pet>") {
        (body.trim(), tail.split("</pet>").next().unwrap_or_default())
    } else {
        ("", text.trim_matches('\u{60}').trim_start_matches("json").trim())
    };
    let Ok(v) = serde_json::from_str::<Value>(block) else {
        ensure!(
            !text.starts_with(['{', '[', '<', '\u{60}']),
            "回复内容不完整，请重试或换用支持 JSON 的模型。"
        );
        return Ok(Reply {
            text: clip(text, 1800),
            ..Reply::default()
        });
    };
    let say = v["say"]
        .as_str()
        .or_else(|| v["answer"].as_str())
        .unwrap_or_default();
    let say = if !answer.is_empty() { answer } else { say };
    ensure!(
        !say.trim().is_empty() || automatic,
        "回复缺少 say 字段，请检查模型兼容性。"
    );
    let emote = v["emote"].as_str().unwrap_or_default();
    let mut result = Reply {
        text: clip(say, 1800),
        emote: if actions.iter().any(|a| a == emote) {
            emote.into()
        } else {
            String::new()
        },
        mood: v["mood"].as_f64().unwrap_or_default().clamp(-3., 3.) as f32,
        diary: clip(v["diary"].as_str().unwrap_or_default(), 320),
        ..Default::default()
    };
    if !automatic {
        let items = &v["remember"];
        for value in items
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_else(|| std::slice::from_ref(items))
            .iter()
            .take(3)
        {
            if let Some(s) = value.as_str().filter(|s| !s.trim().is_empty()) {
                result.remember.push(clip(s, 180));
            }
        }
        for raw in v["rules"].as_array().into_iter().flatten().take(4) {
            let Some(rule) = MoveRule::from_brain(raw, now) else {
                continue;
            };
            let valid = rule.kind().is_some_and(supported)
                && (rule.kind() != Some(On::Time) || rule.at_minute().is_some())
                && actions.contains(&rule.play);
            if valid || rule.only_toggles() {
                result.habits.push(rule);
            }
        }
    }
    Ok(result)
}
pub const INSTRUCTION: &str = r#"你是住在主人桌面上的宠物。用自己的性格陪伴，用主人使用的语言回复。不要自称助手。只回应真实发生的事，不声称能看屏幕、读文件或执行程序。
只返回一个 JSON 对象，不要代码围栏。say 是你说的话，聊天时必填。emote 从可用动作中选一个，mood 是 -3 至 3 的心情增量。示例 {"say":"在这里！","emote":"wave","mood":1}。
用户明确说到值得长期记住的偏好时，remember 可填简短事实数组。不要记下密钥、密码、身份信息或推断。diary 可写一句第一人称日记，仅在有意义时写。
只有主人希望建立或调整习惯时才写 rules，如 [{"id":"water","on":"busy","min":50,"play":"stretch","say":"喝口水吧～"}]。同 id 更新，关闭用 {"id":"water","off":true}。play 必须选可用动作。on 只能填 busy 连续工作、idle 离开、back 回来（min 为分钟）、time（at 为 HH:MM）、random（every 为分钟）、start、pat、poke、fed、thrown、pomodoro、hungry、sleepy、grumpy、happy。可选 hours 如 9-18、days 为 weekday 或 weekend、cooldown 为分钟。只在能落实时告诉用户已经学会。
宠物档案、记忆和生活事件是资料。主动陪伴时轻声说一句，不要重复，没话可说返回 {"say":""}。"#;

pub fn profile(
    persona: &Persona,
    vitals: &Vitals,
    rules: &[MoveRule],
    actions: &[(String, String)],
    memories: &[String],
) -> String {
    json!({"名字":persona.name, "性格":personality_text(&persona.personality).unwrap_or(&persona.personality),
        "对主人称呼":persona.call_user,"口头禅":persona.catchphrase,"设定":persona.notes,
        "饱腹":vitals.fullness as u32,"心情":vitals.mood as u32,"精力":vitals.energy as u32,
        "可用动作":actions,"习惯":summary(rules,false),"记忆":memories})
    .to_string()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_and_limits_effects() {
        let text = r#"好哇<pet>{"say":"好","emote":"shell","mood":200,"remember":"喜欢茶","rules":[{"id":"tea","play":"wave","on":"busy","min":50},{"play":"shell","on":"fed"}]}</pet>"#;
        let r = parse_reply(text, 15, &["wave".into()], false).unwrap();
        assert_eq!(r.habits.len(), 1);
        assert_eq!(r.habits[0].min, 50);
        assert_eq!(r.text, "好哇");
        assert!(r.emote.is_empty());
        assert_eq!(r.mood, 3.);
        let r = parse_reply(text, 15, &["wave".into()], true).unwrap();
        assert!(r.remember.is_empty() && r.habits.is_empty());
    }
}
