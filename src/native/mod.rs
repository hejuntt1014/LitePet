pub(crate) mod control;
pub mod frame;
pub use control::Control;
mod hover;
mod layer;
pub(crate) mod power;
mod quick;
pub(crate) mod visibility;
pub use hover::Hover;
pub use quick::{Quick, QuickAction};
mod panel;
mod player;
pub(crate) use layer::text_mask;
pub use layer::{Layer, balloon};
pub use player::Player;

use anyhow::{Result, bail, ensure};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::Dialogs::*,
        HiDpi::*,
        Input::KeyboardAndMouse::{ReleaseCapture, SetCapture},
        Shell::*,
        WindowsAndMessaging::*,
    },
};

pub(crate) fn webview_memory(view: &wry::WebView, inactive: bool) {
    use wry::{MemoryUsageLevel, WebViewExtWindows};
    let level = if inactive {
        MemoryUsageLevel::Low
    } else {
        MemoryUsageLevel::Normal
    };
    let _ = view.set_memory_usage_level(level);
}

pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
fn instance() -> HINSTANCE {
    unsafe { GetModuleHandleW(null()) }
}
pub fn dpi(hwnd: HWND) -> u32 {
    unsafe { GetDpiForWindow(hwnd) }.max(96)
}
pub fn system_dpi() -> u32 {
    unsafe { GetDpiForSystem() }.max(96)
}
pub fn alert(text: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(text).as_ptr(),
            wide("LitePet").as_ptr(),
            MB_OK | MB_ICONWARNING,
        );
    }
}
pub fn work_area(x: i32, y: i32) -> RECT {
    unsafe {
        let monitor = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        GetMonitorInfoW(monitor, &mut info);
        info.rcWork
    }
}

const TRAY: u32 = WM_APP + 12;
const WAKE: u32 = WM_APP + 13;
const IPC: u32 = WM_APP + 14;
const GAME: isize = 2719;
const SPRITE: isize = 2720;
#[derive(Clone, Copy)]
pub enum Mouse {
    Down,
    Move,
    Up,
    Double,
}
pub enum Event {
    Activate,
    Wake(&'static str),
    WindowChanged,
    DisplaysChanged,
    Power(power::Change),
    Menu,
    Close,
    Resize,
    Quit,
    Notify,
    Scale(i32),
    Pointer(HWND, Mouse, i32, i32),
    Player(HWND, serde_json::Value),
    PlayerClose(HWND),
    Drop(Vec<PathBuf>),
    Command(serde_json::Value),
}
thread_local! {
    static QUEUE:RefCell<Vec<Event>>=const { RefCell::new(Vec::new()) };
    static RESTART:std::cell::Cell<u32>=const {std::cell::Cell::new(0)};
}
fn push(event: Event) {
    QUEUE.with(|q| q.borrow_mut().push(event))
}
pub fn drain() -> Vec<Event> {
    QUEUE.with(|q| std::mem::take(&mut *q.borrow_mut()))
}
pub fn process() -> bool {
    unsafe {
        let mut msg = MSG::default();
        if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
            return false;
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    true
}
pub(crate) fn drop_paths(drop: HDROP) -> Vec<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let mut paths = Vec::new();
    unsafe {
        let n = DragQueryFileW(drop, u32::MAX, null_mut(), 0);
        for i in 0..n.min(11) {
            let size = DragQueryFileW(drop, i, null_mut(), 0);
            let mut buf = vec![0u16; size as usize + 1];
            let len = DragQueryFileW(drop, i, buf.as_mut_ptr(), size + 1);
            paths.push(std::ffi::OsString::from_wide(&buf[..len as usize]).into());
        }
        DragFinish(drop);
    }
    paths
}

// Queue work until DispatchMessage returns. A native menu, file dialog or
// WebView creation can start a nested event loop, including during resize.
unsafe extern "system" fn dispatch(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let role = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
        let is_panel = role == GAME;
        match msg {
            WAKE if w == PAGES.len() => push(Event::Activate),
            WAKE => push(Event::Wake(PAGES.get(w).copied().unwrap_or("home"))),
            WM_WTSSESSION_CHANGE if role == SPRITE => {
                if let Some(change) = power::session(w as u32) {
                    push(Event::Power(change));
                }
            }
            WM_POWERBROADCAST if role == SPRITE => {
                if let Some(change) = power::broadcast(w as u32, l) {
                    push(Event::Power(change));
                }
                return 1;
            }
            WM_DISPLAYCHANGE if role == SPRITE => push(Event::DisplaysChanged),
            IPC => {}
            WM_CLOSE if role == GAME => push(Event::PlayerClose(hwnd)),
            WM_CLOSE | WM_ENDSESSION => push(Event::Quit),
            WM_SIZE if is_panel => push(Event::Resize),
            WM_MOUSEWHEEL if !is_panel && w & 8 != 0 => push(Event::Scale((w >> 16) as i16 as i32)),
            WM_DROPFILES => push(Event::Drop(drop_paths(w as HDROP))),
            WM_RBUTTONUP if !is_panel => push(Event::Menu),
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_MOUSEMOVE | WM_LBUTTONUP if !is_panel => {
                let action = match msg {
                    WM_LBUTTONDOWN => {
                        SetCapture(hwnd);
                        Mouse::Down
                    }
                    WM_LBUTTONUP => {
                        ReleaseCapture();
                        Mouse::Up
                    }
                    WM_LBUTTONDBLCLK => Mouse::Double,
                    _ if w & 1 != 0 => Mouse::Move,
                    _ => return 0,
                };
                let mut pos = POINT::default();
                GetCursorPos(&mut pos);
                push(Event::Pointer(hwnd, action, pos.x, pos.y));
            }
            WM_MOUSEACTIVATE if !is_panel => return MA_NOACTIVATE as _,
            TRAY => match l as u32 {
                WM_LBUTTONUP => push(Event::Wake("home")),
                WM_RBUTTONUP | WM_CONTEXTMENU => push(Event::Menu),
                _ => {}
            },
            WM_TIMER => {}
            _ if msg != 0 && RESTART.with(|v| v.get()) == msg && role == SPRITE => push(Event::Notify),
            _ => return DefWindowProcW(hwnd, msg, w, l),
        }
    }
    0
}
use crate::launch::PAGES;

