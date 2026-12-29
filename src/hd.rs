//! 2× desktop animation. The UI owns one Hd for each active book. A worker
//! publishes complete strips, so a missing row always falls back to the regular
//! artwork. Dropping the book stops the worker at the next frame.
#[path = "hd/cache.rs"]
mod cache;
#[path = "hd/model.rs"]
mod model;
#[path = "hd/runtime.rs"]
mod runtime;
pub(crate) use runtime::environment as onnx_environment;

use anyhow::{Context, Result, ensure};
use image::{RgbaImage, imageops};
use litepet_core::art::{ATLAS, Book, Clip, H, Strip, W};
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
};

pub const NOTICES: &str = concat!(
    "Real-ESRGAN · realesr-animevideov3\n\n",
    include_str!("../assets/hd/LICENSE-realesrgan"),
    "\n\nMicrosoft ONNX Runtime 1.31.1\n\n",
    include_str!("../assets/hd/LICENSE-onnxruntime"),
    "\n\n",
    include_str!("../assets/hd/ThirdPartyNotices-onnxruntime.txt")
);

const SCALE: u32 = 2;
const WIDTH: u32 = W * SCALE;
const HEIGHT: u32 = H * SCALE;

/// Only the factory look may use these trusted rows. A source build that
/// omits a replacement falls back to registering the original sheets.
pub fn factory_book(extras: &[(&str, &str, &[u8])]) -> Option<Book> {
    let mut book = Book::default();
    let main = ATLAS.iter().map(|&(id, label, _)| (id, label));
    for (id, label) in main.chain(extras.iter().map(|&(id, label, _)| (id, label))) {
        let row = cache::REDRAWN.iter().find(|entry| entry.id == id)?;
        let strip = Strip::bundled(row.bytes, row.frames);
        book.0.insert(
            id.into(),
            Clip {
                label: label.into(),
                strip,
            },
        );
    }
    Some(book)
}

/// Lossless, pre-registered 2× artwork for an unchanged animation. No user
/// cache, inference or file access is involved, including for panel previews.
pub fn bundled_webp(clip: &Clip) -> Option<&'static [u8]> {
    cache::Key::of(clip).bundled()
}

/// Verified artwork can reuse the original wall and ceiling contact points.
pub fn is_redrawn(id: &str, clip: &Clip) -> bool {
    if let Some(row) = cache::Redrawn::embedded(clip) {
        return row.id == id;
    }
    cache::REDRAWN
        .iter()
        .find(|entry| entry.id == id)
        .is_some_and(|entry| entry.matches(&clip.strip))
}

/// Apply registered replacements only to original rows before learned actions
/// or outfits are overlaid. A missing or already customized row stays as-is.
pub fn use_redrawn(book: &mut Book) -> Result<()> {
    for entry in cache::REDRAWN {
        let Some(clip) = book.0.get_mut(entry.id) else {
            continue;
        };
        if !entry.replaces(&clip.strip) {
            continue;
        }
        let row = litepet_core::art::decode(entry.bytes)?;
        ensure!(
            row.dimensions() == clip.strip.dimensions() && entry.matches(&row),
            "「{}」重绘动作素材校验失败",
            clip.label
        );
        clip.strip = row.into();
    }
    Ok(())
}

/// Called only on a display cache miss. A single decoded strip keeps the
/// resident cost below 5 MiB even for an eight-frame animation. The key is
/// the source pixels, so another outfit with the same move id cannot match.
#[derive(Default)]
pub struct FrameSource {
    bundled: Option<(cache::Key, RgbaImage)>,
}

impl FrameSource {
    pub fn frame(
        &mut self,
        hd: Option<&mut Hd>,
        id: &str,
        clip: &Clip,
        index: u32,
        target_width: u32,
    ) -> RgbaImage {
        if let Some(frame) = hd.and_then(|hd| hd.frame(id, index)) {
            self.bundled = None;
            return frame;
        }
        if target_width <= W {
            self.bundled = None;
            return clip.frame(index);
        }
        self.decode_row(cache::Key::of(clip), clip.len())
            .map_or_else(|| clip.frame(index), |row| crop_frame(row, index))
    }

    fn decode_row(&mut self, key: cache::Key, frames: u32) -> Option<&RgbaImage> {
        if self.bundled.as_ref().is_none_or(|(current, _)| current != &key) {
            self.bundled = key
                .bundled()
                .and_then(|bytes| cache::decode(bytes, frames))
                .map(|row| (key, row));
        }
        self.bundled.as_ref().map(|(_, row)| row)
    }
}

fn crop_frame(row: &RgbaImage, index: u32) -> RgbaImage {
    let x = index % (row.width() / WIDTH) * WIDTH;
    imageops::crop_imm(row, x, 0, WIDTH, HEIGHT).to_image()
}

enum Update {
    Bundled(String, cache::Key, u32),
    Ready(String, RgbaImage),
    Progress(u32),
    Failed(String),
}

pub struct Hd {
    // Registered HD art needs only an index and the one currently drawn row.
    // User-generated rows keep their asynchronous inference/cache path.
    registered: BTreeMap<String, (cache::Key, u32)>,
    active: FrameSource,
    strips: BTreeMap<String, RgbaImage>,
    updates: Receiver<Update>,
    cancelled: Arc<AtomicBool>,
    done: u32,
    total: u32,
    error: Option<String>,
}

