//! In-flight edits and dispatch payloads for the creation form.
use super::*;
use std::collections::BTreeMap;

pub(super) const MOODS: [(&str, &str); 5] = [
    ("cheerful", "元气"),
    ("gentle", "温柔"),
    ("tsundere", "傲娇"),
    ("calm", "沉稳"),
    ("snarky", "毒舌"),
];
pub(super) const STYLES: [(&str, &str, [u32; 2]); 8] = [
    ("auto", "随描述", [0xfaf5ff, 0xe8ddff]),
    ("pixel", "像素", [0xeffcfa, 0xcbebed]),
    ("plush", "毛绒", [0xfff5e9, 0xf8e2d2]),
    ("clay", "黏土", [0xf4fbf3, 0xd0e8dc]),
    ("sticker", "贴纸", [0xffedef, 0xf7d4df]),
    ("flat-vector", "扁平插画", [0xfff9e7, 0xffedbf]),
    ("3d-toy", "3D 玩具", [0xeef5ff, 0xd2e4ff]),
    ("painterly", "手绘", [0xfffbf3, 0xeee1ce]),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Revision {
    pub id: i64,
    pub number: u64,
}
impl Revision {
    pub fn read(value: &Value) -> Option<Self> {
        Some(Self {
            id: value["id"].as_i64()?,
            number: value["revision"].as_u64()?,
        })
    }
}

pub(super) fn list(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}
pub(super) fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}
pub(super) fn short(value: &str, max: usize) -> String {
    let mut it = value.chars();
    let mut out: String = it.by_ref().take(max).collect();
    if it.next().is_some() {
        out.push('…')
    }
    out
}
pub(super) fn selected(d: &Value) -> usize {
    d["selected"].as_u64().unwrap_or(0) as usize
}
pub(super) fn missing_rows(d: &Value) -> usize {
    list(&d["rows"])
        .iter()
        .filter(|r| r["result"]["ready"] != true)
        .count()
}
pub(super) fn has_looks(d: &Value) -> bool {
    d["job"]["key"] == "portrait" || list(&d["candidates"]).iter().any(|c| !c.is_null())
}
pub(super) fn has_rows(d: &Value) -> bool {
    list(&d["rows"]).iter().any(|r| !r["result"].is_null())
        || d["job"].is_object() && !matches!(text(&d["job"]["key"]), "portrait" | "source")
}

#[derive(Clone, Debug, Default)]
pub(super) struct Form {
    pub prompt: String,
    pub style: String,
    pub count: usize,
    pub persona: Value,
    pub fixes: BTreeMap<String, String>,
}
impl Form {
    pub fn read(d: &Value) -> Self {
        let mut fixes = BTreeMap::new();
        for row in list(&d["rows"]) {
            let key = text(&row["key"]);
            let path = format!("{}/{key}", selected(d));
            if let Some(value) = d["corrections"][path.as_str()].as_str() {
                fixes.insert(key.into(), value.into());
            }
        }
        let mut persona = d["persona"].clone();
        if !persona.is_object() {
            persona = json!({});
        }
        if text(&persona["personality"]).is_empty() {
            persona["personality"] = "cheerful".into();
        }
        Self {
            prompt: text(&d["prompt"]).into(),
            style: d["style"].as_str().unwrap_or("auto").into(),
            count: d["count"].as_u64().unwrap_or(1).clamp(1, 4) as usize,
            persona,
            fixes,
        }
    }
    pub fn name(&self) -> &str {
        text(&self.persona["name"]).trim()
    }
    pub fn title(&self, d: &Value) -> String {
        let owner = text(&d["owner"]);
        let mut title = if !self.name().is_empty() {
            self.name().to_owned()
        } else if !self.prompt.trim().is_empty() {
            short(self.prompt.trim(), 22)
        } else {
            format!("草稿 {}", d["id"])
        };
        if !owner.is_empty() {
            title = format!("{owner} · {title}");
        }
        title
    }
    pub fn fresh(&self, d: &Value) -> bool {
        d["id"] == 0
            && self.style == "auto"
            && self.count == 1
            && self.prompt.trim().is_empty()
            && self.persona["personality"] == "cheerful"
            && ["name", "call_user", "catchphrase", "notes"]
                .into_iter()
                .all(|k| text(&self.persona[k]).trim().is_empty())
    }
    pub fn payload(&self) -> Value {
        json!({"prompt":self.prompt,"style":self.style,"count":self.count,
            "persona":self.persona,"corrections":self.fixes})
    }
    pub fn limit(key: &str) -> Option<usize> {
        match key {
            "studio.prompt" => Some(1000),
            "studio.name" => Some(32),
            "studio.call_user" => Some(24),
            "studio.catchphrase" => Some(80),
            "studio.notes" => Some(400),
            _ if key.starts_with("studio.repair.") => Some(320),
            _ => None,
        }
    }
    pub fn input(&mut self, key: &str, value: &str, variant: usize) -> bool {
        let Some(field) = key.strip_prefix("studio.") else {
            return false;
        };
        let slot = match field {
            "prompt" => &mut self.prompt,
            "name" | "call_user" | "catchphrase" | "notes" => {
                if text(&self.persona[field]) == value {
                    return false;
                }
                self.persona[field] = value.into();
                return true;
            }
            _ => {
                let Some(row) = field.strip_prefix(&format!("repair.{variant}.")) else {
                    return false;
                };
                self.fixes.entry(row.to_owned()).or_default()
            }
        };
        if *slot == value {
            return false;
        }
        *slot = value.to_owned();
        true
    }
    pub fn preview_calls(&self, d: &Value) -> usize {
        if has_looks(d) {
            list(&d["candidates"])
                .iter()
                .filter(|r| r["ready"] != true)
                .count()
        } else {
            self.count
        }
    }
}

