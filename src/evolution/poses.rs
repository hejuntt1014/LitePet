//! Draw instructions for the poses used by desktop physics and household routines.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Surface {
    Ground,
    WindowTop,
}

fn both() -> Vec<Surface> {
    vec![Surface::Ground, Surface::WindowTop]
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum Motion {
    AlongSurface {
        stride_per_cycle: f32,
        #[serde(default = "both")]
        surfaces: Vec<Surface>,
    },
}

impl Motion {
    pub(super) fn stride(&self, on_window: bool) -> Option<f32> {
        let Self::AlongSurface {
            stride_per_cycle,
            surfaces,
        } = self;
        let value = if on_window {
            Surface::WindowTop
        } else {
            Surface::Ground
        };
        ((0.05..=4.0).contains(stride_per_cycle) && surfaces.contains(&value)).then_some(*stride_per_cycle)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Pose {
    pub id: String,
    pub label: String,
    pub prompt: String,
    pub frames: u32,
    pub needs_companion: bool,
    pub motion: Option<Motion>,
}

pub(super) fn title(input: &str) -> Result<String> {
    let s = input.trim();
    ensure!(
        !s.is_empty() && s.chars().count() <= 32 && !s.chars().any(char::is_control),
        "名称请填 1 至 32 个字"
    );
    Ok(s.to_owned())
}

pub(super) fn description(input: &str) -> Result<String> {
    let s = input.trim();
    ensure!(
        !s.is_empty() && s.chars().count() <= 600 && !s.contains('\0'),
        "描述请填 1 至 600 个字"
    );
    Ok(s.to_owned())
}

pub(super) fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 36
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

pub(super) fn paired(id: &str) -> bool {
    matches!(id, "offer_paw" | "hold_companion")
}

impl Pose {
    pub fn custom(id: &str, v: &Value) -> Result<Self> {
        ensure!(
            identifier(id)
                && id.len() <= 32
                && !matches!(id, "look" | "run" | "sad" | "wait" | "happy" | "default"),
            "动作代号请用 1 至 32 位小写字母、数字或下划线"
        );
        let mut p = Self {
            id: id.into(),
            label: String::new(),
            prompt: String::new(),
            frames: 4,
            needs_companion: false,
            motion: None,
        };
        p.edit(v)?;
        ensure!(
            !p.label.is_empty() && !p.prompt.is_empty(),
            "请填写动作的名称和描述"
        );
        Ok(p)
    }

    pub fn edit(&mut self, v: &Value) -> Result<()> {
        if let Some(label) = v.get("label") {
            self.label = title(label.as_str().unwrap_or(""))?
        }
        if let Some(prompt) = v.get("prompt").or_else(|| v.get("drawing")) {
            self.prompt = description(prompt.as_str().unwrap_or(""))?;
        }
        if let Some(n) = v.get("frames") {
            let n = n.as_u64().context("帧数无效")?;
            ensure!((2..=8).contains(&n), "每个动作需要 2 至 8 帧");
            self.frames = n as u32;
        }
        if let Some(needs) = v.get("needs_companion") {
            self.needs_companion = paired(&self.id) || needs.as_bool().context("请指定是否需要小伙伴")?;
        }
        if let Some(input) = v.get("motion") {
            self.motion = if input.is_null() {
                None
            } else {
                let m: Motion = serde_json::from_value(input.clone()).context("请选择有效的移动方式")?;
                ensure!(
                    m.stride(true).is_some() || m.stride(false).is_some(),
                    "每轮前进距离应为 0.05 至 4 个身宽"
                );
                Some(m)
            };
        }
        Ok(())
    }

    pub fn named(id: &str, label: &str, frames: u32) -> Self {
        let mut pose = preset(id).unwrap_or_else(|| Self {
            id: id.to_owned(),
            label: label.to_owned(),
            prompt: format!("完整演示「{label}」的动作，准备、展开、停顿、回到起始姿势。"),
            frames,
            needs_companion: false,
            motion: None,
        });
        pose.label = label.to_owned();
        pose.frames = frames.clamp(2, 8);
        pose
    }
}

// Window contacts are inferred from the alpha silhouette. Draw empty palms
// and no scenery: the actual handhold and companions belong to the desktop.
pub(super) const LESSONS: &[(&str, &str, u32, &str)] = &[
    (
        "sit",
        "坐下",
        4,
        "正面坐在空中，坐骨保持同一高度，大腿水平，小腿自然垂下，双脚轻轻摆动。画出完整双脚，不画椅子或横线。",
    ),
    (
        "wash_face",
        "揉脸洗脸",
        6,
        "正面站立，双手举到脸颊，闭眼上下揉脸两次，再放下双手。",
    ),
    (
        "hold_companion",
        "接抱小伙伴",
        4,
        "正面站立，张开双臂，胸前双手捧成小窝，轻柔抱稳，再放松。掌心朝上，固定在身体自上而下六成处，双手保持空着。",
    ),
    (
        "offer_paw",
        "伸手碰爪",
        4,
        "侧身朝画面右方蹲下，向右边地面附近的小伙伴伸出空手。手掌位于轮廓最右端，离地约身高的 15%。准备、伸手、停住、收手。",
    ),
    (
        "tiptoe",
        "踮脚轻步",
        6,
        "侧身朝画面右方，微屈膝，竖指示意安静，踮脚轻步，双脚交替，原地走完一个循环。",
    ),
    (
        "crawl",
        "匍匐前进",
        6,
        "侧身朝画面右方，身体贴近地面，左右手脚交替，低姿态原地爬行一个循环。",
    ),
    (
        "climb",
        "爬墙",
        6,
        "侧身朝画面右方，双手双脚轮流抓踩轮廓最右侧的竖直平面，向上攀爬。每帧手脚紧贴同一竖直位置，省略墙面。",
    ),
    (
        "hang",
        "挂着",
        4,
        "双手向正上方伸直，抓紧看不见的上沿，双手同高，脚自然悬空轻摆。不画杆或横线。",
    ),
    ("fall", "掉落", 4, "从空中坠落，手脚慌乱挥动，惊讶地张开嘴。"),
    (
        "dizzy",
        "头晕",
        6,
        "跌坐在地，迷迷糊糊，眼冒螺旋，身体小幅左右晃动。",
    ),
    ("dance", "跳舞", 8, "笑着抬手左右摇摆，轻快跳舞，重心随节奏变换。"),
    (
        "typing",
        "打字",
        6,
        "坐着专注地敲一台迷你笔记本电脑，双手交替快速敲键盘。",
    ),
    ("eat", "吃东西", 6, "双手捧着小鱼干，开心地咬一口，鼓起脸颊咀嚼。"),
    (
        "peek",
        "偷看",
        4,
        "面朝前方，双脚并拢，头和上半身向画面右侧探出，右侧举起一只手，歪头好奇张望，全身都露出来。不画门框。",
    ),
    (
        "push",
        "推东西",
        6,
        "侧身朝画面右方，身体前倾，脚用力蹬地，双掌向画面右侧推，手掌最右端始终贴住同一竖直位置，空手不画物体。",
    ),
    (
        "pull",
        "拉东西",
        6,
        "侧身朝画面右方，身体后仰，双手紧握在胸口高度的最右端，脚跟用力向左后方倒退，不画绳子或物体。",
    ),
    (
        "held",
        "被拎起",
        4,
        "被从后颈轻轻提起，惊讶地睁大眼睛，双臂松弛下垂，腿在空中晃动，画面只有角色自己。",
    ),
    (
        "stretch",
        "伸懒腰",
        6,
        "伸一个大大的懒腰，双臂过头伸展，眯起眼睛，呼气后慢慢放松。",
    ),
    (
        "spin",
        "转圈圈",
        8,
        "原地开心地转一整圈，每帧转动约 45 度，依次展示正面、侧面和背面。",
    ),
    (
        "yawn",
        "打哈欠",
        4,
        "困倦地打个哈欠，张嘴闭眼，抬手遮住嘴巴，再缓缓放下。",
    ),
];

pub(super) fn preset(id: &str) -> Option<Pose> {
    let (_, label, frames, prompt) = if let Some(&entry) = LESSONS.iter().find(|p| p.0 == id) {
        entry
    } else {
        let &(id, label, n) = litepet_core::art::ATLAS.iter().find(|p| p.0 == id)?;
        (id, label, n, crate::studio::pose(id))
    };
    let motion = match id {
        "crawl" | "tiptoe" => Some(Motion::AlongSurface {
            stride_per_cycle: 0.45,
            surfaces: both(),
        }),
        _ => None,
    };
    Some(Pose {
        id: id.into(),
        label: label.into(),
        prompt: prompt.into(),
        frames,
        needs_companion: paired(id),
        motion,
    })
}