pub struct Desktop {
    pub class: Vec<u16>,
    pub power: power::Watch,
    pub main: Layer,
    pub tip: Layer,
    tray: NOTIFYICONDATAW,
    interval: u32,
}
impl Desktop {
    pub fn start(profile: &str, launch: crate::launch::Mode) -> Result<Option<Self>> {
        use crate::launch::Mode;
        unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let class = wide(&format!("LitePet.Sprites.{profile}"));
            let found = FindWindowW(class.as_ptr(), wide("LitePet · Desktop").as_ptr());
            if !found.is_null() {
                let target = match launch {
                    Mode::Autostart => return Ok(None),
                    Mode::Manual => PAGES.len(),
                    Mode::Page(page) => PAGES.iter().position(|&p| p == page).unwrap_or(0),
                };
                let mut pid = 0;
                GetWindowThreadProcessId(found, &mut pid);
                if pid != 0 {
                    AllowSetForegroundWindow(pid);
                }
                PostMessageW(found, WAKE, target, 0);
                return Ok(None);
            }
            RESTART.with(|v| v.set(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr())));
            let mut icon = LoadIconW(instance(), 1usize as _);
            if icon.is_null() {
                icon = LoadIconW(null_mut(), IDI_APPLICATION);
            }
            let wc = WNDCLASSW {
                hInstance: instance(),
                lpszClassName: class.as_ptr(),
                style: CS_DBLCLKS,
                hCursor: LoadCursorW(null_mut(), IDC_HAND),
                hIcon: icon,
                lpfnWndProc: Some(dispatch),
                ..Default::default()
            };
            ensure!(RegisterClassW(&wc) != 0, "无法注册桌面窗口");
            let main = Layer::new(&class, "LitePet · Desktop")?;
            SetWindowLongPtrW(main.hwnd, GWLP_USERDATA, SPRITE);
            let power = power::Watch::new(main.hwnd);
            let tip = Layer::new(&class, "LitePet · Bubble")?;
            DragAcceptFiles(main.hwnd, 1);
            let mut tray = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as _,
                hWnd: main.hwnd,
                uID: 1,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: TRAY,
                hIcon: icon,
                ..Default::default()
            };
            let name = wide("LitePet · 桌面宠物");
            tray.szTip[..name.len()].copy_from_slice(&name);
            let mut desktop = Self {
                class,
                power,
                main,
                tip,
                tray,
                interval: 0,
            };
            if profile == "Default" {
                desktop.notify();
            }
            desktop.rate(30);
            Ok(Some(desktop))
        }
    }
    pub fn rate(&mut self, interval: u32) {
        if interval != self.interval {
            self.interval = interval;
            unsafe {
                SetTimer(self.main.hwnd, 1, interval, None);
            }
        }
    }
    pub fn notify_line(&self, text: &str) {
        let mut data = self.tray;
        data.uFlags = NIF_INFO;
        data.dwInfoFlags = NIIF_INFO;
        let title = wide("LitePet");
        data.szInfoTitle[..title.len()].copy_from_slice(&title);
        for (target, c) in data.szInfo.iter_mut().take(255).zip(text.encode_utf16()) {
            *target = c;
        }
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &data);
        }
    }
    pub fn notify(&self) {
        unsafe {
            Shell_NotifyIconW(NIM_ADD, &self.tray);
        }
    }
    pub(crate) fn hide_tray(&self) {
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &self.tray);
        }
    }
    pub fn menu(
        &self,
        shown: bool,
        sleeping: bool,
        focus: bool,
        wallpaper: bool,
        paused: bool,
        organizing: bool,
    ) -> u32 {
        unsafe {
            let menu = CreatePopupMenu();
            for (id, name) in [
                (1, "桌面宠物"),
                (2, "快速提问"),
                (14, "宠物对话"),
                (15, "临时处理文字"),
                (0, ""),
                (3, "创建宠物…"),
                (16, "换宠物"),
                (4, "小伙伴"),
                (5, "小游戏"),
                (0, ""),
                (6, "摸摸头"),
                (7, "喂零食"),
                (8, if sleeping { "叫醒" } else { "休息一会儿" }),
                (9, if focus { "停止计时" } else { "开始专注" }),
                (0, ""),
                (10, "回到主屏幕"),
                (11, if shown { "隐藏宠物" } else { "显示宠物" }),
                (17, "外观…"),
                (18, "桌面壁纸…"),
                (22, "天气与四季…"),
                (
                    21,
                    if organizing {
                        "恢复系统图标"
                    } else {
                        "桌面收纳…"
                    },
                ),
                (
                    19,
                    if !wallpaper {
                        "启用动态壁纸"
                    } else if paused {
                        "继续播放壁纸"
                    } else {
                        "暂停动态壁纸"
                    },
                ),
                (
                    if wallpaper { 20 } else { 0 },
                    if wallpaper { "关闭动态壁纸" } else { "" },
                ),
                (12, "设置…"),
                (0, ""),
                (13, "退出 LitePet"),
            ] {
                AppendMenuW(
                    menu,
                    if id == 0 { MF_SEPARATOR } else { MF_STRING },
                    id,
                    wide(name).as_ptr(),
                );
            }
            let mut pos = POINT::default();
            GetCursorPos(&mut pos);
            SetForegroundWindow(self.main.hwnd);
            let action = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
                pos.x,
                pos.y,
                0,
                self.main.hwnd,
                null(),
            ) as u32;
            PostMessageW(self.main.hwnd, WM_NULL, 0, 0);
            DestroyMenu(menu);
            action
        }
    }
}
impl Drop for Desktop {
    fn drop(&mut self) {
        unsafe {
            KillTimer(self.main.hwnd, 1);
        }
        self.hide_tray();
    }
}

