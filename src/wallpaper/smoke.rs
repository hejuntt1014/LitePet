//! Opt-in diagnostic against the running Explorer. Test data never goes
//! through the regular settings store. Dropping the scene removes the HWND.
use super::*;
#[path = "organizer_smoke.rs"]
mod interactive;
use anyhow::bail;
pub use interactive::organizer;
use serde_json::Value;
use std::{
    ptr::null_mut,
    sync::{Arc, OnceLock},
};
use windows_sys::Win32::{
    Foundation::*,
    UI::Input::KeyboardAndMouse::IsWindowEnabled,
    UI::{HiDpi::*, WindowsAndMessaging::*},
};

struct Timer(usize);
impl Drop for Timer {
    fn drop(&mut self) {
        unsafe {
            KillTimer(null_mut(), self.0);
        }
    }
}
fn wait_until(mut done: impl FnMut() -> Result<bool>) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(24);
    while !done()? {
        ensure!(Instant::now() < deadline, "wallpaper test timeout");
        ensure!(crate::native::process(), "message loop ended");
    }
    Ok(())
}
fn info(surface: &Surface) -> Result<Value> {
    let result = Arc::new(OnceLock::new());
    let callback = Arc::clone(&result);
    surface.inspect(move |v| {
        let _ = callback.set(v);
    })?;
    wait_until(|| Ok(result.get().is_some()))?;
    serde_json::from_str(result.get().unwrap()).map_err(Into::into)
}
pub fn run() -> Result<()> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let home = std::env::temp_dir().join("LitePet-Wallpaper-Test");
    std::fs::create_dir_all(&home)?;
    let _timer = Timer(unsafe { SetTimer(null_mut(), 0, 40, None) });
    ensure!(_timer.0 != 0, "no timer");
    let options = Options {
        enabled: true,
        pause_covered: false,
        pause_battery: false,
        pause_busy: false,
        ..Default::default()
    };
    let mut runner = Wallpaper::default();
    let mut handles = vec![];
    for theme in ["spring", "star-train"] {
        wait_until(|| {
            runner.update(&home, &options, theme, Instant::now());
            if let Some(error) = &runner.error {
                bail!("{error}")
            }
            Ok(runner.status().mode == "playing")
        })?;
        let runtime = runner.scenes.as_ref().unwrap();
        let mut frames = vec![];
        for (surface, display) in runtime.layers.iter().zip(&runtime.displays) {
            let hwnd = surface.window.hwnd;
            let mut r = RECT::default();
            ensure!(
                !surface.window.organizer && surface.window.placed(),
                "unexpected placement"
            );
            ensure!(
                unsafe {
                    GetWindowRect(hwnd, &mut r) != 0
                        && IsWindowVisible(hwnd) != 0
                        && IsWindowEnabled(hwnd) == 0
                },
                "input or visibility"
            );
            ensure!(
                (r.left - display.bounds.x).abs() <= 1
                    && (r.top - display.bounds.y).abs() <= 1
                    && (r.right - r.left - display.bounds.width).abs() <= 1
                    && (r.bottom - r.top - display.bounds.height).abs() <= 1,
                "wallpaper does not cover monitor"
            );
            let data = info(surface)?;
            println!(
                "Monitor {}x{} behind icons, view {data}",
                r.right - r.left,
                r.bottom - r.top
            );
            ensure!(
                data[0] == true && data[1] == false && data[3] == theme,
                "wrong render state"
            );
            frames.push(data[2].as_u64().unwrap_or_default());
            handles.push(hwnd);
        }
        let since = Instant::now();
        wait_until(|| Ok(since.elapsed() >= Duration::from_millis(630)))?;
        for (s, start) in runtime.layers.iter().zip(frames) {
            let data = info(s)?;
            let end = data[2].as_u64().unwrap_or_default();
            println!("frame delta {}", end.saturating_sub(start));
            ensure!(end > start, "wallpaper failed to animate");
        }
        runner.toggle_pause();
        runner.update(&home, &options, theme, Instant::now());
        let s = &runner.scenes.as_ref().unwrap().layers[0];
        let frozen = info(s)?;
        let since = Instant::now();
        wait_until(|| Ok(since.elapsed() >= Duration::from_millis(220)))?;
        let after = info(s)?;
        ensure!(frozen[1] == true && frozen[2] == after[2], "pause failed");
        runner.suspend(true);
        runner.update(&home, &options, theme, Instant::now());
        ensure!(
            runner.status().reason == Pause::Inactive,
            "should stop on session lock"
        );
        runner.suspend(false);
        runner.update(&home, &options, theme, Instant::now());
        ensure!(
            runner.status().reason == Pause::User,
            "manual pause lost after unlock"
        );
        runner.toggle_pause();
        runner.update(&home, &options, theme, Instant::now());
        ensure!(
            info(&runner.scenes.as_ref().unwrap().layers[0])?[1] == false,
            "resume failed"
        );
    }
    // Simulate Explorer's desktop going away without touching Explorer.
    runner.shell_changed();
    ensure!(
        handles.iter().all(|&hwnd| unsafe { IsWindow(hwnd) == 0 }),
        "stale desktop windows"
    );
    let independent = Options {
        target: Target::Primary,
        theme: "paper".into(),
        quality: Quality::Eco,
        follow: false,
        ..options
    };
    wait_until(|| {
        runner.update(&home, &independent, "spring", Instant::now());
        if let Some(error) = &runner.error {
            bail!("{error}")
        }
        Ok(runner.status().mode == "playing")
    })?;
    let runtime = runner.scenes.as_mut().unwrap();
    ensure!(
        runtime.layers.len() == 1 && info(&runtime.layers[0])?[3] == "paper",
        "primary or independent wallpaper selection"
    );
    let layer = &mut runtime.layers[0];
    // Advance only the probe's clock to exercise two actual frame queries.
    let probe = Instant::now();
    for offset in [13, 26, 39] {
        layer.pump(probe + Duration::from_secs(offset))?;
        let start = Instant::now();
        wait_until(|| Ok(start.elapsed() >= Duration::from_millis(190)))?;
    }
    handles = vec![layer.window.hwnd];
    println!("Desktop reconstruction, lock, manual pause and renderer checks passed.");
    runner.stop();
    ensure!(
        handles.iter().all(|&hwnd| unsafe { IsWindow(hwnd) == 0 }),
        "wallpaper child did not release"
    );
    println!("Desktop test passed. All wallpaper windows removed.");
    Ok(())
}
