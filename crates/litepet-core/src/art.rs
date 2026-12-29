//! Image validation and registration. Public input never takes the legacy
//! guide-removal path used at build time for the bundled character.
use anyhow::{Context, Result, bail, ensure};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, RgbaImage, imageops};
use std::{collections::BTreeMap, io::Cursor};

mod strip;
pub use strip::Strip;

pub const W: u32 = 192;
pub const H: u32 = 208;
pub const MAX_FILE: usize = 20 * 1024 * 1024;
pub const ATLAS: [(&str, &str, u32); 9] = [
    ("idle", "待机", 6),
    ("right", "向右跑", 8),
    ("left", "向左跑", 8),
    ("wave", "打招呼", 4),
    ("jump", "跳跃", 5),
    ("failed", "失落", 8),
    ("waiting", "等待", 6),
    ("think", "思考", 6),
    ("review", "检查", 6),
];
pub const LOOK: &str = "look";

pub fn decode(bytes: &[u8]) -> Result<RgbaImage> {
    ensure!(bytes.len() <= MAX_FILE, "图片不能超过 20 MB");
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    ensure!(
        matches!(
            reader.format(),
            Some(ImageFormat::Png | ImageFormat::WebP | ImageFormat::Jpeg)
        ),
        "请选择 PNG、WebP 或 JPEG 图片"
    );
    let mut limits = Limits::default();
    limits.max_image_width = Some(6144);
    limits.max_image_height = Some(6144);
    limits.max_alloc = Some(112 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().context("图片损坏或尺寸过大")?;
    let orientation = decoder.orientation()?;
    let mut decoded = DynamicImage::from_decoder(decoder).context("图片损坏或尺寸过大")?;
    decoded.apply_orientation(orientation);
    ensure!(
        decoded.width().saturating_mul(decoded.height()) <= 16_777_216,
        "图片像素过多"
    );
    Ok(decoded.into_rgba8())
}

pub fn png(image: &RgbaImage) -> Result<Vec<u8>> {
    let mut data = Cursor::new(Vec::new());
    image.write_to(&mut data, ImageFormat::Png)?;
    Ok(data.into_inner())
}

pub fn webp(image: &RgbaImage) -> Result<Vec<u8>> {
    let mut data = Cursor::new(Vec::new());
    image.write_to(&mut data, ImageFormat::WebP)?;
    Ok(data.into_inner())
}

pub fn transparent(im: &RgbaImage) -> Result<()> {
    let (w, h) = im.dimensions();
    ensure!(w >= 24 && h >= 24, "图片尺寸太小");
    let clear = im.pixels().filter(|p| p[3] == 0).count();
    let solid = im.pixels().filter(|p| p[3] >= 100).count();
    let corners = [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)];
    ensure!(solid >= 100, "图片中没有可见的角色");
    ensure!(
        clear > w as usize * h as usize / 20 && corners.iter().all(|&(x, y)| im.get_pixel(x, y)[3] <= 16),
        "未检测到透明背景，请使用带透明通道的 PNG 或 WebP。"
    );
    Ok(())
}

#[derive(Debug, Clone, Copy)]
struct Bounds {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}
fn bounds(im: &RgbaImage, x0: u32, x1: u32) -> Result<Bounds> {
    let (mut l, mut t, mut r, mut b) = (x1, im.height(), x0, 0u32);
    for x in x0..x1 {
        for y in 0..im.height() {
            if im.get_pixel(x, y)[3] > 24 {
                l = l.min(x);
                t = t.min(y);
                r = r.max(x + 1);
                b = b.max(y + 1)
            }
        }
    }
    ensure!(r > l + 3 && b > t + 3, "动画中有空白帧");
    Ok(Bounds {
        x: l,
        y: t,
        w: r - l,
        h: b - t,
    })
}

/// Keep the original alpha in high-contrast edges while resampling.
pub fn resize(image: &RgbaImage, w: u32, h: u32) -> RgbaImage {
    if image.dimensions() == (w, h) {
        return image.clone();
    }
    let mut src = image.clone();
    for p in src.pixels_mut() {
        let a = u32::from(p[3]);
        for c in &mut p.0[..3] {
            *c = ((u32::from(*c) * a + 127) / 255) as u8
        }
    }
    let mut out = imageops::resize(&src, w, h, imageops::FilterType::Lanczos3);
    for p in out.pixels_mut() {
        let a = u32::from(p[3]);
        if a > 0 {
            for c in &mut p.0[..3] {
                *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8
            }
        }
    }
    out
}

