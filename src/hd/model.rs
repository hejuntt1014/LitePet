//! Real-ESRGAN animevideov3 outputs 4×. Infer the colour and alpha planes
//! independently and downsample the result to the desktop's 2× grid.
use super::{HEIGHT, SCALE, WIDTH};
use anyhow::{Result, anyhow, ensure};
use image::{Rgba, RgbaImage, imageops};
use litepet_core::art;
use ort::{session::Session, value::Tensor};

const CLEAR: u8 = 16;
const MARGIN: u32 = 6;
const MODEL_SCALE: u32 = 4;

pub(super) fn frame(session: &mut Session, cell: &RgbaImage) -> Result<RgbaImage> {
    let mut output = RgbaImage::new(WIDTH, HEIGHT);
    let (mut left, mut top, mut right, mut bottom) = (cell.width(), cell.height(), 0, 0);
    for (x, y, p) in cell.enumerate_pixels() {
        if p[3] > CLEAR {
            left = left.min(x);
            top = top.min(y);
            right = right.max(x + 1);
            bottom = bottom.max(y + 1);
        }
    }
    if left >= right {
        return Ok(output);
    }
    let left = left.saturating_sub(MARGIN);
    let top = top.saturating_sub(MARGIN);
    let w = (right + MARGIN).min(cell.width()) - left;
    let h = (bottom + MARGIN).min(cell.height()) - top;
    let pose = imageops::crop_imm(cell, left, top, w, h).to_image();
    let large = upscale(session, &pose)?;
    let resized = art::resize(&large, w * SCALE, h * SCALE);
    imageops::replace(&mut output, &resized, (left * SCALE).into(), (top * SCALE).into());
    Ok(output)
}

fn upscale(session: &mut Session, pose: &RgbaImage) -> Result<RgbaImage> {
    let (w, h) = pose.dimensions();
    let colour = run(session, &bled(pose), w, h)?;
    let mask: Vec<[f32; 3]> = pose.pixels().map(|p| [f32::from(p[3]) / 255.; 3]).collect();
    let alpha = run(session, &mask, w, h)?;
    let (big_w, big_h) = (w * MODEL_SCALE, h * MODEL_SCALE);
    let plane = (big_w * big_h) as usize;
    let byte = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
    Ok(RgbaImage::from_fn(big_w, big_h, |x, y| {
        let i = (y * big_w + x) as usize;
        let a = (alpha[i] + alpha[plane + i] + alpha[2 * plane + i]) / 3.;
        if a < 0.04 {
            return Rgba([0; 4]);
        }
        Rgba([
            byte(colour[i]),
            byte(colour[plane + i]),
            byte(colour[2 * plane + i]),
            byte(a),
        ])
    }))
}

fn run(session: &mut Session, rgb: &[[f32; 3]], w: u32, h: u32) -> Result<Vec<f32>> {
    let (w, h) = (w as usize, h as usize);
    let mut planar = Vec::with_capacity(3 * w * h);
    for c in 0..3 {
        planar.extend(rgb.iter().map(|p| p[c]));
    }
    let tensor = Tensor::from_array(([1usize, 3, h, w], planar)).map_err(|e| anyhow!("{e}"))?;
    let outputs = session
        .run(ort::inputs!["in"=>tensor])
        .map_err(|e| anyhow!("{e}"))?;
    let (shape, values) = outputs["out"]
        .try_extract_tensor::<f32>()
        .map_err(|e| anyhow!("{e}"))?;
    let scale = i64::from(MODEL_SCALE);
    ensure!(
        **shape == [1, 3, h as i64 * scale, w as i64 * scale],
        "高清模型输出尺寸异常"
    );
    Ok(values.to_vec())
}

// Extend visible colours into the margin to avoid a black outline caused by
// the RGB values hidden under transparency. Spread only one pixel per pass.
fn bled(pose: &RgbaImage) -> Vec<[f32; 3]> {
    let (w, h) = pose.dimensions();
    let mut known: Vec<bool> = pose.pixels().map(|p| p[3] > CLEAR).collect();
    let mut rgb: Vec<_> = pose
        .pixels()
        .map(|p| [p[0], p[1], p[2]].map(|v| f32::from(v) / 255.))
        .collect();
    for _ in 0..MARGIN {
        let before = known.clone();
        for y in 0..h {
            for x in 0..w {
                let at = (y * w + x) as usize;
                if before[at] {
                    continue;
                }
                let mut sum = [0f32; 3];
                let mut count = 0f32;
                for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                    for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                        let near = (ny * w + nx) as usize;
                        if before[near] {
                            for (s, c) in sum.iter_mut().zip(rgb[near]) {
                                *s += c;
                            }
                            count += 1.;
                        }
                    }
                }
                if count > 0. {
                    rgb[at] = sum.map(|c| c / count);
                    known[at] = true;
                }
            }
        }
    }
    rgb
}
