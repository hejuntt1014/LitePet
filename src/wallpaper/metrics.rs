//! Read actual WebView roles and frame counters from an isolated test instance.
use super::*;
use crate::{native, wallpaper::Wallpaper};
use std::sync::{Arc, OnceLock};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows_core::Interface;
use wry::WebViewExtWindows;

fn process_roles(surface: &Surface) -> Result<Value> {
    let mut names = json!({});
    let env: ICoreWebView2Environment8 = surface
        .view
        .as_ref()
        .context("WebView2 metrics require compatibility mode")?
        .environment()
        .cast()?;
    unsafe {
        let list = env.GetProcessInfos()?;
        let mut count = 0;
        list.Count(&mut count)?;
        for i in 0..count {
            let item = list.GetValueAtIndex(i)?;
            let (mut pid, mut kind) = (0, COREWEBVIEW2_PROCESS_KIND::default());
            item.ProcessId(&mut pid)?;
            item.Kind(&mut kind)?;
            names[pid.to_string()] = json!(match kind {
                COREWEBVIEW2_PROCESS_KIND_BROWSER => "browser",
                COREWEBVIEW2_PROCESS_KIND_RENDERER => "renderer",
                COREWEBVIEW2_PROCESS_KIND_GPU => "gpu",
                _ => "other",
            });
        }
    }
    Ok(names)
}

fn runtime(view: &wry::WebView) -> Result<(u32, String)> {
    let mut pid = 0;
    let core = view.webview();
    let prof: ICoreWebView2_13 = core.cast()?;
    unsafe {
        core.BrowserProcessId(&mut pid)?;
        let profile = prof.Profile()?;
        let mut private = windows_core::BOOL::default();
        profile.IsInPrivateModeEnabled(&mut private)?;
        ensure!(private.as_bool(), "WebView should use an InPrivate profile");
        let mut name = windows_core::PWSTR::null();
        profile.ProfileName(&mut name)?;
        Ok((pid, webview2_com::take_pwstr(name)))
    }
}
fn evaluate(view: &wry::WebView, js: &str) -> Result<Value> {
    let state = Arc::new(OnceLock::new());
    let reply = state.clone();
    view.evaluate_script_with_callback(js, move |raw| {
        let _ = reply.set(raw);
    })?;
    let start = Instant::now();
    while state.get().is_none() {
        ensure!(
            start.elapsed() < Duration::from_secs(5) && native::process(),
            "renderer did not respond"
        );
    }
    Ok(serde_json::from_str(state.get().unwrap())?)
}

impl Wallpaper {
    pub(crate) fn check_minimize_and_resume(&mut self, panel: &native::Control) -> Result<()> {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE, ShowWindow,
        };
        unsafe {
            ShowWindow(panel.hwnd(), SW_SHOWMINNOACTIVE);
        }
        ensure!(panel.minimized(), "main window did not minimize");
        let surface = &mut self.scenes.as_mut().context("no wallpaper")?.layers[0];
        surface.set_pause(Pause::Covered)?;
        let before = evaluate(
            surface
                .view
                .as_ref()
                .context("WebView2 metrics require compatibility mode")?,
            "LiteWallpaper.frames",
        )?;
        let wait = Instant::now();
        while wait.elapsed() < Duration::from_millis(275) {
            ensure!(native::process());
        }
        ensure!(
            evaluate(
                surface
                    .view
                    .as_ref()
                    .context("WebView2 metrics require compatibility mode")?,
                "LiteWallpaper.frames"
            )? == before,
            "covered animation still running"
        );
        unsafe {
            ShowWindow(panel.hwnd(), SW_SHOWNOACTIVATE);
        }
        ensure!(!panel.minimized(), "main window did not restore");
        surface.set_pause(Pause::No)?;
        let wait = Instant::now();
        while evaluate(
            surface
                .view
                .as_ref()
                .context("WebView2 metrics require compatibility mode")?,
            "LiteWallpaper.frames",
        )? == before
        {
            ensure!(
                wait.elapsed() < Duration::from_secs(4) && native::process(),
                "wallpaper failed to resume"
            );
        }
        Ok(())
    }

    pub(crate) fn metrics(&self) -> Result<Value> {
        let Some(surface) = self.scenes.as_ref().and_then(|s| s.layers.first()) else {
            return Ok(Value::Null);
        };
        if let Some(gpu) = &surface.gpu {
            let area = surface.display.bounds;
            return Ok(
                json!({"renderer":"wgpu","theme":gpu.id,"pixels":[area.width,area.height],"frames":gpu.frames,
                "time":surface.start.elapsed().as_secs_f64()*1000.,"roles":{},"items":gpu.board.as_ref().map_or(0,|b|b.item_count()),"scrollbars":false}),
            );
        }
        let mut data = evaluate(
            surface
                .view
                .as_ref()
                .context("WebView2 metrics require compatibility mode")?,
            r#"(()=>{
            const canvas=document.querySelector('#wallpaper canvas');
            const items=document.querySelectorAll('#desk .od-item').length;
            const scrollbars=[...document.querySelectorAll('#desk .od-list')].some(n=>
                getComputedStyle(n).scrollbarWidth!=='none' || n.offsetWidth!==n.clientWidth);
            return {time:performance.now(),frames:LiteWallpaper.frames,theme:LiteWallpaper.theme,items,scrollbars,
                css:[innerWidth,innerHeight],pixels:[canvas?.width,canvas?.height],visible:document.visibilityState};
        })()"#,
        )?;
        data["roles"] = process_roles(surface)?;
        let (pid, profile) = runtime(
            surface
                .view
                .as_ref()
                .context("WebView2 metrics require compatibility mode")?,
        )?;
        data["browser"] = json!(pid);
        data["profile"] = json!(profile);
        Ok(data)
    }
}