/// Gaps between silhouettes define the frames. Never bisect a limb to meet a count.
pub fn fit_strip(im: &RgbaImage, n: u32, jump: bool) -> Result<RgbaImage> {
    transparent(im)?;
    ensure!((1..=8).contains(&n), "动作需要 1 至 8 帧");
    let mut runs = Vec::new();
    let mut start = None;
    for x in 0..=im.width() {
        let painted = x < im.width() && (0..im.height()).any(|y| im.get_pixel(x, y)[3] > 24);
        if painted {
            start.get_or_insert(x);
        } else if let Some(lo) = start.take() {
            runs.push((lo, x))
        }
    }
    if n == 1 {
        runs = vec![(0, im.width())];
    }
    // Ignore isolated flecks. Join small gaps inside a pose only if they
    // are materially smaller than the gaps between whole characters.
    let noise = (im.width() / n / 80).max(2);
    runs.retain(|(a, b)| b - a >= noise);
    while runs.len() > n as usize {
        let (idx, gap) = runs
            .windows(2)
            .enumerate()
            .map(|(i, p)| (i, p[1].0 - p[0].1))
            .min_by_key(|p| p.1)
            .unwrap();
        if gap > im.width() / n / 15 {
            break;
        }
        runs[idx].1 = runs.remove(idx + 1).1;
    }
    ensure!(
        runs.len() == n as usize,
        "需要 {n} 个分开的姿势，检测到 {} 个。请检查间距。",
        runs.len()
    );
    let crops = runs
        .into_iter()
        .map(|(a, b)| bounds(im, a, b))
        .collect::<Result<Vec<_>>>()?;
    let max_w = crops.iter().map(|r| r.w).max().unwrap();
    let max_h = crops.iter().map(|r| r.h).max().unwrap();
    let feet = crops.iter().map(|r| r.y + r.h).max().unwrap();
    let span = feet - crops.iter().map(|r| r.y).min().unwrap();
    if jump {
        ensure!(
            crops.iter().any(|r| feet - (r.y + r.h) > max_h / 14),
            "跳跃动作缺少离地的帧"
        );
    }
    ensure!(
        crops.iter().all(|r| r.h * 3 >= max_h && r.w * 4 >= max_w),
        "动作中有残缺或过小的姿势"
    );
    let scale =
        (180. / max_w as f32)
            .min(166. / max_h as f32)
            .min(if jump { 193. / span as f32 } else { 1e4 });
    let mut strip = RgbaImage::new(W * n, H);
    for (i, b) in crops.iter().enumerate() {
        let crop = imageops::crop_imm(im, b.x, b.y, b.w, b.h).to_image();
        let w = ((b.w as f32 * scale).round() as u32).clamp(1, W);
        let h = ((b.h as f32 * scale).round() as u32).clamp(1, H);
        let lift = if jump {
            ((feet - b.y - b.h) as f32 * scale).round() as u32
        } else {
            0
        };
        let x = i as u32 * W + (W - w) / 2;
        imageops::replace(
            &mut strip,
            &resize(&crop, w, h),
            x.into(),
            H.saturating_sub(7 + h + lift).into(),
        );
    }
    Ok(strip)
}

