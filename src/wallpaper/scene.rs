use super::{
    Pause, Quality,
    desktop::{Display, Host, Window},
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    cell::Cell,
    path::Path,
    rc::Rc,
    time::{Duration, Instant},
};
use wry::{
    NewWindowResponse, PermissionResponse, Rect, WebContext, WebView, WebViewBuilder,
    WebViewBuilderExtWindows, dpi::PhysicalSize,
};

use super::{
    board::{self, Board, Request},
    document,
};

#[cfg(test)]
#[path = "metrics.rs"]
mod metrics;

#[derive(Default)]
struct Signal {
    ready: Cell<bool>,
    complete: Cell<i64>,
    frames: Cell<Option<u64>>,
}

pub(super) struct Surface {
    view: Option<WebView>,
    _context: Option<WebContext>,
    pub gpu: Option<Box<super::gpu::Renderer>>,
    pub window: Window,
    signal: Rc<Signal>,
    revision: i64,
    presented: i64,
    start: Instant,
    checked_at: Instant,
    last_frames: Option<u64>,
    pending_check: bool,
    queued: Option<Value>,
    pub pause: Pause,
    interactive: bool,
    low_memory: bool,
    last_pointer: Option<(i32, i32)>,
    board: Option<Board>,
    display: Display,
    climate: Value,
    needs_climate: bool,
    still: bool,
}
fn profile_root() -> &'static str {
    // Wry can only apply a profile name with ICoreWebView2Environment10.
    // Keep a separate data folder if the runtime is old or unidentifiable.
    use webview2_com::Microsoft::Web::WebView2::Win32::GetAvailableCoreWebView2BrowserVersionString;
    use windows_core::{PCWSTR, PWSTR};
    let mut raw = PWSTR::null();
    if unsafe { GetAvailableCoreWebView2BrowserVersionString(PCWSTR::null(), &mut raw) }
        .ok()
        .and_then(|()| {
            webview2_com::take_pwstr(raw)
                .split('.')
                .next()?
                .parse::<u32>()
                .ok()
        })
        .is_some_and(|v| v >= 102)
    {
        "webview"
    } else {
        "wallpaper-view"
    }
}

