//! Desktop organizer. Only a native enumeration can grant an item ID.
//! Scanning and Shell icon decoding are independent of the window thread.
mod actions;
mod create;
mod files;
pub(crate) mod layout;
mod locations;
mod portable;
mod shell;
pub(crate) mod style;
#[cfg(test)]
mod tests;

use anyhow::{Result, ensure};
use files::Entry;
use locations::Snapshot;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, Sender, SyncSender},
    },
    thread,
    time::{Duration, Instant},
};

const POLL: Duration = Duration::from_millis(250);
type Revision = (u64, u64);
struct Icon {
    stamp: Revision,
    uri: String,
}
enum Event {
    Scan(Result<Option<Snapshot>>),
    Icon(String, Icon),
    Notice(String),
    Adopt(portable::Portable),
}

pub struct Desk {
    isolated: bool,
    layout: layout::Store,
    current: Snapshot,
    index: BTreeMap<String, usize>,
    requests: Sender<bool>,
    painter: Option<Sender<(u64, Vec<Entry>)>>,
    epoch: Arc<AtomicU64>,
    send: SyncSender<Event>,
    recv: Receiver<Event>,
    icons: BTreeMap<String, Icon>,
    staged: Option<actions::Staged>,
    started: bool,
    busy: bool,
    again: bool,
    force: bool,
    next: Instant,
    error: String,
}

fn painter(send: SyncSender<Event>, epoch: Arc<AtomicU64>) -> Result<Sender<(u64, Vec<Entry>)>> {
    let (queue, jobs) = mpsc::channel::<(u64, Vec<Entry>)>();
    thread::Builder::new().name("desk-icons".into()).spawn(move || {
        for (batch, entries) in jobs {
            for e in entries {
                if epoch.load(Ordering::Acquire) != batch {
                    break;
                }
                if e.offline || e.verify().is_err() {
                    continue;
                }
                let Ok(uri) = shell::icon(&e.path, 64) else {
                    continue;
                };
                if uri.len() > 256 * 1024 || !uri.starts_with("data:image/png;base64,") {
                    continue;
                }
                let icon = Icon {
                    stamp: e.revision(),
                    uri,
                };
                if send.send(Event::Icon(e.id, icon)).is_err() {
                    return;
                }
            }
        }
    })?;
    Ok(queue)
}

impl Desk {
    pub fn open(home: &Path, folder: Option<PathBuf>) -> Result<Self> {
        ensure!(
            folder.as_ref().is_none_or(|p| p.is_absolute()),
            "测试目录必须为绝对路径"
        );
        let isolated = folder.is_some();
        let layout = layout::Store::open(home, folder.as_deref());
        let (requests, work) = mpsc::channel();
        let (send, recv) = mpsc::sync_channel(64);
        let epoch = Arc::new(AtomicU64::new(0));
        let painter = if isolated {
            None
        } else {
            Some(painter(send.clone(), epoch.clone())?)
        };
        let deliver = send.clone();
        thread::Builder::new().name("desk-scan".into()).spawn(move || {
            let mut scanner = locations::Scanner::new();
            for immediate in work {
                let scan = scanner.scan(folder.as_deref(), immediate);
                if deliver.send(Event::Scan(scan)).is_err() {
                    break;
                }
            }
        })?;
        Ok(Self {
            isolated,
            layout,
            current: Snapshot::default(),
            index: BTreeMap::new(),
            requests,
            painter,
            epoch,
            send,
            recv,
            icons: BTreeMap::new(),
            staged: None,
            started: false,
            busy: false,
            again: false,
            force: false,
            next: Instant::now(),
            error: String::new(),
        })
    }

    fn request(&mut self, force: bool) {
        self.force |= force;
        if self.busy {
            self.again = true;
        } else {
            self.busy = self.requests.send(true).is_ok();
        }
    }

    pub(crate) fn independent_styles(&self) -> Vec<(u64, &str)> {
        self.layout.independent_styles()
    }

    fn indexed(&self, id: &str) -> Option<&Entry> {
        self.index.get(id).and_then(|i| self.current.entries.get(*i))
    }

    fn items(&self) -> Value {
        json!({"items":self.current.entries.iter().map(|e|e.json(self.current.mine.as_ref())).collect::<Vec<_>>()})
    }

    fn start(&mut self) -> Vec<Value> {
        self.started = true;
        let mut messages = vec![self.layout.message()];
        if self.current.mine.is_some() {
            messages.push(self.items());
            let all: Vec<_> = self.icons.iter().collect();
            for batch in all.chunks(32) {
                let map: BTreeMap<_, _> = batch.iter().map(|(id, c)| (*id, &c.uri)).collect();
                messages.push(json!({"icons":map}));
            }
        }
        self.request(false);
        messages
    }

    fn changed(&mut self) -> Vec<Value> {
        let mut messages = self.layout.observe(&self.current.entries);
        messages.push(self.items());
        self.index = self
            .current
            .entries
            .iter()
            .enumerate()
            .map(|(i, e)| (e.id.clone(), i))
            .collect();
        self.icons.retain(|id, c| {
            self.index
                .get(id)
                .is_some_and(|i| self.current.entries[*i].revision() == c.stamp)
        });
        let Some(queue) = &self.painter else {
            return messages;
        };
        let pending = self
            .current
            .entries
            .iter()
            .filter(|e| !self.icons.contains_key(&e.id))
            .cloned()
            .collect();
        let token = self.epoch.fetch_add(1, Ordering::AcqRel) + 1;
        let _ = queue.send((token, pending));
        messages
    }

    fn scanned(&mut self, result: Result<Option<Snapshot>>, messages: &mut Vec<Value>, now: Instant) {
        self.busy = false;
        self.next = now + POLL;
        if std::mem::take(&mut self.again) {
            self.request(false);
            return;
        }
        match result {
            Ok(None) => {}
            Ok(Some(snapshot)) => {
                self.error.clear();
                if snapshot != self.current || self.force {
                    self.current = snapshot;
                    self.force = false;
                    messages.extend(self.changed());
                }
            }
            Err(e) => {
                let error = e.to_string();
                if self.error != error || self.force {
                    messages.push(json!({"toast":error}));
                }
                self.error = error;
                self.force = false;
            }
        }
    }

    pub fn tick(&mut self, now: Instant) -> Vec<Value> {
        let mut messages = Vec::new();
        if !self.started {
            return messages;
        }
        let mut batch = BTreeMap::new();
        for _ in 0..24 {
            let Ok(event) = self.recv.try_recv() else { break };
            match event {
                Event::Scan(result) => self.scanned(result, &mut messages, now),
                Event::Notice(text) => messages.push(json!({"toast":text})),
                Event::Adopt(file) => match self.adopt(&file) {
                    Ok(message) => messages.push(message),
                    Err(e) => messages.push(json!({"toast":e.to_string()})),
                },
                Event::Icon(id, icon) => {
                    if self.indexed(&id).is_none_or(|e| e.revision() != icon.stamp) {
                        continue;
                    }
                    batch.insert(id.clone(), icon.uri.clone());
                    if self.icons.len() < 768 {
                        self.icons.insert(id, icon);
                    }
                }
            }
        }
        if !batch.is_empty() {
            messages.push(json!({"icons":batch}));
        }
        if !self.busy && now >= self.next {
            if !self.isolated && self.staged.is_some() && self.expire_staged(shell::clipboard_sequence()) {
                messages.push(json!({"cut":[]}));
            }
            self.busy = self.requests.send(false).is_ok();
        }
        messages
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        self.epoch.fetch_add(1, Ordering::AcqRel);
    }
}
