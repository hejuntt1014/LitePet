//! Offline A3 inference. Only the currently active game owns a worker.
//! The UI moves JSON into a bounded queue; decoding, model loading and
//! predictions all happen on the worker, including after a session restart.
mod catalog;
mod tensors;

use anyhow::{Context, Result, ensure};
use catalog::Model;
use ort::session::{Session, builder::GraphOptimizationLevel};
use serde_json::Value;
use std::{
    cell::Cell,
    collections::HashMap,
    path::Path,
    ptr::null,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread,
    time::Duration,
};
use windows_sys::Win32::System::LibraryLoader::{
    FindResourceW, GetModuleHandleW, LoadResource, LockResource, SizeofResource,
};

type Reply = (u64, Result<Value>);
type Sessions = HashMap<&'static str, Session>;

pub(crate) struct Worker {
    requests: SyncSender<(u64, Value)>,
    results: Receiver<Reply>,
    pending: Cell<Option<u64>>,
    stopped: Arc<AtomicBool>,
}

impl Worker {
    /// The same app-local cache root as Hd::start. No model paths come from IPC.
    pub(crate) fn new(cache_root: &Path) -> Self {
        let (requests, jobs) = mpsc::sync_channel(1);
        let (tx, results) = mpsc::sync_channel(1);
        let stopped = Arc::new(AtomicBool::new(false));
        let stop = stopped.clone();
        let runtime_dir = cache_root.join("hd");
        // If spawning fails the receiver is dropped; submit reports it.
        let _ = thread::Builder::new().name("a3-inference".into()).spawn(move || {
            let mut sessions = Sessions::new();
            loop {
                let (id, payload) = match jobs.recv_timeout(Duration::from_secs(90)) {
                    Ok(job) => job,
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        sessions.clear();
                        continue;
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                };
                // A game can be closed and immediately reopened while the old
                // worker is still completing its last CPU call.
                static ACTIVE: Mutex<()> = Mutex::new(());
                let result = {
                    let _active = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
                    if stop.load(Ordering::Acquire) {
                        break;
                    }
                    evaluate(payload, &runtime_dir, &mut sessions, &stop)
                };
                if tx.send((id, result)).is_err() {
                    break;
                }
            }
        });
        Self {
            requests,
            results,
            pending: Cell::new(None),
            stopped,
        }
    }

    pub(crate) fn submit(&self, id: u64, payload: Value) -> Result<()> {
        ensure!(self.pending.get().is_none(), "上一手牌仍在计算中");
        self.requests
            .try_send((id, payload))
            .map_err(|_| anyhow::anyhow!("牌局计算线程不可用"))?;
        self.pending.set(Some(id));
        Ok(())
    }

    pub(crate) fn poll(&mut self) -> Option<Reply> {
        let id = self.pending.get()?;
        let reply = match self.results.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => (id, Err(anyhow::anyhow!("牌局计算已中断"))),
        };
        self.pending.set(None);
        Some(reply)
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release);
    }
}

fn evaluate(payload: Value, dir: &Path, sessions: &mut Sessions, stop: &AtomicBool) -> Result<Value> {
    let input = tensors::Input::parse(payload)?;
    let model = input.model;
    let session = match sessions.entry(model.name) {
        std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
        std::collections::hash_map::Entry::Vacant(e) => e.insert(open_model(dir, model)?),
    };
    let result = input.run(session, stop);
    if result.is_err() {
        sessions.remove(model.name);
    }
    result
}

fn open_model(dir: &Path, model: &Model) -> Result<Session> {
    let data = resource(model)?;
    let env = crate::hd::onnx_environment(dir).context("无法启动本地推理引擎")?;
    let threads = if model.name.ends_with("-batch") || model.name.ends_with("-critic") {
        2
    } else {
        1
    };
    Session::builder(env)
        .and_then(|builder| {
            Ok(builder
                .with_optimization_level(GraphOptimizationLevel::Level3)?
                .with_intra_threads(threads)?
                .with_inter_threads(1)?
                .with_intra_op_spinning(false)?
                .with_inter_op_spinning(false)?
                .with_memory_pattern(false)?)
        })
        .and_then(|mut builder| builder.commit_from_memory(data))
        .map_err(|e| anyhow::anyhow!("无法加载牌局模型 {}：{e}", model.name))
}

/// RT_RCDATA, MAKEINTRESOURCEW. The current executable stays loaded until
/// process exit, so its resource bytes outlive every session.
fn resource(model: &Model) -> Result<&'static [u8]> {
    let data = unsafe {
        let module = GetModuleHandleW(null());
        ensure!(!module.is_null(), "无法读取程序模块");
        let info = FindResourceW(module, model.resource as *const u16, 10usize as *const u16);
        ensure!(!info.is_null(), "缺少内置牌局模型 {}", model.name);
        let length = SizeofResource(module, info) as usize;
        ensure!(length == model.bytes, "牌局模型长度异常");
        let handle = LoadResource(module, info);
        ensure!(!handle.is_null(), "无法读取牌局模型");
        let ptr = LockResource(handle).cast::<u8>();
        ensure!(!ptr.is_null(), "无法访问牌局模型");
        std::slice::from_raw_parts(ptr, length)
    };
    ensure!(model.verify(data), "牌局模型校验失败");
    Ok(data)
}

#[cfg(test)]
pub(crate) mod tests;
