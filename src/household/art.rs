//! Generated pictures and disposable animation caches live inside one pet's
//! folder. Only validated, internally named PNGs can become references.
use super::member::Member;
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{RgbaImage, imageops};
use litepet_core::art::{self, Clip, H, W};
use std::{
    collections::{HashMap, VecDeque},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

fn path(dir: &Path, id: &str, asset: &str, kind: &str) -> Result<PathBuf> {
    ensure!(
        id.len() == 32
            && id.bytes().all(|b| b.is_ascii_hexdigit())
            && !asset.is_empty()
            && asset.len() <= 60
            && asset
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_'),
        "小伙伴图片标识无效"
    );
    Ok(dir.join("companions").join(id).join(format!("{asset}{kind}.png")))
}

fn read(path: &Path) -> Result<Vec<u8>> {
    ensure!(
        fs::metadata(path)?.len() <= art::MAX_FILE as u64,
        "小伙伴图片过大"
    );
    Ok(fs::read(path)?)
}

fn write(target: &Path, bytes: &[u8]) -> Result<()> {
    let parent = target.parent().context("找不到小伙伴目录")?;
    fs::create_dir_all(parent)?;
    let tmp = target.with_extension("tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(tmp, target)?;
    Ok(())
}

fn original(dir: &Path, id: &str, asset: &str) -> Result<Vec<u8>> {
    let data = read(&path(dir, id, asset, "")?).context("小伙伴的参考图不在本机")?;
    ensure!(data.starts_with(b"\x89PNG\r\n\x1a\n"), "小伙伴的参考图格式无效");
    let source = art::decode(&data)?;
    art::transparent(&source)?;
    Ok(data)
}

pub(super) fn reference(dir: &Path, f: &Member, asset: &str) -> Result<Vec<u8>> {
    if let Ok(bytes) = original(dir, &f.id, asset) {
        return Ok(bytes);
    }
    // Recover identity from this same animal's local portrait/pose if it
    // outlives the full-resolution drawing. Never use the rejected sketch.
    let prefix = if asset == "adult-portrait" {
        "adult"
    } else {
        "young"
    };
    for key in std::iter::once(asset.to_owned())
        .chain(["idle", "move", "eat", "rest"].map(|pose| format!("{prefix}-{pose}")))
    {
        if f.has(&key)
            && let Ok(clip) = load(dir, f, &key)
        {
            return art::png(&clip.frame(0));
        }
    }
    bail!("找不到小伙伴的参考图，请检查本机图片。")
}

fn fit(im: &RgbaImage, n: u32) -> Result<RgbaImage> {
    ensure!(im.pixels().any(|p| p[3] >= 220), "小伙伴的身体需要清晰、不透明");
    let mut spans = Vec::new();
    let mut span: Option<(u32, u32, u32)> = None;
    for x in 0..=im.width() {
        let col = if x == im.width() {
            None
        } else {
            let mut ys = (0..im.height()).filter(|y| im.get_pixel(x, *y)[3] > 24);
            ys.next().map(|top| (top, ys.next_back().unwrap_or(top) + 1))
        };
        match (span, col) {
            (Some((x0, t, b)), Some((u, v))) => span = Some((x0, t.min(u), b.max(v))),
            (None, Some((t, b))) => span = Some((x, t, b)),
            (Some((x0, t, b)), None) => {
                if (x - x0).max(b - t) >= 96 {
                    spans.push((x0, x))
                }
                span = None;
            }
            _ => {}
        }
    }
    ensure!(
        spans.len() >= n as usize,
        "需要 {n} 个清晰分开的姿势，每个姿势至少一边达到 96 像素"
    );
    if n == 1 {
        ensure!(spans.len() == 1, "小像需要一只完整的小伙伴")
    }
    art::fit_strip(im, n, false)
}

/// The preview path only runs on an opaque, almost perfectly flat matte.
/// It removes edge-connected pixels so white markings inside the outline
/// remain intact. The owner must review it before it can be used.
fn matte(im: &RgbaImage) -> Option<RgbaImage> {
    let (w, h) = im.dimensions();
    if w < 96 || h < 96 || im.pixels().any(|p| p[3] < 250) {
        return None;
    }
    let bg = im.get_pixel(0, 0);
    let matches = |p: &image::Rgba<u8>| p.0[..3].iter().zip(&bg.0[..3]).all(|(c, d)| c.abs_diff(*d) <= 15);
    if !(0..w).all(|x| matches(im.get_pixel(x, 0)) && matches(im.get_pixel(x, h - 1)))
        || !(0..h).all(|y| matches(im.get_pixel(0, y)) && matches(im.get_pixel(w - 1, y)))
    {
        return None;
    }
    let mut out = im.clone();
    let mut queue = VecDeque::from([(0u32, 0u32)]);
    out.get_pixel_mut(0, 0)[3] = 0;
    while let Some((x, y)) = queue.pop_front() {
        for (u, v) in [
            (x.saturating_sub(1), y),
            (x + 1, y),
            (x, y.saturating_sub(1)),
            (x, y + 1),
        ] {
            if u >= w || v >= h {
                continue;
            }
            let p = out.get_pixel_mut(u, v);
            if p[3] > 0 && matches(p) {
                p[3] = 0;
                queue.push_back((u, v));
            }
        }
    }
    Some(out)
}

fn thumb(im: &RgbaImage) -> Result<Vec<u8>> {
    let scale = (512. / im.width() as f32).min(142. / im.height() as f32).min(1.);
    let preview = imageops::thumbnail(
        im,
        (im.width() as f32 * scale).round() as u32,
        (im.height() as f32 * scale).round() as u32,
    );
    art::png(&preview)
}

pub(super) fn preview(dir: &Path, id: &str, asset: &str, candidate: bool) -> Option<String> {
    let kind = if candidate { ".proposal-thumb" } else { ".thumb" };
    let file = path(dir, id, asset, kind).ok()?;
    let bytes = read(&file).ok().or_else(|| {
        let source = if candidate { ".proposal" } else { ".clip" };
        let im = art::decode(&read(&path(dir, id, asset, source).ok()?).ok()?).ok()?;
        let data = thumb(&im).ok()?;
        write(&file, &data).ok()?;
        Some(data)
    })?;
    (bytes.len() <= 512 * 1024 && bytes.starts_with(b"\x89PNG\r\n\x1a\n"))
        .then(|| format!("data:image/png;base64,{}", STANDARD.encode(bytes)))
}

pub(super) enum Prepared {
    Ready {
        original: Vec<u8>,
        clip: Vec<u8>,
        thumbnail: Vec<u8>,
    },
    Review {
        source: Vec<u8>,
        proposal: Vec<u8>,
        preview: Vec<u8>,
    },
}

fn encode(im: &RgbaImage) -> Result<Vec<u8>> {
    let data = art::png(im)?;
    ensure!(data.len() <= art::MAX_FILE, "处理后的图片过大");
    Ok(data)
}

impl Prepared {
    fn ready(source: &RgbaImage, strip: &RgbaImage) -> Result<Self> {
        Ok(Self::Ready {
            original: encode(source)?,
            clip: encode(strip)?,
            thumbnail: thumb(&imageops::crop_imm(strip, 0, 0, W, H).to_image())?,
        })
    }

    pub fn persist(self, dir: &Path, f: &mut Member, key: &str) -> Result<()> {
        let file = |suffix| path(dir, &f.id, key, suffix);
        match self {
            Self::Ready {
                original,
                clip,
                thumbnail,
            } => {
                write(&file(".thumb")?, &thumbnail)?;
                write(&file(".clip")?, &clip)?;
                // The original is the completion marker used after an interrupted save.
                write(&file("")?, &original)
            }
            Self::Review {
                source,
                proposal,
                preview,
            } => {
                write(&file(".source")?, &source)?;
                write(&file(".proposal")?, &proposal)?;
                write(&file(".proposal-thumb")?, &preview)?;
                f.candidate = Some(key.into());
                bail!("模型返回了纯色背景。请检查透明预览，确认四肢和轮廓完整。")
            }
        }
    }
}

#[cfg(test)]
pub(super) fn receive(dir: &Path, f: &mut Member, key: &str, bytes: &[u8]) -> Result<()> {
    prepare(bytes, f.frames_for(key))?.persist(dir, f, key)
}

pub(super) fn prepare(bytes: &[u8], frames: u32) -> Result<Prepared> {
    let source = art::decode(bytes)?;
    if art::transparent(&source).is_err() {
        if let Some(proposal) = matte(&source)
            && let Ok(strip) = fit(&proposal, frames)
        {
            return Ok(Prepared::Review {
                source: encode(&source)?,
                proposal: encode(&proposal)?,
                preview: thumb(&strip)?,
            });
        }
        bail!("需要透明背景，请确认生图模型支持透明 PNG 或更换模型后重试。")
    }
    let strip = fit(&source, frames)?;
    Prepared::ready(&source, &strip)
}

pub(super) fn approve(dir: &Path, f: &mut Member, key: &str) -> Result<()> {
    ensure!(
        f.candidate.as_deref() == Some(key) && f.missing().as_deref() == Some(key),
        "预览已失效"
    );
    let proposal = art::decode(&read(&path(dir, &f.id, key, ".proposal")?)?)?;
    let strip = fit(&proposal, f.frames_for(key))?;
    Prepared::ready(&proposal, &strip)?.persist(dir, f, key)
}

fn load(dir: &Path, f: &Member, key: &str) -> Result<Clip> {
    let n = f.frames_for(key);
    ensure!((1..=8).contains(&n), "小伙伴的动作帧数无效");
    let file = path(dir, &f.id, key, ".clip")?;
    let strip = if let Some(im) = read(&file)
        .ok()
        .and_then(|bytes| art::decode(&bytes).ok())
        .filter(|im| {
            im.dimensions() == (W * n, H)
                && art::transparent(im).is_ok()
                && (0..n).all(|i| {
                    imageops::crop_imm(im, i * W, 0, W, H)
                        .to_image()
                        .pixels()
                        .any(|p| p[3] >= 100)
                })
        }) {
        im
    } else {
        let original = art::decode(&read(&path(dir, &f.id, key, "")?)?)?;
        let strip = fit(&original, n)?;
        write(&file, &art::png(&strip)?)?;
        strip
    };
    Ok(Clip {
        label: key.into(),
        strip: strip.into(),
    })
}

pub(super) fn saved(dir: &Path, f: &Member, asset: &str) -> bool {
    path(dir, &f.id, asset, "").is_ok_and(|p| p.is_file()) && load(dir, f, asset).is_ok()
}

#[derive(Clone, Debug)]
struct Sprite {
    clip: Arc<RgbaImage>,
    sample: RgbaImage,
    reverse: bool,
}

impl Sprite {
    fn from(clip: Clip) -> Self {
        let mut sample = imageops::resize(&clip.frame(0), 20, 20, imageops::FilterType::Triangle);
        for p in sample.pixels_mut() {
            let alpha = u16::from(p[3]);
            for channel in &mut p.0[..3] {
                *channel = (u16::from(*channel) * alpha / 255) as u8;
            }
        }
        Self {
            clip: clip.strip.into_pixels(),
            sample,
            reverse: false,
        }
    }

    fn orient(&mut self, gait: &RgbaImage) {
        let mut direct = 0u32;
        let mut flipped = 0u32;
        for (x, y, p) in gait.enumerate_pixels() {
            let difference = |q: &image::Rgba<u8>| -> u32 {
                p.0.iter().zip(q.0).map(|(a, b)| u32::from(a.abs_diff(b))).sum()
            };
            direct += difference(self.sample.get_pixel(x, y));
            flipped += difference(self.sample.get_pixel(gait.width() - 1 - x, y));
        }
        self.reverse = flipped * 100 < direct * 96;
    }

    fn frame(&self, i: u32, left: bool) -> RgbaImage {
        let n = self.clip.width() / W;
        let mut image = imageops::crop_imm(&*self.clip, (i % n) * W, 0, W, H).to_image();
        if left ^ self.reverse {
            imageops::flip_horizontal_in_place(&mut image);
        }
        image
    }
}

#[derive(Clone, Default, Debug)]
pub(super) struct Cache(HashMap<String, HashMap<String, Option<Sprite>>>);

impl Cache {
    pub fn invalidate(&mut self, id: &str) {
        self.0.remove(id);
    }

    pub fn missing(&self, f: &Member) -> bool {
        self.0.get(&f.id).is_some_and(|entries| {
            entries.iter().any(|(key, asset)| {
                asset.is_none() && key.starts_with(f.prefix()) && !key.ends_with("-portrait")
            })
        })
    }

    pub fn recover(&mut self, dir: &Path, f: &mut Member) -> Result<()> {
        ensure!(
            f.living() && f.reserved.is_none() && f.missing().is_none(),
            "请等当前绘图结束后再检查"
        );
        let prefix = f.prefix();
        let broken = f
            .drawings
            .iter()
            .find(|key| key.starts_with(prefix) && !key.ends_with("-portrait") && load(dir, f, key).is_err())
            .cloned();
        self.invalidate(&f.id);
        if let Some(key) = broken {
            f.drawings.retain(|k| *k != key);
            f.error = Some("小伙伴的动作图片已损坏。可以单独补画这张图片。".into());
        }
        Ok(())
    }

    pub fn frame(&mut self, dir: &Path, f: &Member, pose: &str, i: u32, left: bool) -> Option<RgbaImage> {
        let prefix = f.prefix();
        let gait = format!("{prefix}-move");
        let sprites = self.0.entry(f.id.clone()).or_default();
        let key = if f.lessons.contains_key(pose) {
            format!("{prefix}-trick-{pose}")
        } else {
            format!("{prefix}-{pose}")
        };
        let portrait = if prefix == "adult" {
            "adult-portrait".to_owned()
        } else {
            format!("look-{}", f.chosen)
        };
        if f.has(&gait) && !sprites.contains_key(&gait) {
            sprites.insert(gait.clone(), load(dir, f, &gait).ok().map(Sprite::from));
        }
        for asset in [
            key,
            format!("{prefix}-idle"),
            gait.clone(),
            portrait,
            format!("{prefix}-rest"),
        ] {
            if !f.has(&asset) {
                continue;
            }
            if !sprites.contains_key(&asset) {
                let mut sprite = load(dir, f, &asset).ok().map(Sprite::from);
                if let (Some(s), Some(Some(moving))) = (&mut sprite, sprites.get(&gait)) {
                    s.orient(&moving.sample);
                }
                sprites.insert(asset.clone(), sprite);
            }
            if let Some(Some(s)) = sprites.get(&asset) {
                return Some(s.frame(i, left));
            }
        }
        None
    }
}
