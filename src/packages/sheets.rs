//! Standalone PNG/WebP sheets and the folder layout used by Hermes.
use super::{
    Imported, PublicPersona,
    archive::{Archive, Writer},
    habits,
};
use anyhow::{Context, Result, ensure};
use image::{ImageFormat, ImageReader, Limits, RgbaImage, imageops};
use litepet_core::{
    art::{self, Book, H, W},
    life::Persona,
    rules::MoveRule,
};
use serde::Deserialize;
use std::io::Cursor;

/// Re-encoding removes source metadata. Fully transparent RGB can also
/// retain invisible parts of the source picture.
pub(super) fn public_pixels(mut im: RgbaImage) -> RgbaImage {
    for pixel in im.pixels_mut() {
        if pixel[3] == 0 {
            pixel.0 = [0; 4];
        }
    }
    im
}

pub fn sheet(book: &Book, webp: bool) -> Result<Vec<u8>> {
    let atlas = public_pixels(book.atlas()?);
    if webp { art::webp(&atlas) } else { art::png(&atlas) }
}

pub fn hermes(persona: &Persona, book: &Book) -> Result<Vec<u8>> {
    // A fresh, short, ASCII directory name avoids local identifiers,
    // Windows device names and collisions with an installed pet.
    let slug = format!("litepet-{}", uuid::Uuid::new_v4().simple());
    let name = PublicPersona::new(&persona.name, "", "").name;
    let meta = serde_json::json!({
        "id":slug,"displayName":name,"description":"","spritesheetPath":"spritesheet.webp"
    });
    let mut atlas = book.atlas()?;
    if atlas.height() > 9 * H {
        atlas = imageops::crop_imm(&atlas, 0, 0, 8 * W, 9 * H).to_image();
        imageops::replace(&mut atlas, &RgbaImage::new(2 * W, H), i64::from(6 * W), 0);
    }
    let mut writer = Writer::new();
    writer.push(&format!("{slug}/pet.json"), &serde_json::to_vec(&meta)?)?;
    writer.push(
        &format!("{slug}/spritesheet.webp"),
        &art::webp(&public_pixels(atlas))?,
    )?;
    writer.finish()
}

pub(super) fn strip(data: &[u8], frames: u32) -> Result<RgbaImage> {
    ensure!(data.len() <= art::MAX_FILE, "图片不能超过 20 MB");
    let mut reader = ImageReader::with_format(Cursor::new(data), ImageFormat::Png);
    let mut limits = Limits::default();
    limits.max_alloc = Some(16 * 1024 * 1024);
    limits.max_image_width = Some(frames * W);
    limits.max_image_height = Some(H);
    reader.limits(limits);
    let decoded = reader.decode().context("动作图像损坏或尺寸过大")?.into_rgba8();
    ensure!(decoded.dimensions() == (W * frames, H), "动作图像尺寸与帧数不符");
    Ok(decoded)
}

pub(super) fn load(bytes: &[u8], foreign: bool) -> Result<Book> {
    ensure!(
        matches!(
            image::guess_format(bytes),
            Ok(ImageFormat::Png | ImageFormat::WebP)
        ),
        "请选择透明 PNG 或 WebP 图片"
    );
    let im = art::decode(bytes)?;
    let dims = im.dimensions();
    if dims == (9 * W, 8 * H) {
        return variable(&im, true);
    }
    if foreign && dims == (8 * W, 9 * H) {
        return variable(&im, false);
    }
    if foreign {
        ensure!(dims == (8 * W, 11 * H) || dims == (W, H), "不支持此宠物图集尺寸");
    }
    Book::from_image(im)
}

// Some Petdex atlases pad every action differently. Follow Hermes' row
// order and stop at the first empty cell. Older running rows face right.
fn variable(im: &RgbaImage, legacy: bool) -> Result<Book> {
    const OLD_ROWS: [(&str, &str, u32); 8] = [
        ("idle", "待机", 6),
        ("wave", "打招呼", 6),
        ("right", "向右跑", 6),
        ("failed", "失落", 6),
        ("review", "检查", 6),
        ("jump", "跳跃", 6),
        ("extra1", "额外动作一", 6),
        ("extra2", "额外动作二", 6),
    ];
    art::transparent(im)?;
    let rows: &[(&str, &str, u32)] = if legacy { &OLD_ROWS } else { &art::ATLAS };
    let mut book = Book::default();
    for (y, &(id, label, max)) in rows.iter().enumerate() {
        let y = y as u32 * H;
        let n = (0..max)
            .take_while(|&i| {
                (y..y + H).any(|row| (W * i..W * (i + 1)).any(|x| im.get_pixel(x, row)[3] >= 100))
            })
            .count() as u32;
        if n == 0 {
            continue;
        }
        let strip = imageops::crop_imm(im, 0, y, n * W, H).to_image();
        if legacy && id == "right" {
            let mut left = RgbaImage::new(n * W, H);
            for i in 0..n {
                let frame = imageops::crop_imm(&strip, i * W, 0, W, H);
                imageops::replace(
                    &mut left,
                    &imageops::flip_horizontal(&*frame),
                    i64::from(i * W),
                    0,
                );
            }
            book.insert("left", "向左跑", left)?;
        }
        book.insert(id, label, strip)?;
    }
    ensure!(book.0.contains_key("idle"), "图集缺少待机动作");
    Ok(book)
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LegacyMeta {
    display_name: String,
    spritesheet_path: String,
}

#[derive(Deserialize)]
struct Shared {
    #[serde(default)]
    rules: Vec<MoveRule>,
}

pub(super) fn legacy(mut archive: Archive<'_>, fallback: &str, accept: bool) -> Result<Imported> {
    let prefix = archive
        .names()
        .next()
        .and_then(|p| p.split_once('/'))
        .map(|(dir, _)| format!("{dir}/"))
        .unwrap_or_default();
    ensure!(
        archive
            .names()
            .all(|p| p.strip_prefix(&prefix).is_some_and(|s| !s.contains('/'))),
        "每个 ZIP 只能包含一只宠物"
    );
    let meta_path = format!("{prefix}pet.json");
    let meta: LegacyMeta = if archive.contains(&meta_path) {
        let data = archive.read(&meta_path)?;
        serde_json::from_slice(data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&data))
            .context("pet.json 格式不正确")?
    } else {
        LegacyMeta::default()
    };
    let image_path = if meta.spritesheet_path.is_empty() {
        ["spritesheet.webp", "spritesheet.png", "sprite.webp", "sprite.png"]
            .iter()
            .map(|s| format!("{prefix}{s}"))
            .find(|p| archive.contains(p))
            .context("ZIP 中没有宠物图集")?
    } else {
        ensure!(
            !meta.spritesheet_path.contains(['/', '\\'])
                && (meta.spritesheet_path.ends_with(".png") || meta.spritesheet_path.ends_with(".webp")),
            "pet.json 中的图集名称无效"
        );
        format!("{prefix}{}", meta.spritesheet_path)
    };
    let image = archive.read(&image_path)?;
    let name = if meta.display_name.trim().is_empty() {
        fallback
    } else {
        &meta.display_name
    };
    let mut pet = Imported::from_book(load(&image, true)?, name);
    let shared = format!("{prefix}lite-shared.json");
    if archive.contains(&shared) {
        let data = archive.read(&shared)?;
        if accept {
            let shared: Shared = serde_json::from_slice(&data).context("宠物习惯格式不正确")?;
            pet.habits = habits::local(habits::portable(&shared.rules, &pet.book), &pet.book);
        }
    }
    archive.finish(prefix.trim_end_matches('/'))?;
    Ok(pet)
}
