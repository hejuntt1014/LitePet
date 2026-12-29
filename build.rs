//! Register the original bundled animation strips once, off the startup path.
#[path = "assets/bake.rs"]
mod bake;
#[cfg(windows)]
#[path = "assets/hd/build.rs"]
mod hd;
#[path = "assets/studio.rs"]
mod studio;
#[cfg(windows)]
#[path = "assets/windows.rs"]
mod windows;
include!("assets/moves.rs");
use anyhow::{Result, ensure};
use std::{fs, path::PathBuf};

fn hover_buttons(out: &std::path::Path) -> Result<()> {
    use resvg::{tiny_skia, usvg};
    for (name, color) in [
        ("message-question", "ffbd69"),
        ("pet-fish", "b5e48c"),
        ("comment-discussion", "8ecae6"),
        ("ellipsis", "f4acb7"),
    ] {
        let raw =
            fs::read_to_string(format!("assets/buttons/{name}.svg"))?.replace("currentColor", "#624538");
        let icon = usvg::Tree::from_data(raw.as_bytes(), &usvg::Options::default())?;
        let plate = format!(
            r##"<svg width="96" height="105" viewBox="0 0 32 35" xmlns="http://www.w3.org/2000/svg"><circle cx="16" cy="19" r="15" fill="#593e35" opacity="0.3"/><circle cx="16" cy="16" r="14" fill="#{color}" stroke="#fff" stroke-width="2"/></svg>"##
        );
        let shape = usvg::Tree::from_data(plate.as_bytes(), &usvg::Options::default())?;
        let mut pixels = tiny_skia::Pixmap::new(96, 105).unwrap();
        resvg::render(&shape, tiny_skia::Transform::identity(), &mut pixels.as_mut());
        let scale = 48. / icon.size().width();
        resvg::render(
            &icon,
            tiny_skia::Transform::from_row(scale, 0., 0., scale, 24., 24.),
            &mut pixels.as_mut(),
        );
        pixels.save_png(out.join(format!("{name}.png")))?;
    }
    Ok(())
}
fn main() -> Result<()> {
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg=/STACK:33554432");
    }
    for asset in [
        "bake.rs",
        "moves.rs",
        "studio",
        "studio.rs",
        "xiaoke",
        "hd",
        "head.png",
        "buttons",
        "windows.rs",
    ] {
        println!("cargo:rerun-if-changed=assets/{asset}");
    }
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    hover_buttons(&out)?;
    studio::prepare(&out)?;
    let sheet = image::open("assets/xiaoke/spritesheet.webp")?.into_rgba8();
    let footing = bake::footing(&sheet, 192, 208);
    let mut guides = String::from("pub static GUIDES: &[(&str,Option<f32>,Option<f32>,u64)] = &[\n");
    let mut code = String::from("pub static EXTRAS: &[(&str,&str,&[u8])] = &[\n");
    for (name, label, frames) in MOVES {
        let file = fs::read(format!("assets/xiaoke/{name}.webp"))?;
        let (row, g) = bake::fit_strip(&file, 192, 208, frames, footing)?;
        ensure!(
            row.width() == 192 * frames,
            "{name}: expected {frames}, found {}",
            row.width() / 192
        );
        let mut hash = std::hash::DefaultHasher::new();
        std::hash::Hasher::write(&mut hash, row.as_raw());
        let hash = std::hash::Hasher::finish(&hash);
        guides.push_str(&format!("({name:?}, {:?}, {:?}, {hash}),\n", g.seat, g.edge));
        row.save(out.join(format!("{name}.webp")))?;
        code.push_str(&format!(
            "(\"{name}\",\"{label}\",include_bytes!(\"{name}.webp\")),\n"
        ));
    }
    code.push_str("];");
    fs::write(out.join("extras.rs"), code)?;
    guides.push_str("];");
    fs::write(out.join("guides.rs"), guides)?;
    #[cfg(windows)]
    {
        hd::prepare(&out, &sheet)?;
        windows::prepare(&out)?;
    }
    Ok(())
}
