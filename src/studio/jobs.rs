//! One serial batch per studio. Each result is committed before the next
//! request. Closing the application never queues a paid restart.
use super::{
    prompts::{alpha_prompt, request},
    render::{self, Fault, Slot},
    store::{Draft, Store},
};
use anyhow::{Context, Result, bail};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread,
};

pub(super) struct Batch {
    pub draft: Draft,
    pub slots: Vec<Slot>,
    pub reference: Option<Vec<u8>>,
    pub alpha: bool,
    pub correction: String,
}

pub(super) enum Event {
    Calling(Slot),
    Photo(Box<(Draft, render::Asset)>),
    Saved(Slot),
    Done(Result<()>),
}

pub(super) struct Running {
    pub events: Receiver<Event>,
    pub current: Slot,
    pub total: usize,
    pub sent: usize,
    stop: Arc<AtomicBool>,
}

impl Running {
    pub fn photo(draft: Draft, bytes: Vec<u8>) -> Result<Self> {
        let (tx, events) = channel();
        thread::Builder::new()
            .name("litepet-reference".into())
            .spawn(move || {
                let result = render::source(&bytes).map(|photo| {
                    let _ = tx.send(Event::Photo(Box::new((draft, photo))));
                });
                let _ = tx.send(Event::Done(result));
            })
            .context("无法启动参考图处理")?;
        Ok(Self {
            events,
            current: Slot::source(),
            total: 0,
            sent: 0,
            stop: Arc::new(AtomicBool::new(false)),
        })
    }
    pub fn begin<F>(path: PathBuf, batch: Batch, draw: F) -> Result<Self>
    where
        F: FnMut(&str, Option<&[u8]>, bool) -> Result<Vec<u8>> + Send + 'static,
    {
        let current = *batch.slots.first().context("没有待生成的内容")?;
        let total = batch.slots.len();
        let stop = Arc::new(AtomicBool::new(false));
        let cancelled = stop.clone();
        let (tx, events) = channel();
        thread::Builder::new()
            .name("litepet-studio".into())
            .spawn(move || {
                let result = run(path, batch, draw, &cancelled, &tx);
                let _ = tx.send(Event::Done(result));
            })
            .context("无法启动生图任务")?;
        Ok(Self {
            events,
            current,
            total,
            sent: 0,
            stop,
        })
    }
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Release)
    }
    pub fn stopping(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop()
    }
}

fn run<F>(path: PathBuf, batch: Batch, mut draw: F, stop: &AtomicBool, tx: &Sender<Event>) -> Result<()>
where
    F: FnMut(&str, Option<&[u8]>, bool) -> Result<Vec<u8>>,
{
    let db = Store::open(&path)?;
    let id = batch.draft.id;
    for slot in batch.slots {
        let prompt = if batch.alpha {
            alpha_prompt(slot.frames)
        } else {
            request(&batch.draft, slot, batch.reference.is_some(), &batch.correction)
        };
        if stop.load(Ordering::Acquire) || tx.send(Event::Calling(slot)).is_err() {
            break;
        }
        let result = draw(&prompt, batch.reference.as_deref(), slot.frames > 1)
            .map_err(Fault::transport)
            .and_then(|bytes| render::prepare(slot, bytes));
        let problem = match result {
            Ok(asset) => {
                db.accept(id, slot, asset)?;
                None
            }
            Err(fault) => {
                let msg = fault.error.clone();
                db.reject(id, slot, fault)?;
                Some(msg)
            }
        };
        if tx.send(Event::Saved(slot)).is_err() {
            break;
        }
        if let Some(problem) = problem {
            bail!("{} · {problem}", slot.label());
        }
    }
    Ok(())
}
