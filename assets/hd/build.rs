//! Register Xiaoke's original high-resolution art at 384 × 416. Identify each
//! row by the pixels in its 192 × 208 counterpart, so an edited row gets its
//! own redraw without invalidating the other rows.
use crate::{MOVES, bake};
use anyhow::{Context, Result, ensure};
use image::{GenericImageView, RgbaImage, imageops};
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

const SHEET: &str = "assets/hd/bundled/b20675276aff6e08d8dee4a7eb108925.animevideov3-x2-k.webp";
const DANCE: &str = "assets/hd/bundled/ea45cdc69131ffa07f1cdd5edefed9f3.animevideov3-x2-k.webp";

fn verify(path: &str, expected: &str) -> Result<()> {
    let hash: [u8; 32] = Sha256::digest(fs::read(path)?).into();
    let actual = hash.iter().map(|b| format!("{b:02x}")).collect::<String>();
    ensure!(actual == expected, "Unexpected SHA-256 for {path}: {actual}");
    Ok(())
}

const ROWS: [&str; 9] = [
    "idle", "right", "left", "wave", "jump", "failed", "waiting", "think", "review",
];

/// The artist supplies a registered 2× strip. Preserve the cell origin and
/// alpha, and downsample cells separately so adjacent frames cannot bleed.
fn register_redrawn(
    out: &Path,
    id: &str,
    original: [u8; 32],
    frames: u32,
    bundled: &mut String,
    redrawn: &mut String,
) -> Result<()> {
    const W: u32 = 192;
    const H: u32 = 208;
    let path = Path::new("assets/xiaoke/redrawn").join(format!("{id}.webp"));
    if !path.try_exists()? {
        return Ok(());
    }
    let bytes = fs::read(&path)?;
    let large = image::load_from_memory_with_format(&bytes, image::ImageFormat::WebP)
        .with_context(|| format!("Invalid redrawn WebP: {id}"))?
        .into_rgba8();
    ensure!(
        large.dimensions() == (W * 2 * frames, H * 2),
        "Redrawn {id} must have {frames} frames of 384×416, got {}×{}",
        large.width(),
        large.height()
    );
    let mut normal = RgbaImage::new(W * frames, H);
    for frame in 0..frames {
        let cell = imageops::crop_imm(&large, frame * W * 2, 0, W * 2, H * 2).to_image();
        ensure!(
            cell.pixels().any(|p| p[3] == 0)
                && cell.pixels().filter(|p| p[3] >= 100).take(100).count() == 100,
            "Redrawn {id} frame {} needs visible art on transparency",
            frame + 1
        );
        let small = bake::resize_with_alpha(&cell, W, H);
        imageops::replace(&mut normal, &small, (frame * W).into(), 0);
    }
    let filename = format!("redrawn-{id}.webp");
    let high_filename = format!("redrawn-{id}-2x.webp");
    normal.save(out.join(&filename))?;
    fs::write(out.join(&high_filename), bytes)?;
    let standard: [u8; 32] = Sha256::digest(normal.as_raw()).into();
    let high: [u8; 32] = Sha256::digest(large.as_raw()).into();
    bundled.push_str(&format!("({standard:?},include_bytes!({high_filename:?})),\n"));
    redrawn.push_str(&format!(
        "Redrawn {{ id: {id:?}, frames: {frames}, original: {original:?}, standard: {standard:?}, high: {high:?}, \
         bytes: include_bytes!({filename:?}) }},\n"
    ));
    Ok(())
}

pub fn prepare(out: &Path, sheet: &RgbaImage) -> Result<()> {
    verify(
        "assets/hd/onnxruntime-1.31.1-x64.dll.deflate",
        "380447975420649955245ae057bbe69e6f026a9e73455a59a0516fc1d3fe99ad",
    )?;
    verify(
        "assets/hd/realesr-animevideov3.onnx",
        "231389f751906dc54bec06a93ed463bd5dfbb576d9fca5bb8d0a2c67ba938356",
    )?;
    verify(
        "assets/xiaoke/spritesheet.webp",
        "b20675276aff6e08d8dee4a7eb10892554412fa558855c0be7c4f27cf9342689",
    )?;
    verify(
        SHEET,
        "cb7b86981e66923bb6fd91bf86701e46956b1e81496cb722fb5ba723666745e0",
    )?;
    verify(
        "assets/xiaoke/dance.webp",
        "ea45cdc69131ffa07f1cdd5edefed9f3c4446166541969162e94b1e5cff608e9",
    )?;
    verify(
        DANCE,
        "4bd7b4a757e09524a0d0fd3cc373f4a68ea5c535d05dd950b2f41e6d92b79eeb",
    )?;

    let large = image::open(SHEET)?.into_rgba8();
    ensure!(large.dimensions() == (sheet.width() * 2, sheet.height() * 2));
    let mut code = String::from("const BUNDLED: &[([u8;32], &[u8])] = &[\n");
    let mut redrawn = String::from("pub(super) static REDRAWN: &[Redrawn] = &[\n");
    let mut add = |id: &str, file: &str, small: RgbaImage, big: RgbaImage| -> Result<()> {
        ensure!(
            big.dimensions() == (small.width() * 2, small.height() * 2),
            "Bad HD dimensions for {id}"
        );
        let hash: [u8; 32] = Sha256::digest(small.as_raw()).into();
        big.save(out.join(format!("hd-{file}.webp")))?;
        code.push_str(&format!("({hash:?},include_bytes!(\"hd-{file}.webp\")),\n"));
        register_redrawn(out, id, hash, small.width() / 192, &mut code, &mut redrawn)
    };
    // The pinned release sheet has eight cells across and nine rows. Trim
    // the transparent trailing cells to match Book::load without making
    // sprite preparation depend on the app's simulation and UI crates.
    let (w, h) = (sheet.width() / 8, sheet.height() / 9);
    for (row, id) in ROWS.into_iter().enumerate() {
        let row = row as u32;
        let frames = (0..8)
            .rev()
            .find(|&frame| {
                imageops::crop_imm(sheet, frame * w, row * h, w, h)
                    .pixels()
                    .any(|(_, _, p)| p[3] > 16)
            })
            .context("Empty bundled animation row")?
            + 1;
        let slice = |art: &RgbaImage, scale: u32| {
            imageops::crop_imm(art, 0, row * h * scale, w * frames * scale, h * scale).to_image()
        };
        add(id, &format!("row-{row}"), slice(sheet, 1), slice(&large, 2))?;
    }

    // Other moves are drawn large enough to fit directly at HD resolution.
    let footing = bake::footing(&large, w * 2, h * 2);
    for (id, _, frames) in MOVES {
        let file = if id == "dance" {
            fs::read(DANCE)?
        } else {
            fs::read(format!("assets/xiaoke/{id}.webp"))?
        };
        let (row, _) = bake::fit_strip(&file, w * 2, h * 2, frames, footing)?;
        let normal = image::open(out.join(format!("{id}.webp")))?.into_rgba8();
        add(id, id, normal, row)?;
    }
    code.push_str("];\n");
    code.push_str(&redrawn);
    code.push_str("];\n");
    fs::write(out.join("hd.rs"), code)?;
    Ok(())
}
