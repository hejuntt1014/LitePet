//! A transparent, game-only window. The native house owns all other controls.
use super::*;
#[cfg(debug_assertions)]
mod playback_test;
use raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle};
use serde_json::{Value, json};
use std::num::NonZeroIsize;
use wry::{Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows, dpi::PhysicalSize};

struct Parent(HWND);
impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = Win32WindowHandle::new(NonZeroIsize::new(self.0 as isize).ok_or(HandleError::Unavailable)?);
        // SAFETY: this object owns the window and lives longer than the WebView.
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(raw)) })
    }
}
impl Drop for Parent {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}

pub struct Panel {
    view: WebView,
    _context: WebContext,
    minimized: std::cell::Cell<bool>,
    parent: Parent,
    pub ready: bool,
    #[cfg(debug_assertions)]
    pub(super) isolated: bool,
}

#[cfg(debug_assertions)]
pub(super) fn isolated_left(width: i32) -> i32 {
    (unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) }) - width - 200
}

#[cfg(debug_assertions)]
fn offscreen(hwnd: HWND) -> bool {
    let mut rect = RECT::default();
    unsafe {
        GetWindowRect(hwnd, &mut rect) != 0
            && rect.right <= GetSystemMetrics(SM_XVIRTUALSCREEN) - 100
            && GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE != 0
            && GetForegroundWindow() != hwnd
    }
}

#[cfg(debug_assertions)]
fn silence_test_view(view: &WebView) -> Result<()> {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_8;
    use windows_core::{BOOL, Interface};
    use wry::WebViewExtWindows;

    let mut muted = BOOL::default();
    unsafe {
        let core: ICoreWebView2_8 = view.controller().CoreWebView2()?.cast()?;
        core.SetIsMuted(true)?;
        core.IsMuted(&mut muted)?;
    }
    ensure!(muted.as_bool(), "Unable to mute the isolated game");
    Ok(())
}

fn content(token: &str) -> String {
    include_str!("../../ui/player.html")
        .replace("/*PLAYER_CSS*/", include_str!("../../ui/player.css"))
        .replace(
            "/*PLAYER_JS*/",
            &include_str!("../../ui/player.js").replace("</script", r"<\/script"),
        )
        .replace("__IPC_NONCE__", token)
}

fn command(raw: &str, token: &str) -> Option<Value> {
    // A3 needs space for local tensor payloads. All other page events have
    // much smaller field limits enforced by the host and the game runtime.
    if raw.len() > 24 * 1024 * 1024 {
        return None;
    }
    let mut message = serde_json::from_str::<Value>(raw).ok()?;
    if message["nonce"].as_str() != Some(token) {
        return None;
    }
    match message["action"].as_str()? {
        "ready" | "player.drag" | "player.collapse" | "game.document" | "game.infer" | "game.mounted"
        | "game.event" | "game.answer" | "game.resume" | "game.close" => {}
        #[cfg(debug_assertions)]
        "qa" => {}
        _ => return None,
    }
    message.as_object_mut()?.remove("nonce");
    Some(message)
}