impl Surface {
    pub fn open_with(
        home: &Path,
        host: Host,
        display: Display,
        organizer: bool,
        folder: Option<&Path>,
        device: Option<&litepet_desktop::Device>,
    ) -> Result<Self> {
        if let Some(device) = device {
            let window = Window::create(host, display, organizer)?;
            match super::gpu::Renderer::new(device, &window, display) {
                Ok(mut gpu) => {
                    if organizer {
                        let desk = crate::desk::Desk::open(home, folder.map(Path::to_owned))?;
                        gpu.board = Some(super::organizer::Grid::new(
                            desk,
                            &window,
                            display,
                            crate::native::dpi(window.hwnd) as f32 / 96.,
                            Instant::now(),
                        )?);
                    }
                    return Ok(Self::build(
                        window,
                        display,
                        None,
                        None,
                        None,
                        Default::default(),
                        Some(Box::new(gpu)),
                    ));
                }
                Err(error) => eprintln!("原生壁纸不可用: {error:#}"),
            }
        }
        Self::open(home, host, display, organizer, folder)
    }
    pub fn open(
        home: &Path,
        host: Host,
        display: Display,
        organizer: bool,
        folder: Option<&Path>,
    ) -> Result<Self> {
        let window = Window::create(host, display, organizer)?;
        let board = organizer
            .then(|| Board::open(home, folder.map(Path::to_owned)))
            .transpose()?;
        let ipc = board.as_ref().map(|b| (b.inbox.clone(), b.nonce.clone()));
        // Share browser/GPU processes with the control panel while keeping
        // storage, the InPrivate profile and each IPC channel separate.
        let mut context = WebContext::new(Some(home.join(profile_root())));
        let signal = Rc::<Signal>::default();
        let channel = signal.clone();
        let first = Cell::new(true);
        let bounds = display.bounds;
        let mut builder = WebViewBuilder::new_with_web_context(&mut context);
        if let Some(board) = &board {
            let drag = board.inbox.clone();
            builder = builder.with_drag_drop_handler(move |event| {
                drag.drag(event);
                true
            });
        }
        let view = builder
            .with_html(if organizer {
                document::organizer()
            } else {
                document::document()
            })
            .with_incognito(true)
            .with_profile_name("LitePetWallpaper")
            .with_focused(false)
            .with_devtools(false)
            .with_hotkeys_zoom(false)
            .with_browser_accelerator_keys(false)
            .with_default_context_menus(false)
            .with_general_autofill_enabled(false)
            .with_navigation_handler(move |url| {
                first.replace(false) && (url == "about:blank" || url.starts_with("data:text/html"))
            })
            .with_permission_handler(|_| PermissionResponse::Deny)
            .with_download_started_handler(|_, _| false)
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            .with_ipc_handler(move |req| match req.body().as_str() {
                "ready" => channel.ready.set(true),
                raw if raw.starts_with('{') => {
                    if let Some((inbox, token)) = &ipc {
                        inbox.receive(raw, token);
                    }
                }
                s if s.starts_with("frames:") => channel.frames.set(s[7..].parse::<u64>().ok()),
                id => {
                    if let Ok(id) = id.parse::<i64>()
                        && id.unsigned_abs() >= channel.complete.get().unsigned_abs()
                    {
                        channel.complete.set(id);
                    }
                }
            })
            .with_bounds(Rect {
                size: PhysicalSize::new(bounds.width as u32, bounds.height as u32).into(),
                ..Default::default()
            })
            .build_as_child(&window)
            .context("无法初始化桌面壁纸，请检查 WebView2 运行时")?;
        Ok(Self::build(
            window,
            display,
            Some(view),
            Some(context),
            board,
            signal,
            None,
        ))
    }
    fn build(
        window: Window,
        display: Display,
        view: Option<WebView>,
        context: Option<WebContext>,
        board: Option<Board>,
        signal: Rc<Signal>,
        gpu: Option<Box<super::gpu::Renderer>>,
    ) -> Self {
        Self {
            gpu,
            view,
            _context: context,
            window,
            signal,
            revision: 0,
            presented: 0,
            start: Instant::now(),
            queued: None,
            pause: Pause::No,
            interactive: false,
            low_memory: false,
            last_pointer: None,
            checked_at: Instant::now(),
            last_frames: None,
            pending_check: false,
            board,
            display,
            climate: Value::Null,
            needs_climate: false,
            still: false,
        }
    }
    pub fn independent_styles(&self) -> Vec<(u64, &str)> {
        if let Some(grid) = self.gpu.as_ref().and_then(|g| g.board.as_ref()) {
            return grid.independent();
        }
        self.board
            .as_ref()
            .filter(|b| b.visible)
            .map(|b| b.desk.independent_styles())
            .unwrap_or_default()
    }
    pub fn follow_defaults(&self, ids: &[u64]) -> Result<()> {
        let current = self.independent_styles();
        ensure!(
            !ids.is_empty()
                && ids.len() <= current.len()
                && ids.iter().all(|id| current.iter().any(|(n, _)| n == id)),
            "格子已改变，请重新选择"
        );
        if let Some(grid) = self.gpu.as_ref().and_then(|g| g.board.as_ref()) {
            grid.follow(ids);
            return Ok(());
        }
        // The board owns the latest live item order, including pending moves.
        // Send just stable numeric IDs and use its normal save path.
        let cmd = json!([{"followDefaults":ids}]);
        self.view
            .as_ref()
            .context("兼容渲染器未启动")?
            .evaluate_script(&format!("window.LiteBoard.receive({cmd})"))
            .context("无法更新格子外观")
    }