pub fn choose_backup(owner: HWND) -> Result<Option<PathBuf>> {
    use std::os::windows::ffi::OsStringExt;
    let mut file = vec![0u16; 32768];
    let filter = wide("LitePet (*.litebackup)\0*.litebackup\0");
    let mut dlg = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as _,
        hwndOwner: owner,
        lpstrFile: file.as_mut_ptr(),
        nMaxFile: file.len() as _,
        lpstrFilter: filter.as_ptr(),
        Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    if unsafe { GetOpenFileNameW(&mut dlg) } == 0 {
        return Ok(None);
    }
    let end = file.iter().position(|v| *v == 0).unwrap_or(file.len());
    Ok(Some(std::ffi::OsString::from_wide(&file[..end]).into()))
}

pub fn save_as(owner: HWND, name: &str, extension: &str, bytes: &[u8]) -> Result<bool> {
    use std::os::windows::ffi::OsStringExt;
    let safe: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' '))
        .take(48)
        .collect();
    let default = wide(&format!(
        "{}.{extension}",
        if safe.trim().is_empty() {
            "LitePet"
        } else {
            safe.trim()
        }
    ));
    let mut file = vec![0u16; 32768];
    file[..default.len()].copy_from_slice(&default);
    let ext = wide(extension);
    let filter = wide(&format!("LitePet (*.{extension})\0*.{extension}\0"));
    let mut dlg = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as _,
        hwndOwner: owner,
        lpstrFile: file.as_mut_ptr(),
        nMaxFile: file.len() as _,
        lpstrDefExt: ext.as_ptr(),
        lpstrFilter: filter.as_ptr(),
        Flags: OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    if unsafe { GetSaveFileNameW(&mut dlg) } == 0 {
        return Ok(false);
    }
    let end = file.iter().position(|v| *v == 0).unwrap_or(file.len());
    let path = std::ffi::OsString::from_wide(&file[..end]);
    std::fs::write(path, bytes)?;
    Ok(true)
}