#[derive(Clone)]
pub struct Clip {
    pub label: String,
    /// Base looks, active looks and HD workers share immutable pixel rows.
    /// A changed action replaces just its own row.
    pub strip: Strip,
}
impl Clip {
    pub fn len(&self) -> u32 {
        self.strip.frames()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn frame(&self, index: u32) -> RgbaImage {
        imageops::crop_imm(self.strip.as_ref(), index % self.len() * W, 0, W, H).to_image()
    }
}

#[derive(Clone, Default)]
pub struct Book(pub BTreeMap<String, Clip>);

impl Book {
    pub fn load(bytes: &[u8]) -> Result<Self> {
        Self::from_image(decode(bytes)?)
    }
    pub fn from_image(im: RgbaImage) -> Result<Self> {
        transparent(&im)?;
        let mut book = Book::default();
        if im.width() == W * 8 && [H * 9, H * 11].contains(&im.height()) {
            for (y, (name, label, frames)) in ATLAS.iter().enumerate() {
                let line = imageops::crop_imm(&im, 0, y as u32 * H, W * frames, H).to_image();
                book.insert(name, label, line)?;
                let first_blank = if y == 0 && im.height() == H * 11 {
                    7
                } else {
                    *frames
                };
                for x in first_blank..8 {
                    let blank = imageops::crop_imm(&im, x * W, y as u32 * H, W, H).to_image();
                    ensure!(
                        blank.pixels().all(|p| p[3] <= 16),
                        "图集第 {} 行的留白格有内容",
                        y + 1
                    );
                }
            }
            if im.height() == H * 11 {
                let neutral = imageops::crop_imm(&im, 6 * W, 0, W, H).to_image();
                if neutral.pixels().any(|p| p[3] > 24) {
                    book.insert("neutral", "正面", neutral)?;
                }
                let mut row = RgbaImage::new(W * 16, H);
                for y in 0..2 {
                    imageops::replace(
                        &mut row,
                        &imageops::crop_imm(&im, 0, (9 + y) * H, 8 * W, H).to_image(),
                        (8 * W * y).into(),
                        0,
                    );
                }
                book.insert(LOOK, "环顾", row)?;
            }
        } else {
            ensure!(
                im.width() < im.height() * 2,
                "请导入单人立绘或标准 8×9 / 8×11 动画图集"
            );
            let portrait = if im.dimensions() == (W, H) {
                im
            } else {
                fit_strip(&im, 1, false)?
            };
            book.insert("idle", "待机", portrait)?;
        }
        Ok(book)
    }
    pub fn insert(&mut self, id: &str, label: &str, strip: impl Into<Strip>) -> Result<()> {
        let strip = strip.into();
        ensure!(
            !id.is_empty()
                && id.len() <= 36
                && id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'),
            "动作标识无效"
        );
        ensure!(
            !label.trim().is_empty() && label.chars().count() <= 32,
            "动作名称长度无效"
        );
        let n = strip.width() / W;
        ensure!(
            strip.height() == H
                && strip.width() == W * n
                && ((1..=8).contains(&n) || (id == LOOK && n == 16)),
            "动作尺寸无效"
        );
        transparent(&strip)?;
        for i in 0..n {
            bounds(&strip, i * W, (i + 1) * W).with_context(|| format!("{label} 第 {} 帧为空", i + 1))?;
        }
        self.0.insert(
            id.into(),
            Clip {
                label: label.trim().into(),
                strip,
            },
        );
        Ok(())
    }
    pub fn first(&self) -> RgbaImage {
        self.0["idle"].frame(0)
    }
    pub fn actual(&self, id: &str) -> &str {
        self.0
            .get_key_value(id)
            .or_else(|| {
                let fallback = match id {
                    "held" | "sit" | "yawn" => "waiting",
                    "fall" | "dance" | "spin" => "jump",
                    "dizzy" => "failed",
                    "eat" | "stretch" => "wave",
                    "typing" => "think",
                    _ => "idle",
                };
                self.0.get_key_value(fallback)
            })
            .map(|(k, _)| k.as_str())
            .unwrap_or("idle")
    }
    pub fn atlas(&self) -> Result<RgbaImage> {
        let look = self.0.get(LOOK);
        let mut out = RgbaImage::new(W * 8, if look.is_some() { H * 11 } else { H * 9 });
        for (y, (id, label, n)) in ATLAS.iter().enumerate() {
            let Some(clip) = self.0.get(*id).filter(|c| c.len() == *n) else {
                bail!("请先补齐「{label}」的 {n} 帧动作")
            };
            imageops::replace(&mut out, clip.strip.as_ref(), 0, (y as i64) * i64::from(H));
        }
        if let Some(look) = look {
            ensure!(look.len() == 16, "缺少环顾方向");
            let neutral = self
                .0
                .get("neutral")
                .map(|c| c.frame(0))
                .unwrap_or_else(|| self.first());
            imageops::replace(&mut out, &neutral, (W * 6).into(), 0);
            for y in 0..2 {
                imageops::replace(
                    &mut out,
                    &imageops::crop_imm(look.strip.as_ref(), 8 * W * y, 0, 8 * W, H).to_image(),
                    0,
                    ((9 + y) * H).into(),
                )
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row() -> RgbaImage {
        let mut im = RgbaImage::new(340, 120);
        for (x, y, p) in im.enumerate_pixels_mut() {
            if ((14..95).contains(&x) && (21..112).contains(&y))
                || ((153..225).contains(&x) && (4..89).contains(&y))
                || ((246..332).contains(&x) && (22..112).contains(&y))
            {
                p.0 = [25, 50, 80, 240]
            }
        }
        im
    }
    #[test]
    fn cloned_looks_share_pixels_and_replacing_one_row_keeps_the_original() -> Result<()> {
        let mut base = Book::default();
        let original = fit_strip(&row(), 3, false)?;
        base.insert("idle", "待机", original)?;
        let mut outfit = base.clone();
        assert!(std::ptr::eq(
            base.0["idle"].strip.as_ref(),
            outfit.0["idle"].strip.as_ref()
        ));
        let edited = fit_strip(&row(), 3, true)?;
        outfit.insert("idle", "新造型", edited)?;
        assert_ne!(base.0["idle"].frame(1), outfit.0["idle"].frame(1));
        assert_eq!(base.0["idle"].label, "待机");
        Ok(())
    }
    #[test]
    fn jump_preserves_lift() {
        let r = fit_strip(&row(), 3, true).unwrap();
        let foot = |i| {
            let b = bounds(&r, i * W, (i + 1) * W).unwrap();
            b.y + b.h
        };
        assert!(foot(1) + 20 < foot(0));
        assert_eq!(foot(0), foot(2));
    }
    #[test]
    fn never_slice_or_key_out_an_invalid_input() {
        assert!(fit_strip(&row(), 4, false).is_err());
        let mut im = row();
        for p in im.pixels_mut() {
            p[3] = 255;
        }
        assert!(fit_strip(&im, 3, false).is_err());
    }
}