#[derive(Debug)]
pub(super) struct Pending {
    pub sequence: u64,
    pub manual: bool,
    pub typed: bool,
    pub accepted: Option<Revision>,
}
impl Pending {
    pub fn carries(&self, d: &Value) -> bool {
        self.manual
            && self.typed
            && (d["savedRequest"].as_u64() == Some(self.sequence)
                || self.accepted.is_some_and(|key| Some(key) == Revision::read(d)))
    }
}

pub(super) struct Adoption {
    pub question: String,
    pub replace: bool,
}
pub(super) fn adoption(
    d: &Value,
    form: &Form,
    owner: &Value,
    existing: &Value,
    partial: bool,
) -> Result<Adoption, String> {
    let outfit = d["outfit"] == true;
    let name = form.name();
    if name.is_empty() {
        return Err(if outfit {
            "请给造型起个名字"
        } else {
            "请给它起个名字"
        }
        .into());
    }
    if outfit
        && matches!(
            name.to_lowercase().as_str(),
            "默认" | "默认造型" | "原来" | "原样" | "original" | "default"
        )
    {
        return Err("请为新造型换个名字".into());
    }
    let pet = text(&d["owner"]);
    if outfit && owner != &d["outfitFor"] {
        return Err(format!("请先切换到{pet}，再保存这套造型"));
    }
    let replace = outfit && list(existing).iter().any(|s| s == name);
    let mut question = String::new();
    let missing: Vec<_> = list(&d["rows"])
        .iter()
        .filter(|r| r["result"]["ready"] != true)
        .collect();
    if !missing.is_empty() {
        if !partial {
            return Err("请先完成动作或选择部分领养".into());
        }
        let labels = missing
            .iter()
            .map(|r| text(&r["label"]))
            .collect::<Vec<_>>()
            .join("、");
        question.push_str(&format!("还缺少{labels}。"));
        if missing.iter().any(|r| text(&r["key"]).starts_with("look_")) {
            question.push_str("环顾方向不全时不会加入。")
        }
        if missing.iter().any(|r| r["key"] == "idle") {
            question.push_str("待机时会显示静态立绘。")
        }
    }
    let decision = if replace {
        format!("{pet}的衣橱已有「{name}」。替换会删除这套旧造型及其专属动作，继续吗？")
    } else if outfit {
        format!("将「{name}」加入{pet}的衣橱吗？")
    } else {
        format!("让「{name}」住到桌面上吗？")
    };
    question.push_str(&decision);
    Ok(Adoption { question, replace })
}
