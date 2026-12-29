//! Local inference is a capability of the bundled A3 document only. The worker
//! lives in Session, so closing or replacing a game also detaches its results.
use super::Runtime;
use crate::a3_inference::Worker;
use serde_json::{Value, json};
use std::{
    path::Path,
    time::{Duration, Instant},
};

const MAX_ID: u64 = 9_007_199_254_740_991;
const LIMIT: Duration = Duration::from_secs(25);

pub(super) struct Table {
    engine: Worker,
    last: u64,
    running: Option<Instant>,
}

fn failure(session: &str, id: u64) -> Value {
    // Native failures can contain local cache paths. Keep those outside the frame.
    json!({"session":session,"id":id,"error":"本机牌手暂不可用，请稍后再试。"})
}

fn bounded(data: &Value) -> bool {
    let Some(model) = data["model"].as_str() else {
        return false;
    };
    let Some(inputs) = data["inputs"].as_object() else {
        return false;
    };
    (1..=32).contains(&model.len())
        && model
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && (1..=16).contains(&inputs.len())
        && inputs
            .values()
            .try_fold(0usize, |n, v| n.checked_add(v["data"].as_str()?.len()))
            .is_some_and(|n| n <= 23 * 1024 * 1024)
}

impl Runtime {
    pub fn infer(&mut self, cache: &Path, msg: &Value) -> Option<Value> {
        let session = self.session.as_mut()?;
        if session.game.id != "a3" || msg["session"] != session.key {
            return None;
        }
        let id = msg["id"].as_u64().filter(|n| (1..=MAX_ID).contains(n))?;
        let payload = &msg["payload"];
        if !bounded(payload) {
            return Some(failure(&session.key, id));
        }
        let table = session.table.get_or_insert_with(|| Table {
            engine: Worker::new(cache),
            last: 0,
            running: None,
        });
        if id <= table.last {
            return None;
        }
        if table.running.is_some() {
            return Some(failure(&session.key, id));
        }
        table.last = id;
        if table.engine.submit(id, payload.clone()).is_err() {
            return Some(failure(&session.key, id));
        }
        table.running = Some(Instant::now());
        None
    }

    pub fn inference_reply(&mut self) -> Option<Value> {
        let session = self.session.as_mut()?;
        let table = session.table.as_mut()?;
        let start = table.running?;
        if start.elapsed() > LIMIT {
            let id = table.last;
            session.table = None;
            return Some(failure(&session.key, id));
        }
        let (id, result) = table.engine.poll()?;
        if id != table.last {
            return None;
        }
        table.running = None;
        let Ok(mut response) = result else {
            return Some(failure(&session.key, id));
        };
        let outputs = response["outputs"].take();
        if !outputs.as_object().is_some_and(|o| {
            (1..=16).contains(&o.len())
                && o.values()
                    .try_fold(0usize, |n, v| n.checked_add(v["data"].as_str()?.len()))
                    .is_some_and(|n| n <= 1024 * 1024)
        }) {
            return Some(failure(&session.key, id));
        }
        let mut reply = json!({"session":session.key,"id":id});
        reply["outputs"] = outputs;
        Some(reply)
    }
}
