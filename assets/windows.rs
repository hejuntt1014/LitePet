//! Explorer, taskbar and Alt+Tab select different icon sizes, including at
//! fractional DPI settings. Keep the original aspect ratio in every entry.
#[path = "../src/a3_inference/catalog.rs"]
mod a3;
use anyhow::{Result, ensure};
use image::{DynamicImage, ImageFormat, RgbaImage, imageops};
use std::{fs, io::Cursor, path::Path};

fn icon() -> Result<Vec<u8>> {
    let source = image::open("assets/head.png")?;
    let sizes = [16u32, 20, 24, 28, 32, 40, 48, 64, 96, 128, 256];
    let mut bytes = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut pictures = vec![];
    for size in sizes {
        let scaled = source
            .resize(size, size, imageops::FilterType::Lanczos3)
            .to_rgba8();
        let mut square = RgbaImage::new(size, size);
        let x = i64::from((size - scaled.width()) / 2);
        let y = i64::from((size - scaled.height()) / 2);
        imageops::replace(&mut square, &scaled, x, y);
        let mut png = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(square).write_to(&mut png, ImageFormat::Png)?;
        let data = png.into_inner();
        let offset = (6 + sizes.len() * 16 + pictures.len()) as u32;
        // The icon directory uses zero for 256 pixels.
        bytes.extend_from_slice(&[size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        bytes.extend_from_slice(&(data.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&offset.to_le_bytes());
        pictures.extend_from_slice(&data);
    }
    bytes.extend_from_slice(&pictures);
    Ok(bytes)
}

pub fn prepare(out: &Path) -> Result<()> {
    fs::write(out.join("litepet.ico"), icon()?)?;
    // GPUI supplies resource #1 (asInvoker, PerMonitorV2, common controls).
    // The application resource table owns icons, metadata and model data.
    let version = env!("CARGO_PKG_VERSION");
    let tuple = format!(
        "{},{},{},0",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH")
    );
    let mut rc = format!(
        r#"1 ICON "litepet.ico"
1 VERSIONINFO
FILEVERSION {tuple}
PRODUCTVERSION {tuple}
FILEOS 0x40004L
FILETYPE 1L
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "FileDescription", "LitePet\0"
      VALUE "FileVersion", "{version}\0"
      VALUE "InternalName", "LitePet\0"
      VALUE "OriginalFilename", "LitePet.exe\0"
      VALUE "ProductName", "LitePet\0"
      VALUE "ProductVersion", "{version}\0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
"#
    );
    // Link the original model files as read-only PE resources. Rust never
    // needs to parse or duplicate model data in its IR.
    println!("cargo:rerun-if-changed=src/a3_inference/catalog.rs");
    for model in a3::MODELS {
        let file = format!("assets/games/a3/models/{}.onnx", model.name);
        println!("cargo:rerun-if-changed={file}");
        ensure!(
            model.verify(&fs::read(&file)?),
            "A3 model checksum failed: {file}"
        );
        rc.push_str(&format!("{} RCDATA \"{file}\"\n", model.resource));
    }
    fs::write(out.join("app.rc"), rc)?;
    embed_resource::compile_for_everything(out.join("app.rc"), embed_resource::NONE).manifest_required()?;
    Ok(())
}
