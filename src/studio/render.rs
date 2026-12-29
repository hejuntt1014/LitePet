//! The inputs used by the worker and the artwork read back for adoption.
use super::{
    Adoption,
    store::{Draft, Records, Store},
};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{RgbaImage, imageops};
use litepet_core::art::{self, ATLAS, Book, H, LOOK, W};

pub(super) const SOURCE: &str = "source";
pub(super) const PORTRAIT: &str = "portrait";
const LOOK_ROWS: [(&str, &str, u32); 2] =
    [("look_a", "环顾 · 上到右下", 8), ("look_b", "环顾 · 下到左上", 8)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Slot {
    pub variant: usize,
    pub key: &'static str,
    pub label: &'static str,
    pub frames: u32,
}
impl Slot {
    pub fn source() -> Self {
        Self {
            variant: 0,
            key: SOURCE,
            label: "参考图",
            frames: 1,
        }
    }
    pub fn portrait(variant: usize) -> Self {
        Self {
            variant,
            key: PORTRAIT,
            label: "外观",
            frames: 1,
        }
    }
    pub fn label(&self) -> String {
        if self.key == PORTRAIT {
            format!("外观 {}", self.variant + 1)
        } else {
            self.label.into()
        }
    }
    pub fn rows(variant: usize, look: bool) -> impl Iterator<Item = Self> {
        ATLAS
            .into_iter()
            .chain(LOOK_ROWS.into_iter().take(if look { 2 } else { 0 }))
            .map(move |(key, label, frames)| Self {
                variant,
                key,
                label,
                frames,
            })
    }
    pub fn row(variant: usize, key: &str, look: bool) -> Result<Self> {
        Self::rows(variant, look)
            .find(|s| s.key == key)
            .context("请选择动作")
    }
}

pub(super) struct Asset {
    pub original: Option<Vec<u8>>,
    pub png: Vec<u8>,
    pub preview: String,
}

pub(super) struct Fault {
    pub error: String,
    pub original: Option<Vec<u8>>,
    pub preview: Option<String>,
    pub opaque: Option<bool>,
}
impl Fault {
    pub fn transport(e: anyhow::Error) -> Self {
        Self {
            error: e.to_string(),
            original: None,
            preview: None,
            opaque: None,
        }
    }
}

pub(super) fn uri(bytes: &[u8]) -> String {
    format!("data:image/png;base64,{}", STANDARD.encode(bytes))
}
fn scaled(im: &RgbaImage, max: u32) -> RgbaImage {
    let (w, h) = im.dimensions();
    let side = w.max(h);
    if side <= max {
        return im.clone();
    }
    art::resize(im, (w * max / side).max(1), (h * max / side).max(1))
}
pub(super) fn reference_png(im: &RgbaImage) -> Result<Vec<u8>> {
    art::png(&scaled(im, 2048))
}

pub(super) fn source(bytes: &[u8]) -> Result<Asset> {
    let im = art::decode(bytes)?;
    ensure!(im.width().min(im.height()) >= 24, "参考图太小");
    // Strip camera metadata before any reference can be sent to a model.
    let png = reference_png(&im)?;
    Ok(Asset {
        original: None,
        png,
        preview: uri(&art::png(&scaled(&im, 216))?),
    })
}

fn frame_bottom(im: &RgbaImage, i: u32) -> u32 {
    (0..H)
        .rev()
        .find(|y| (i * W..(i + 1) * W).any(|x| im.get_pixel(x, *y)[3] > 32))
        .unwrap_or(0)
}

fn validate(slot: Slot, im: &RgbaImage) -> Result<RgbaImage> {
    art::transparent(im)?;
    let (w, h) = im.dimensions();
    ensure!(
        !(0..w).any(|x| [0, h - 1].into_iter().any(|y| im.get_pixel(x, y)[3] >= 96))
            && !(0..h).any(|y| [0, w - 1].into_iter().any(|x| im.get_pixel(x, y)[3] >= 96)),
        "角色碰到画布边缘，可能被裁切。请留出四周空白。"
    );
    if slot.frames == 1 {
        ensure!(w < h * 2, "需要单个完整角色的立绘");
    }
    let strip = art::fit_strip(im, slot.frames, slot.key == "jump")?;
    if slot.frames > 1 {
        let first = imageops::crop_imm(&strip, 0, 0, W, H).to_image();
        ensure!(
            (1..slot.frames).any(|i| imageops::crop_imm(&strip, i * W, 0, W, H).to_image() != first),
            "每一帧都一样，请增加动作变化。"
        );
    }
    if slot.key == "jump" {
        let start = frame_bottom(&strip, 0);
        let end = frame_bottom(&strip, slot.frames - 1);
        let top = (1..slot.frames - 1)
            .map(|i| frame_bottom(&strip, i))
            .min()
            .unwrap_or(H);
        ensure!(
            start.abs_diff(end) <= 14 && top + 6 < start.min(end),
            "跳跃需要从地面起跳，在中间腾空，再落回原处。"
        );
    }
    Ok(strip)
}

fn prepared(slot: Slot, im: &RgbaImage) -> Result<(Vec<u8>, String)> {
    let strip = validate(slot, im)?;
    if slot.key == PORTRAIT {
        Ok((reference_png(im)?, uri(&art::png(&strip)?)))
    } else {
        Ok((art::png(&strip)?, String::new()))
    }
}
pub(super) fn prepare(slot: Slot, bytes: Vec<u8>) -> Result<Asset, Fault> {
    let im = match art::decode(&bytes) {
        Ok(im) => im,
        Err(e) => {
            return Err(Fault {
                error: e.to_string(),
                original: Some(bytes),
                preview: Some(String::new()),
                opaque: Some(false),
            });
        }
    };
    match prepared(slot, &im) {
        Ok((png, preview)) => Ok(Asset {
            original: Some(bytes),
            png,
            preview,
        }),
        Err(e) => {
            let opaque = art::transparent(&im).is_err() && im.pixels().any(|p| p[3] > 100);
            let preview = art::png(&scaled(&im, if slot.frames > 1 { 560 } else { 216 }))
                .map(|png| uri(&png))
                .unwrap_or_default();
            Err(Fault {
                error: e.to_string(),
                original: Some(bytes),
                preview: Some(preview),
                opaque: Some(opaque),
            })
        }
    }
}

pub(super) fn adopt(store: &Store, d: &Draft, records: &Records, partial: bool) -> Result<Adoption> {
    let selected = Slot::portrait(d.selected);
    ensure!(records.ready(selected), "请先选一张透明立绘");
    ensure!(!d.persona.name.trim().is_empty(), "请先起个名字");
    let reference = store.png(d.id, selected)?;
    let portrait = validate(selected, &art::decode(&reference)?)?;
    let mut book = Book::default();
    for slot in Slot::rows(d.selected, false) {
        if records.ready(slot) {
            book.insert(slot.key, slot.label, art::decode(&store.png(d.id, slot)?)?)?;
        } else {
            ensure!(partial, "请先完成「{}」", slot.label);
        }
    }
    if !book.0.contains_key("idle") {
        book.insert("idle", "待机", portrait)?;
    }
    if d.look {
        let looks: Vec<_> = Slot::rows(d.selected, true).skip(ATLAS.len()).collect();
        if looks.iter().all(|s| records.ready(*s)) {
            let mut strip = RgbaImage::new(16 * W, H);
            for (i, &slot) in looks.iter().enumerate() {
                let half = art::decode(&store.png(d.id, slot)?)?;
                ensure!(half.dimensions() == (W * 8, H), "环顾动作尺寸不符");
                imageops::replace(&mut strip, &half, (i as i64) * i64::from(W * 8), 0);
            }
            book.insert(LOOK, "环顾", strip)?;
        } else {
            ensure!(partial, "请先完成 16 个环顾方向");
        }
    }
    if !partial {
        // Recheck the same fitted dimensions and frame counts used by the runtime.
        book.atlas()?;
    }
    Ok(Adoption {
        book,
        reference,
        persona: d.persona.clone(),
        outfit_for: d.outfit_for.clone(),
    })
}
