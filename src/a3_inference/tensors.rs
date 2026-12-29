//! Exact wire schemas from the bundled models. A dimension shared between
//! tensors is resolved once and then checked on every occurrence.
use super::catalog::{MODELS, Model};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use ort::{
    session::{Session, SessionInputValue},
    value::Tensor,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicBool, Ordering},
};

const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_ACTIONS: usize = 1536;
const MAX_BRANCHES: usize = 64;
const MAX_HISTORY: usize = 96;
const MAX_RL_ROWS: usize = 128;
// Large padded batches can allocate much more memory in intermediate layers.
// Split on independent worlds, never within one world's list of actions.
const PER_RUN_ACTIONS: usize = 4096;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Dtype {
    Float32,
    Int64,
    Uint8,
}
use Dtype::*;
impl Dtype {
    fn width(self) -> usize {
        match self {
            Float32 => 4,
            Int64 => 8,
            Uint8 => 1,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireTensor {
    dtype: Dtype,
    shape: Vec<usize>,
    data: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    model: String,
    inputs: BTreeMap<String, WireTensor>,
}
type Spec = (&'static str, Dtype, Vec<usize>);

impl Request {
    fn axis(&self, name: &str, at: usize, max: usize) -> Result<usize> {
        self.inputs
            .get(name)
            .and_then(|item| item.shape.get(at))
            .copied()
            .filter(|dim| (1..=max).contains(dim))
            .context("牌局张量维度无效")
    }

    fn contract(&self) -> Result<Vec<Spec>> {
        match self.model.as_str() {
            "rl-v6" | "rl-v9" => {
                let n = self.axis("obs_action", 0, MAX_RL_ROWS)?;
                let width = if self.model == "rl-v6" { 902 } else { 1425 };
                return Ok(vec![("obs_action", Float32, vec![n, width])]);
            }
            "rl" => {
                let n = self.axis("obs_static", 0, MAX_RL_ROWS)?;
                return Ok(vec![
                    ("obs_static", Float32, vec![n, 556]),
                    ("hist_tokens", Float32, vec![n, 24, 88]),
                    ("action_feat", Float32, vec![n, 111]),
                ]);
            }
            _ => {}
        }
        let (family, task) = self.model.split_once('-').context("未知牌局模型")?;
        let (index, global, actions, hand) = if family == "grand" {
            (Uint8, 104, 34, 80)
        } else {
            (Int64, 96, 28, 76)
        };
        if task == "declare" {
            return Ok(vec![("hand_feat", Float32, vec![1, hand])]);
        }
        let n = if task == "play" {
            1
        } else {
            self.axis("actor_cards", 0, MAX_BRANCHES)?
        };
        let l = self.axis("hist_cards", 1, MAX_HISTORY)?;
        let mut specs = vec![
            ("actor_cards", Uint8, vec![n, 16, 52]),
            ("actor_global", Float32, vec![n, global]),
            ("hist_meta", index, vec![n, l, 7]),
            ("hist_cards", Int64, vec![n, l]),
        ];
        if task == "critic" {
            specs.extend([
                ("oracle_extra_cards", Uint8, vec![n, 4, 52]),
                ("oracle_extra_global", Float32, vec![n, 16]),
            ]);
        } else {
            let batch = task == "batch";
            let k = self.axis("action_cards", usize::from(batch), MAX_ACTIONS)?;
            let dims = |width| if batch { vec![n, k, width] } else { vec![k, width] };
            specs.extend([
                ("id_valid_mask", Uint8, vec![n, 16]),
                ("seat_active_mask", Uint8, vec![n, 3]),
                ("action_cards", index, dims(5)),
                ("action_meta", Float32, dims(actions)),
            ]);
            if batch {
                specs.push(("action_valid", Uint8, vec![n, k]));
            }
        }
        Ok(specs)
    }
}

struct Feed {
    name: &'static str,
    dtype: Dtype,
    shape: Vec<usize>,
    bytes: Vec<u8>,
}

impl Feed {
    fn tensor(&self, start: usize, rows: Option<usize>) -> Result<SessionInputValue<'static>> {
        let mut dims = self.shape.clone();
        let data = if let Some(n) = rows {
            let stride = self.bytes.len() / dims[0];
            dims[0] = n;
            &self.bytes[start * stride..(start + n) * stride]
        } else {
            self.bytes.as_slice()
        };
        match self.dtype {
            Uint8 => Ok(Tensor::from_array((dims, data.to_vec()))?.into()),
            Float32 => {
                let values: Vec<_> = data
                    .chunks_exact(4)
                    .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
                    .collect();
                Ok(Tensor::from_array((dims, values))?.into())
            }
            Int64 => {
                let values: Vec<_> = data
                    .chunks_exact(8)
                    .map(|b| i64::from_le_bytes(b.try_into().unwrap()))
                    .collect();
                Ok(Tensor::from_array((dims, values))?.into())
            }
        }
    }

    fn check(&self) -> Result<()> {
        let good = match self.dtype {
            Float32 => self
                .bytes
                .chunks_exact(4)
                .all(|v| f32::from_le_bytes(v.try_into().unwrap()).is_finite()),
            Uint8 => self
                .bytes
                .iter()
                .enumerate()
                .all(|(i, &v)| self.valid(i, i64::from(v))),
            Int64 => self
                .bytes
                .chunks_exact(8)
                .enumerate()
                .all(|(i, b)| self.valid(i, i64::from_le_bytes(b.try_into().unwrap()))),
        };
        ensure!(good, "牌局特征取值无效");
        Ok(())
    }

    fn valid(&self, index: usize, x: i64) -> bool {
        let max = match self.name {
            "hist_cards" => (1_i64 << 52) - 1,
            "action_cards" => 52, // Includes the empty slot.
            "hist_meta" => [1, 3, 8, 13, 4, 4, 127][index % 7],
            "actor_cards" => 13,
            _ => 1,
        };
        (0..=max).contains(&x)
    }
}

pub(super) struct Input {
    pub model: &'static Model,
    feeds: Vec<Feed>,
    batch: Option<(usize, usize)>,
}

impl Input {
    pub fn parse(payload: Value) -> Result<Self> {
        let mut req: Request = serde_json::from_value(payload).context("牌局模型请求格式错误")?;
        let model = MODELS
            .iter()
            .find(|m| m.name == req.model)
            .context("未知牌局模型")?;
        let contract = req.contract()?;
        ensure!(req.inputs.len() == contract.len(), "牌局张量数量不匹配");
        let mut feeds = Vec::with_capacity(contract.len());
        let mut total = 0usize;
        let mut batch = None;
        for (name, dtype, shape) in contract {
            let wire = req.inputs.remove(name).context("缺少牌局输入")?;
            ensure!(
                wire.dtype == dtype && wire.shape == shape,
                "牌局张量类型或维度不匹配"
            );
            // Only bounded dimensions from the contract participate in size math.
            let size = shape.iter().product::<usize>() * dtype.width();
            total += size;
            ensure!(
                total <= MAX_BYTES && wire.data.len() == size.div_ceil(3) * 4,
                "牌局张量大小不匹配"
            );
            let bytes = STANDARD.decode(wire.data).context("牌局张量编码无效")?;
            ensure!(bytes.len() == size, "牌局张量内容不完整");
            if name == "action_valid" {
                batch = Some((shape[0], shape[1]));
            }
            let feed = Feed {
                name,
                dtype,
                shape,
                bytes,
            };
            feed.check()?;
            feeds.push(feed);
        }
        Ok(Self { model, feeds, batch })
    }

    pub fn run(self, session: &mut Session, stop: &AtomicBool) -> Result<Value> {
        let (total, step) = self
            .batch
            .map(|(n, k)| (n, (PER_RUN_ACTIONS / k).max(1)))
            .unwrap_or((1, 1));
        let mut result: BTreeMap<String, (Vec<i64>, Vec<u8>)> = BTreeMap::new();
        let mut out_len = 0;
        for start in (0..total).step_by(step) {
            ensure!(!stop.load(Ordering::Acquire), "本局已结束");
            let rows = self.batch.map(|_| (total - start).min(step));
            let feeds = self
                .feeds
                .iter()
                .map(|f| Ok((f.name, f.tensor(start, rows)?)))
                .collect::<Result<Vec<_>>>()?;
            let outputs = session.run(feeds).context("本地出牌计算失败")?;
            for (name, value) in outputs.iter() {
                let (shape, data) = value
                    .try_extract_tensor::<f32>()
                    .context("牌局模型返回类型异常")?;
                out_len += data.len();
                ensure!(out_len <= 128 * 1024, "牌局模型返回超出上限");
                let entry = result
                    .entry(name.to_owned())
                    .or_insert_with(|| (shape.to_vec(), Vec::new()));
                if let Some((n, k)) = self.batch {
                    ensure!(
                        name == "action_logits" && **shape == [rows.unwrap() as i64, k as i64],
                        "推演结果维度错误"
                    );
                    entry.0[0] = n as i64;
                }
                for value in data {
                    entry.1.extend_from_slice(&value.to_le_bytes());
                }
            }
        }
        if result.is_empty() {
            bail!("牌局模型没有结果");
        }
        let outputs = result
            .into_iter()
            .map(|(name, (shape, bytes))| {
                (
                    name,
                    json!({"dtype":"float32","shape":shape,"data":STANDARD.encode(bytes)}),
                )
            })
            .collect::<Map<_, _>>();
        Ok(json!({"outputs":outputs}))
    }
}