    pub fn take_requests(&mut self) -> Vec<Request> {
        if let Some(grid) = self.gpu.as_mut().and_then(|g| g.board.as_mut()) {
            return std::mem::take(&mut grid.actions);
        }
        self.board
            .as_mut()
            .map(|b| std::mem::take(&mut b.actions))
            .unwrap_or_default()
    }
    pub fn take_opened(&mut self) -> bool {
        if let Some(grid) = self.gpu.as_mut().and_then(|g| g.board.as_mut()) {
            return std::mem::take(&mut grid.opened);
        }
        self.board.as_mut().is_some_and(|b| std::mem::take(&mut b.opened))
    }
    pub fn set_climate(&mut self, climate: &Value) {
        if let Some(gpu) = &mut self.gpu {
            gpu.dirty = true;
        }
        self.climate = climate.clone();
        self.needs_climate = true;
    }
    fn apply_climate(&mut self) -> Result<()> {
        if !self.needs_climate {
            return Ok(());
        }
        let mut data = self.climate.clone();
        let scale = crate::native::dpi(self.window.hwnd) as f32 / 96.;
        let w = self.display.work;
        let layout: litepet_desktop::widgets::Layout =
            serde_json::from_value(data["widgets"].clone()).unwrap_or_default();
        let positions = layout.placements(
            [0., 0., w.width as f32 / scale, w.height as f32 / scale],
            1.,
            data["badge"].is_object(),
            &[],
        );
        data["placements"] = json!(positions);
        let data = json!(serde_json::to_string(&data)?);
        self.view
            .as_ref()
            .context("兼容渲染器未启动")?
            .evaluate_script(&format!(
                "window.LiteSky.update(JSON.parse({data}),{})",
                board::work(self.display)
            ))
            .context("天气画面更新失败")?;
        self.needs_climate = false;
        Ok(())
    }
    pub fn set_scene(&mut self, id: &str, assets: Option<&Value>, quality: Quality) {
        if let Some(gpu) = &mut self.gpu {
            gpu.configure(id, quality);
            self.revision += 1;
            self.start = Instant::now();
            return;
        }
        self.still = id == "system";
        let mut params = json!({"theme":id,"effects":!self.still,"quality":quality,"fps":quality.fps()});
        params["atmosphere"] = self.climate["atmosphere"].clone();
        if let Some(assets) = assets {
            params["assets"] = assets.clone();
        } else if let Some(p) = self.queued.as_mut() {
            params["assets"] = p["assets"].take();
        }
        self.revision += 1;
        self.start = Instant::now();
        self.queued = Some(params);
        self.last_pointer = None;
    }
    pub fn painted(&self) -> bool {
        self.revision == self.presented
    }
    pub fn pump(&mut self, now: Instant) -> Result<()> {
        if let Some(gpu) = &mut self.gpu {
            let painted = gpu.draw(now, self.pause, self.last_pointer, &self.climate)?;
            if self.presented != self.revision {
                if painted {
                    self.window.reveal()?;
                    self.presented = self.revision;
                } else {
                    ensure!(
                        now.saturating_duration_since(self.start) < Duration::from_secs(8),
                        "图形设备未完成首帧"
                    );
                }
            }
            return Ok(());
        }
        if self.signal.ready.get()
            && let Some(board) = self.board.as_mut()
        {
            let view = self.view.as_ref().context("桌面收纳不可用")?;
            board.mount(view, self.display, &self.climate)?;
            board.tick(view, &self.window, now)?;
        }
        if self.painted() {
            self.apply_climate()?;
            return self.check_progress(now);
        }
        ensure!(
            now.saturating_duration_since(self.start) < Duration::from_secs(20),
            "壁纸加载超时，请重试"
        );
        if self.signal.ready.get()
            && let Some(config) = self.queued.take()
        {
            let rev = self.revision;
            // Revisions prevent a late, canceled image decode from advertising
            // a paint for an entirely different theme.
            self.view
                .as_ref()
                .context("兼容渲染器未启动")?
                .evaluate_script(&format!(
                    r#"(()=>{{
                const ack=ok=>window.ipc.postMessage(String(ok?{rev}:-{rev}));
                window.LiteWallpaper.apply({config}).then(ack,()=>ack(false));
            }})()"#
                ))
                .context("发送壁纸素材失败")?;
        }
        let reply = self.signal.complete.get();
        if reply == -self.revision {
            bail!("壁纸画面未能加载，请重试")
        }
        if reply == self.revision && self.board.as_ref().is_none_or(|board| board.visible) {
            self.apply_climate()?;
            self.window.reveal()?;
            self.presented = self.revision;
            self.send_pause()?;
        }
        Ok(())
    }
    // A live HWND can outlast a lost WebView2 renderer. Progress checks are
    // asynchronous and sparse. A paused or locked desktop may stop JS entirely.
    fn check_progress(&mut self, now: Instant) -> Result<()> {
        if (self.pause != Pause::No && self.board.is_none())
            || now.saturating_duration_since(self.checked_at) < Duration::from_secs(12)
        {
            return Ok(());
        }
        if self.pending_check {
            let n = self.signal.frames.take().context("壁纸窗口没有响应")?;
            ensure!(
                self.still || self.pause != Pause::No || Some(n) != self.last_frames,
                "壁纸画面已停止更新"
            );
            self.last_frames = Some(n);
        }
        self.pending_check = true;
        self.checked_at = now;
        self.view
            .as_ref()
            .context("兼容渲染器未启动")?
            .evaluate_script(
                "if(window.LiteWallpaper?.ready)window.ipc.postMessage('frames:'+LiteWallpaper.frames)",
            )
            .context("无法读取壁纸状态")
    }
    // Keep uninterrupted playback and on-demand updates. Never suspend
    // the organizer, which must accept input even when animation is paused.
    fn memory_hint(&mut self) {
        // Trimming memory for a pause of a few seconds would only add work.
        let low = !self.interactive || !matches!(self.pause, Pause::No | Pause::Busy);
        if self.painted() && self.low_memory != low {
            if let Some(view) = &self.view {
                crate::native::webview_memory(view, low);
            }
            self.low_memory = low;
        }
    }

    pub(super) fn interaction(&mut self, enabled: bool) {
        if self.interactive != enabled {
            self.interactive = enabled;
            self.memory_hint();
        }
    }

    fn send_pause(&mut self) -> Result<()> {
        if let Some(gpu) = &mut self.gpu {
            gpu.resume();
            return Ok(());
        }
        self.memory_hint();
        self.checked_at = Instant::now();
        self.pending_check = false;
        self.last_frames = None;
        self.signal.frames.set(None);
        self.view
            .as_ref()
            .context("兼容渲染器未启动")?
            .evaluate_script(if self.pause == Pause::No {
                "window.LiteWallpaper.pause(false)"
            } else {
                "window.LiteWallpaper.pause(true)"
            })
            .context("无法切换壁纸播放状态")
    }
    pub fn set_pause(&mut self, reason: Pause) -> Result<()> {
        if self.pause != reason {
            self.pause = reason;
            if self.painted() {
                self.send_pause()?;
            }
            self.last_pointer = None;
        }
        Ok(())
    }
    pub fn mouse(&mut self, pos: Option<(i32, i32)>) {
        if self.pause != Pause::No || self.last_pointer == pos || !self.painted() {
            return;
        }
        self.last_pointer = pos;
        if self.gpu.is_some() {
            return;
        }
        let script = if let Some((x, y)) = pos {
            format!("LiteWallpaper.pointer({x}/devicePixelRatio,{y}/devicePixelRatio)")
        } else {
            "LiteWallpaper.pointer(null,null)".to_string()
        };
        if let Some(view) = &self.view {
            let _ = view.evaluate_script(&script);
        }
    }

    #[cfg(debug_assertions)]
    pub(super) fn board_input(&self, kind: &str, x: f64, y: f64, buttons: i32) -> Result<()> {
        use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
        use windows_core::{HSTRING, w};
        use wry::WebViewExtWindows;
        ensure!(self.window.organizer, "不是桌面收纳窗口");
        let event = json!({"type":kind, "button":"left","buttons":buttons,"clickCount":1,"x":x,"y":y});
        let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|result, _| result));
        unsafe {
            self.view
                .as_ref()
                .context("兼容渲染器未启动")?
                .controller()
                .CoreWebView2()?
                .CallDevToolsProtocolMethod(
                    w!("Input.dispatchMouseEvent"),
                    &HSTRING::from(event.to_string()),
                    &done,
                )?;
        }
        Ok(())
    }

    #[cfg(debug_assertions)]
    pub fn inspect_board(&self, script: &str, callback: impl Fn(String) + Send + 'static) -> Result<()> {
        ensure!(self.window.organizer, "不是桌面收纳窗口");
        self.view
            .as_ref()
            .context("兼容渲染器未启动")?
            .evaluate_script_with_callback(script, callback)?;
        Ok(())
    }
    #[cfg(debug_assertions)]
    pub fn inspect(&self, callback: impl Fn(String) + Send + 'static) -> Result<()> {
        if let Some(gpu) = &self.gpu {
            let b = self.display.bounds;
            callback(
                json!([
                    self.painted(),
                    self.pause != Pause::No,
                    gpu.frames,
                    gpu.id,
                    b.width,
                    b.height,
                    1.
                ])
                .to_string(),
            );
            return Ok(());
        }
        self.view.as_ref().context("兼容渲染器未启动")?.evaluate_script_with_callback(
            "[LiteWallpaper.ready,LiteWallpaper.paused,LiteWallpaper.frames,LiteWallpaper.theme,innerWidth,innerHeight,devicePixelRatio]",callback
        )?;
        Ok(())
    }
}
