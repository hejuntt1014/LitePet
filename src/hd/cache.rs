use super::{HEIGHT, WIDTH};
use anyhow::Result;
use image::{ImageFormat, ImageReader, Limits, RgbaImage};
use litepet_core::art;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};
use uuid::Uuid;

pub(super) struct Redrawn {
    pub(super) id: &'static str,
    pub(super) frames: u32,
    pub(super) bytes: &'static [u8],
    original: [u8; 32],
    standard: [u8; 32],
    high: [u8; 32],
}

impl Redrawn {
    pub(super) fn embedded(clip: &art::Clip) -> Option<&'static Self> {
        let webp = clip.strip.encoded()?;
        REDRAWN
            .iter()
            .find(|r| std::ptr::eq(r.bytes, webp) && r.frames == clip.len())
    }

    pub(super) fn replaces(&self, row: &RgbaImage) -> bool {
        row.height() == super::H && Key::new(row).0 == self.original
    }

    pub(super) fn matches(&self, row: &RgbaImage) -> bool {
        match row.height() {
            super::H => Key::new(row).0 == self.standard,
            HEIGHT => Key::new(row).0 == self.high,
            _ => false,
        }
    }
}

include!(concat!(env!("OUT_DIR"), "/hd.rs"));

const BUDGET: u64 = 128 * 1024 * 1024;
const MAX_ROWS: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Key([u8; 32]);

impl Key {
    pub(super) fn of(clip: &art::Clip) -> Self {
        if let Some(art) = Redrawn::embedded(clip) {
            return Self(art.standard);
        }
        Self::new(&clip.strip)
    }

    pub(super) fn new(row: &RgbaImage) -> Self {
        Self(Sha256::digest(row.as_raw()).into())
    }

    pub(super) fn path(&self, dir: &Path) -> PathBuf {
        let name: String = self.0.iter().map(|b| format!("{b:02x}")).collect();
        dir.join(format!("{name}.webp"))
    }

    pub(super) fn bundled(&self) -> Option<&'static [u8]> {
        BUNDLED
            .iter()
            .find(|(hash, _)| *hash == self.0)
            .map(|(_, bytes)| *bytes)
    }

    pub(super) fn load(&self, dir: &Path, frames: u32) -> Option<RgbaImage> {
        if let Some(data) = self.bundled() {
            return decode(data, frames);
        }
        let mut file = File::open(self.path(dir)).ok()?.take(art::MAX_FILE as u64 + 1);
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).ok()?;
        if bytes.len() > art::MAX_FILE {
            return None;
        }
        let row = decode(&bytes, frames)?;
        // A valid WebP can still be missing an entire pose. An empty frame
        // would make the pet disappear until the next animation tick.
        let painted = (0..frames).all(|frame| {
            let x = frame * WIDTH;
            (0..HEIGHT).any(|y| (x..x + WIDTH).any(|col| row.get_pixel(col, y)[3] > 16))
        });
        painted.then_some(row)
    }

    pub(super) fn save(&self, dir: &Path, row: &RgbaImage) -> Result<()> {
        fs::create_dir_all(dir)?;
        write_atomically(&self.path(dir), &art::webp(row)?)?;
        Ok(())
    }
}

pub(super) fn decode(bytes: &[u8], frames: u32) -> Option<RgbaImage> {
    let (w, h) = (frames * WIDTH, HEIGHT);
    let mut limits = Limits::default();
    limits.max_image_width = Some(w);
    limits.max_image_height = Some(h);
    limits.max_alloc = Some(64 * 1024 * 1024);
    let mut reader = ImageReader::with_format(Cursor::new(bytes), ImageFormat::WebP);
    reader.limits(limits);
    let image = reader.decode().ok()?.into_rgba8();
    (image.dimensions() == (w, h)).then_some(image)
}

/// The temp file is a new file on the same volume, even across instances.
pub(super) fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension(format!("{}.tmp", Uuid::new_v4()));
    let mut file = File::create_new(&tmp)?;
    let result = file.write_all(bytes);
    drop(file);
    let result = result.and_then(|()| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

pub(super) fn prune(dir: &Path) {
    let Ok(files) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = files
        .filter_map(|entry| {
            let file = entry.ok()?;
            let path = file.path();
            let name = path.file_stem()?.to_str()?;
            if path.extension()? != "webp" || name.len() != 64 || !name.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return None;
            }
            let metadata = file.metadata().ok()?;
            if !metadata.is_file() {
                return None;
            }
            Some((metadata.modified().ok()?, metadata.len(), path))
        })
        .collect();
    entries.sort_by_key(|e| std::cmp::Reverse(e.0));
    let mut size = 0u64;
    for (i, (_, len, path)) in entries.into_iter().enumerate() {
        size = size.saturating_add(len);
        if size > BUDGET || i >= MAX_ROWS {
            let _ = fs::remove_file(path);
        }
    }
}
