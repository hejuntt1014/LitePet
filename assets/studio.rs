//! Static local swatches for the creation form. Only the resized WebP files
//! are embedded in the desktop binary.
use anyhow::{Context, Result, ensure};
use std::{fmt::Write, fs, path::Path};

const STYLES: [&str; 8] = [
    "auto",
    "pixel",
    "plush",
    "clay",
    "sticker",
    "flat-vector",
    "3d-toy",
    "painterly",
];

pub fn prepare(out: &Path) -> Result<()> {
    let mut table = String::from("static STYLE_SAMPLES: &[(&str, &[u8])] = &[\n");
    for id in STYLES {
        let path = format!("assets/studio/{id}.png");
        let original = image::open(&path).with_context(|| format!("read {path}"))?;
        ensure!(original.color().has_alpha(), "{path} needs an alpha channel");
        ensure!(original.width() == original.height(), "{path} must be square");
        let name = format!("style-{id}.webp");
        let sample = crate::bake::resize_with_alpha(&original.into_rgba8(), 320, 320);
        sample.save(out.join(&name))?;
        writeln!(table, "({id:?}, include_bytes!({name:?})),")?;
    }
    table.push_str("];");
    fs::write(out.join("style-samples.rs"), table)?;
    Ok(())
}