fn bounds(hwnd: HWND) -> Rect {
    let mut r = RECT::default();
    unsafe {
        GetClientRect(hwnd, &mut r);
    }
    Rect {
        size: PhysicalSize::new(r.right.max(1) as u32, r.bottom.max(1) as u32).into(),
        ..Default::default()
    }
}
impl Panel {
    pub(super) fn window(home: &Path, logical: [f32; 2]) -> Result<Self> {
        let class = wide("LitePet.Game");
        #[cfg(debug_assertions)]
        let isolated = std::env::args_os().any(|arg| arg == "--smoke");
        #[cfg(not(debug_assertions))]
        let isolated = false;
        let position = (0, WS_EX_TOPMOST | WS_EX_TOOLWINDOW);
        #[cfg(debug_assertions)]
        let position = if isolated {
            (
                isolated_left(logical[0] as i32),
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            )
        } else {
            position
        };
        let hwnd = unsafe {
            let wc = WNDCLASSW {
                hInstance: instance(),
                lpszClassName: class.as_ptr(),
                hIcon: LoadIconW(instance(), 1usize as _),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                lpfnWndProc: Some(dispatch),
                ..Default::default()
            };
            RegisterClassW(&wc);
            // Player::follow sets monitor-specific bounds and shape before
            // the first show, once the WebView has signaled readiness.
            let hwnd = CreateWindowExW(
                position.1,
                class.as_ptr(),
                wide("LitePet · 小游戏").as_ptr(),
                WS_POPUP | WS_CLIPCHILDREN,
                position.0,
                0,
                logical[0] as i32,
                logical[1] as i32,
                null_mut(),
                null_mut(),
                instance(),
                null(),
            );
            ensure!(!hwnd.is_null(), "无法创建游戏窗口");
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, GAME);
            hwnd
        };
        let parent = Parent(hwnd);
        #[cfg(debug_assertions)]
        if isolated {
            ensure!(offscreen(hwnd), "Game test window is not offscreen");
        }
        let mut context = WebContext::new(Some(home.join("webview")));
        let token = uuid::Uuid::new_v4().simple().to_string();
        let first = std::cell::Cell::new(true);
        let builder = WebViewBuilder::new_with_web_context(&mut context);
        #[cfg(debug_assertions)]
        let builder = if isolated {
            // Offscreen WebView2 documents must keep their animation clocks
            // running for the local card engine and its visibility tests.
            builder.with_additional_browser_args(concat!(
                "--disable-background-timer-throttling --disable-backgrounding-occluded-windows ",
                "--disable-renderer-backgrounding --disable-features=CalculateNativeWinOcclusion"
            ))
        } else {
            builder
        };
        let view = builder
            .with_html(content(&token))
            .with_transparent(true)
            .with_bounds(bounds(hwnd))
            .with_incognito(true)
            .with_focused(!isolated)
            .with_default_context_menus(false)
            .with_general_autofill_enabled(false)
            .with_browser_accelerator_keys(false)
            .with_devtools(false)
            .with_permission_handler(|_| wry::PermissionResponse::Deny)
            .with_navigation_handler(move |url| {
                let initial = first.replace(false);
                matches!(url.as_str(), "about:blank" | "about:srcdoc")
                    || initial && url.starts_with("data:text/html")
            })
            .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
            .with_download_started_handler(|_, _| false)
            .with_ipc_handler(move |request| {
                let Some(msg) = command(request.body(), &token) else {
                    return;
                };
                push(Event::Player(hwnd, msg));
                unsafe {
                    PostMessageW(hwnd, IPC, 0, 0);
                }
            })
            .build_as_child(&parent)
            .map_err(|_| {
                anyhow::anyhow!("无法打开游戏，请确认系统安装了 Microsoft Edge WebView2 运行时。")
            })?;
        #[cfg(debug_assertions)]
        if isolated && !std::env::args_os().any(|arg| arg == "--exercise-sound") {
            // This runs before the first game document is supplied.
            silence_test_view(&view)?;
        }
        Ok(Self {
            view,
            _context: context,
            minimized: std::cell::Cell::new(false),
            parent,
            ready: false,
            #[cfg(debug_assertions)]
            isolated,
        })
    }

    pub fn hwnd(&self) -> HWND {
        self.parent.0
    }

    pub fn focus(&self) {
        #[cfg(debug_assertions)]
        if self.isolated {
            if offscreen(self.hwnd()) {
                unsafe {
                    ShowWindow(self.hwnd(), SW_SHOWNOACTIVATE);
                }
            }
            return;
        }
        unsafe {
            ShowWindow(
                self.hwnd(),
                if IsIconic(self.hwnd()) != 0 {
                    SW_RESTORE
                } else {
                    SW_SHOW
                },
            );
            if self.minimized.get() {
                self.resize()
            }
            SetForegroundWindow(self.hwnd());
            let _ = self.view.focus();
        }
    }

    pub fn resize(&self) {
        #[cfg(debug_assertions)]
        if self.isolated && !offscreen(self.hwnd()) {
            unsafe {
                ShowWindow(self.hwnd(), SW_HIDE);
            }
            return;
        }
        let minimized = unsafe { IsIconic(self.hwnd()) != 0 };
        if !minimized {
            let _ = self.view.set_bounds(bounds(self.hwnd()));
        }
        if self.minimized.get() != minimized && self.view.set_visible(!minimized).is_ok() {
            self.minimized.set(minimized);
            webview_memory(&self.view, minimized);
        }
    }

    pub fn send(&self, name: &str, value: &Value) {
        if !self.ready {
            return;
        }
        // Text chunks contain arbitrary game markup. Pass them only as JSON
        // data to the host, never as executable fragments or top-level HTML.
        let payload = json!([name, value]).to_string();
        let _ = self
            .view
            .evaluate_script(&format!("window.LP.receive(...JSON.parse({}));", json!(payload)));
    }

    #[cfg(debug_assertions)]
    pub(crate) fn check_isolation(&self) -> Result<()> {
        ensure!(
            self.isolated && offscreen(self.hwnd()),
            "Game test window is not isolated"
        );
        Ok(())
    }

    #[cfg(debug_assertions)]
    pub fn evaluate(&self, script: &str) {
        if let Err(error) = self.view.evaluate_script(script) {
            eprintln!("Game script failed: {error}");
        }
    }

    #[cfg(debug_assertions)]
    pub fn probe(&self) {
        let _=self.view.evaluate_script_with_callback(
            "[document.readyState,typeof window.ipc,typeof window.LP,window.LP?.state.page,document.querySelector('.gp-window')?.dataset.ready,innerWidth,innerHeight]",
            |state|eprintln!("Game window probe {state}"),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_authenticated_player_messages_are_routed() {
        let key = "session-1";
        for msg in [
            json!({"action":"ready"}),
            json!({"nonce":"stale","action":"game.close"}),
            json!({"nonce":key,"action":"game.build"}),
            json!({"nonce":key,"action":"model.save"}),
            json!({"nonce":key,"action":"page"}),
        ] {
            assert!(command(&msg.to_string(), key).is_none());
        }
        let data =
            json!({"action":"game.event","session":"board","event":{"type":"save","data":{"word":"🃏"}}});
        let mut signed = data.clone();
        signed["nonce"] = key.into();
        assert_eq!(command(&signed.to_string(), key), Some(data));
    }
}