impl Hd {
    /// Use an app-local cache directory shared by all pets. Restart after
    /// replacing the current book or editing its artwork.
    pub fn start(cache_root: &Path, book: &Book) -> Self {
        let dir = cache_root.join("hd");
        let book = book.clone();
        let total = book.0.values().map(Clip::len).sum();
        let (tx, updates) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = cancelled.clone();
        let job = thread::Builder::new().name("pet-hd".into()).spawn(move || {
            if let Err(err) = render(&dir, book, &tx, &stop) {
                let _ = tx.send(Update::Failed(err.to_string()));
            }
        });
        Self {
            registered: BTreeMap::new(),
            active: FrameSource::default(),
            strips: BTreeMap::new(),
            updates,
            cancelled,
            done: 0,
            total,
            error: job.err().map(|_| "无法启动高清处理，请稍后重试。".into()),
        }
    }

    /// Non-blocking. True when the display or progress indicator changed.
    pub fn poll(&mut self) -> bool {
        if self.done == self.total || self.error.is_some() {
            return false;
        }
        let mut changed = false;
        loop {
            match self.updates.try_recv() {
                Ok(Update::Bundled(id, key, frames)) => {
                    self.registered.insert(id, (key, frames));
                }
                Ok(Update::Ready(id, row)) => {
                    self.strips.insert(id, row);
                }
                Ok(Update::Progress(done)) => self.done = done,
                Ok(Update::Failed(error)) => self.error = Some(error),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    if self.done < self.total && self.error.is_none() {
                        self.error = Some("高清处理意外中断，请重新开启。".into());
                        changed = true;
                    }
                    break;
                }
            }
            changed = true;
        }
        changed
    }

    /// Pass Book::actual(id), just as for regular clips.
    fn strip(&mut self, id: &str) -> Option<&RgbaImage> {
        if let Some(&(key, n)) = self.registered.get(id) {
            return self.active.decode_row(key, n);
        }
        self.strips.get(id)
    }

    pub fn frame(&mut self, id: &str, index: u32) -> Option<RgbaImage> {
        Some(crop_frame(self.strip(id)?, index))
    }

    pub fn progress(&self) -> f32 {
        if self.total == 0 {
            1.
        } else {
            self.done as f32 / self.total as f32
        }
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }
}

impl Drop for Hd {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

fn render(dir: &Path, book: Book, tx: &Sender<Update>, stop: &AtomicBool) -> Result<()> {
    let check = || ensure_active(stop);
    let send = |update| tx.send(update).context("高清处理已停止");
    let mut done = 0;
    let mut clips: Vec<_> = book.0.into_iter().collect();
    clips.sort_by_key(|(id, _)| match id.as_str() {
        "idle" => 0,
        "right" | "left" => 1,
        "wave" | "waiting" => 2,
        _ => 3,
    });
    let mut pending = Vec::new();
    let cache = dir.join("animevideov3-2x-v1");
    for (id, clip) in clips {
        check()?;
        let key = cache::Key::of(&clip);
        if key.bundled().is_some() {
            done += clip.len();
            send(Update::Bundled(id, key, clip.len()))?;
            send(Update::Progress(done))?;
        } else if let Some(large) = key.load(&cache, clip.len()) {
            done += clip.len();
            send(Update::Ready(id, large))?;
            send(Update::Progress(done))?;
        } else {
            pending.push((id, clip, key));
        }
    }
    if pending.is_empty() {
        return Ok(());
    }

    // Several companions may request new drawings at once. Run only one CPU
    // session at a time, while other workers can still decode cached artwork.
    static INFERENCE: Mutex<()> = Mutex::new(());
    let _guard = INFERENCE.lock().unwrap_or_else(|e| e.into_inner());
    check()?;
    let mut session =
        runtime::session(dir).context("无法加载高清模型，请检查本地缓存目录的写入权限和可用空间。")?;
    for (id, clip, key) in pending {
        check()?;
        // Another companion may have finished this drawing while we waited.
        let row = if let Some(row) = key.load(&cache, clip.len()) {
            row
        } else {
            let mut row = RgbaImage::new(WIDTH * clip.len(), HEIGHT);
            for i in 0..clip.len() {
                check()?;
                let frame = model::frame(&mut session, &clip.frame(i)).context("此动作暂时无法高清显示。")?;
                imageops::replace(&mut row, &frame, (i * WIDTH).into(), 0);
                if i + 1 < clip.len() {
                    send(Update::Progress(done + i + 1))?;
                }
            }
            check()?;
            // Losing a disposable cache must not hide a completed drawing.
            let _ = key.save(&cache, &row);
            row
        };
        done += clip.len();
        send(Update::Ready(id, row))?;
        send(Update::Progress(done))?;
    }
    cache::prune(&cache);
    Ok(())
}

fn ensure_active(stop: &AtomicBool) -> Result<()> {
    ensure!(!stop.load(Ordering::Relaxed), "高清处理已停止");
    Ok(())
}

#[cfg(test)]
#[path = "hd/tests.rs"]
mod tests;
