//! The profile determines a single deterministic list of required assets.
//! Incoming blocks carry bytes only, never destination names.
use super::{Motion, Reader, Writer, local};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{ImageFormat, ImageReader, Limits, RgbaImage};
use litepet_core::art::{self, Book, H, W};
use serde_json::Value;
use std::{
    borrow::Cow,
    collections::BTreeMap,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

const GAME_LIMIT: usize = 512 * 1024;

pub(super) fn token(s: &str, n: usize) -> bool {
    s.len() == n
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn image(bytes: &[u8], format: ImageFormat, w: u32, h: u32) -> Result<RgbaImage> {
    let mut source = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(w);
    limits.max_image_height = Some(h);
    limits.max_alloc = Some(if h == H {
        16 * 1024 * 1024
    } else {
        112 * 1024 * 1024
    });
    source.limits(limits);
    let decoded = source.decode().context("备份图片损坏或尺寸过大")?;
    ensure!(
        decoded.width().saturating_mul(decoded.height()) <= 16_777_216,
        "备份图片像素过多"
    );
    Ok(decoded.into_rgba8())
}

pub(super) fn strip(bytes: &[u8], frames: u32, format: ImageFormat) -> Result<RgbaImage> {
    ensure!((1..=8).contains(&frames) || frames == 16, "动作帧数无效");
    let strip = image(bytes, format, W * frames, H)?;
    ensure!(strip.dimensions() == (W * frames, H), "备份里的动作帧数不匹配");
    Ok(strip)
}

enum Asset {
    Evolution(Motion, Option<usize>),
    Companion(u32),
    Picture,
    Game,
}
impl Asset {
    fn limit(&self) -> usize {
        match self {
            Self::Game => GAME_LIMIT,
            _ => art::MAX_FILE,
        }
    }

    fn check<'a>(
        &self,
        data: &'a [u8],
        mut target: Option<&mut Value>,
        pixels: &mut u64,
    ) -> Result<Cow<'a, [u8]>> {
        let mut book = Book::default();
        let im = match self {
            Self::Game => {
                let text = std::str::from_utf8(data).context("游戏文件编码无效")?;
                crate::games::validate_backup_page(text)?;
                return Ok(Cow::Borrowed(data));
            }
            Self::Picture => {
                let im = image(data, ImageFormat::Png, 6144, 6144)?;
                art::transparent(&im)?;
                im
            }
            Self::Companion(frames) => {
                book.insert("idle", "小伙伴", strip(data, *frames, ImageFormat::Png)?)?;
                std::sync::Arc::unwrap_or_clone(
                    book.0
                        .remove("idle")
                        .context("小伙伴动作无效")?
                        .strip
                        .into_pixels(),
                )
            }
            Self::Evolution(row, index) => {
                book.insert(&row.id, &row.label, strip(data, row.frames, ImageFormat::WebP)?)?;
                if let (Some(i), Some(profile)) = (index, target.as_mut()) {
                    let thumb = art::resize(&book.first(), 64, H * 64 / W);
                    let data = STANDARD.encode(art::webp(&thumb)?);
                    profile["evolution"]["looks"][*i]["thumb"] =
                        format!("data:image/webp;base64,{data}").into();
                }
                std::sync::Arc::unwrap_or_clone(
                    book.0
                        .remove(&row.id)
                        .context("造型动作无效")?
                        .strip
                        .into_pixels(),
                )
            }
        };
        *pixels += u64::from(im.width()) * u64::from(im.height());
        ensure!(*pixels <= 384 * 1024 * 1024, "备份图片总像素过多");
        if target.is_none() {
            return Ok(Cow::Borrowed(data));
        }
        // Re-encode every picture before it can become a model reference.
        let bytes = if matches!(self, Self::Evolution(..)) {
            art::webp(&im)?
        } else {
            art::png(&im)?
        };
        ensure!(bytes.len() <= self.limit(), "恢复后的图片过大");
        Ok(Cow::Owned(bytes))
    }
}

#[derive(Default)]
pub(super) struct Inventory(BTreeMap<String, Asset>);

impl Inventory {
    fn add(&mut self, name: String, asset: Asset) -> Result<()> {
        ensure!(
            self.0.len() < 1024 && self.0.insert(name, asset).is_none(),
            "备份资源过多或重复"
        );
        Ok(())
    }
    pub fn motion(&mut self, blob: &str, row: Motion, thumb: Option<usize>) -> Result<()> {
        ensure!(
            token(blob, 32) && (thumb.is_none() || row.id == "idle"),
            "造型资源编号无效"
        );
        self.add(format!("evolution/{blob}.webp"), Asset::Evolution(row, thumb))
    }
    pub fn companion(&mut self, id: &str, key: &str, frames: u32, proposal: bool) -> Result<()> {
        ensure!(
            token(id, 32)
                && (1..=60).contains(&key.len())
                && key
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_')),
            "小伙伴资源编号无效"
        );
        let path = format!("companions/{id}/{key}");
        if proposal {
            return self.add(format!("{path}.proposal.png"), Asset::Picture);
        }
        self.add(format!("{path}.png"), Asset::Picture)?;
        self.add(format!("{path}.clip.png"), Asset::Companion(frames))
    }
    pub fn game(&mut self, id: &str, version: u32) -> Result<()> {
        ensure!(
            id.strip_prefix("g-").is_some_and(|s| token(s, 20)) && (1..u32::MAX).contains(&version),
            "自制游戏编号无效"
        );
        self.add(format!("games/{id}-{version}.html"), Asset::Game)
    }
    pub fn save(&self, dir: &Path, out: &mut Writer) -> Result<()> {
        let mut pixels = 0;
        for (key, asset) in &self.0 {
            let mut path = dir.to_owned();
            let mut parts = key.split('/').peekable();
            while let Some(part) = parts.next() {
                path.push(part);
                if parts.peek().is_some() {
                    local(&path, true)?;
                }
            }
            let max = asset.limit();
            ensure!(local(&path, false)?.len() <= max as u64, "本机宠物资源过大");
            let mut bytes = Vec::new();
            fs::File::open(path)?
                .take(max as u64 + 1)
                .read_to_end(&mut bytes)?;
            ensure!(bytes.len() <= max, "本机宠物资源过大");
            out.bytes(&asset.check(&bytes, None, &mut pixels)?, max)?;
        }
        Ok(())
    }
    pub fn install(&self, dir: &Path, reader: &mut Reader<'_>, profile: &mut Value) -> Result<()> {
        let mut pixels = 0;
        for (key, asset) in &self.0 {
            let data = asset.check(reader.bytes(asset.limit())?, Some(profile), &mut pixels)?;
            let file = dir.join(key);
            let parent = file.parent().context("无效的资源目录")?;
            fs::create_dir_all(parent)?;
            local(parent, true)?;
            let mut output = fs::File::create_new(file)?;
            output.write_all(&data)?;
            output.sync_data()?;
        }
        Ok(())
    }
}
