//! Only LitePet windows change z-order. The default layer sits behind
//! Explorer's icons. The optional organizer sits over the view, leaving
//! the real desktop intact and immediately available when detached.
use super::Target;
use anyhow::{Result, bail, ensure};
use raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle};
use std::{
    num::NonZeroIsize,
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{
            LibraryLoader::GetModuleHandleW,
            Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
        },
        UI::WindowsAndMessaging::*,
    },
    core::w,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Host {
    parent: HWND,
    icons: HWND,
    // On a raised desktop both the layered icon view and the system
    // background are siblings. Our window must stay between them.
    backing: Option<HWND>,
    shell: HWND,
    pid: u32,
}

fn owner(hwnd: HWND) -> u32 {
    let mut pid = 0;
    if !hwnd.is_null() {
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
        }
    }
    pid
}
fn class_is(hwnd: HWND, class: &str) -> bool {
    let mut buf = [0; 64];
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    buf[..n.max(0) as usize].iter().copied().eq(class.encode_utf16())
}
fn child(parent: HWND, name: *const u16) -> HWND {
    unsafe { FindWindowExW(parent, null_mut(), name, null()) }
}
fn shell_view(shell: HWND, pid: u32) -> Option<Host> {
    if pid == 0 || !class_is(shell, "Progman") {
        return None;
    }
    let view = child(shell, w!("SHELLDLL_DefView"));
    if owner(view) == pid
        && unsafe { GetWindowLongW(shell, GWL_EXSTYLE) as u32 } & WS_EX_NOREDIRECTIONBITMAP != 0
    {
        let backing = child(shell, w!("WorkerW"));
        if owner(backing) != pid || unsafe { GetWindowLongW(view, GWL_EXSTYLE) as u32 } & WS_EX_LAYERED == 0 {
            return None;
        }
        return Some(Host {
            parent: shell,
            icons: view,
            backing: Some(backing),
            shell,
            pid,
        });
    }
    // Classic desktops split the icon view and the next WorkerW across
    // different top-level windows. Only trust windows from this shell.
    let mut top = unsafe { GetWindow(shell, GW_HWNDFIRST) };
    let mut icons: HWND = null_mut();
    for _ in 0..2048 {
        if top.is_null() {
            break;
        }
        if owner(top) == pid
            && unsafe { IsWindowVisible(top) } != 0
            && (top == shell || class_is(top, "WorkerW"))
        {
            if !icons.is_null() && class_is(top, "WorkerW") && child(top, w!("SHELLDLL_DefView")).is_null() {
                let mut r = RECT::default();
                if unsafe { GetClientRect(top, &mut r) } != 0
                    && r.right >= unsafe { GetSystemMetrics(SM_CXSCREEN) }
                    && r.bottom >= unsafe { GetSystemMetrics(SM_CYSCREEN) }
                {
                    return Some(Host {
                        parent: top,
                        icons,
                        backing: None,
                        shell,
                        pid,
                    });
                }
            }
            let candidate = child(top, w!("SHELLDLL_DefView"));
            if owner(candidate) == pid {
                icons = candidate;
            }
        }
        top = unsafe { GetWindow(top, GW_HWNDNEXT) };
    }
    None
}

impl Host {
    pub fn find() -> Result<Self> {
        #[cfg(any(test, debug_assertions))]
        if let Some((host, _)) = super::fixture::current() {
            return Ok(host);
        }
        let shell = unsafe { GetShellWindow() };
        let pid = owner(shell);
        ensure!(pid != 0 && class_is(shell, "Progman"), "正在等待 Windows 桌面");
        if let Some(found) = shell_view(shell, pid) {
            return Ok(found);
        }
        // Explorer's optional WorkerW protocol is not a Windows API contract.
        // Bound the wait, validate the result, and never use a foreground
        // window as a fallback if the shell does not support this layout.
        for (wparam, lparam) in [(0xD, 0), (0xD, 1), (0, 0)] {
            if owner(shell) != pid {
                break;
            }
            let mut result = 0;
            let ok = unsafe {
                SendMessageTimeoutW(
                    shell,
                    0x052c,
                    wparam,
                    lparam,
                    SMTO_ABORTIFHUNG | SMTO_BLOCK,
                    300,
                    &mut result,
                )
            };
            if let Some(found) = shell_view(shell, pid) {
                return Ok(found);
            }
            if ok == 0 {
                break;
            }
        }
        bail!("Windows 桌面尚未提供可用的壁纸层")
    }
    #[cfg(any(debug_assertions, test))]
    pub fn isolated(parent: HWND, icons: HWND) -> Self {
        assert_eq!(owner(parent), std::process::id());
        assert_eq!(owner(icons), std::process::id());
        Self {
            shell: parent,
            icons,
            parent,
            pid: std::process::id(),
            backing: None,
        }
    }
    pub fn alive(&self) -> bool {
        #[cfg(any(debug_assertions, test))]
        if self.pid == std::process::id() {
            return owner(self.parent) == self.pid
                && owner(self.icons) == self.pid
                && unsafe { GetParent(self.icons) } == self.parent;
        }
        unsafe {
            GetShellWindow() == self.shell
                && owner(self.parent) == self.pid
                && owner(self.icons) == self.pid
                && self.backing.is_none_or(|w| {
                    owner(w) == self.pid
                        && GetParent(w) == self.parent
                        && GetParent(self.icons) == self.parent
                })
        }
    }
    fn parent_for(&self, organizer: bool) -> Result<HWND> {
        if !organizer {
            return Ok(self.parent);
        }
        let parent = unsafe { GetParent(self.icons) };
        ensure!(
            owner(parent) == self.pid && (parent == self.shell || class_is(parent, "WorkerW")),
            "无法连接桌面图标层"
        );
        Ok(parent)
    }
    pub fn contains_pointer(&self, pos: POINT) -> bool {
        let hovered = unsafe { WindowFromPoint(pos) };
        hovered == self.shell
            || hovered == self.parent
            || hovered == self.icons
            || unsafe { IsChild(self.icons, hovered) } != 0
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(super) struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}
impl Area {
    pub fn covers(&self, other: &Self) -> bool {
        self.x <= other.x + 1
            && self.y <= other.y + 1
            && self.x + self.width >= other.x + other.width - 1
            && self.y + self.height >= other.y + other.height - 1
    }
    pub fn has(&self, p: POINT) -> bool {
        p.x >= self.x && p.x < self.x + self.width && p.y >= self.y && p.y < self.y + self.height
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Display {
    pub bounds: Area,
    pub work: Area,
    pub primary: bool,
}
fn area(r: RECT) -> Area {
    Area {
        x: r.left,
        y: r.top,
        width: r.right - r.left,
        height: r.bottom - r.top,
    }
}
fn union(regions: impl Iterator<Item = Area>) -> Option<Area> {
    regions.reduce(|a, b| {
        let x = a.x.min(b.x);
        let y = a.y.min(b.y);
        Area {
            x,
            y,
            width: (a.x + a.width).max(b.x + b.width) - x,
            height: (a.y + a.height).max(b.y + b.height) - y,
        }
    })
}
fn selected(mut all: Vec<Display>, target: Target) -> Vec<Display> {
    match target {
        Target::Primary => all.retain(|d| d.primary),
        Target::All => all.sort_by_key(|d| (!d.primary, d.bounds.x, d.bounds.y)),
        Target::Span => {
            if let Some(bounds) = union(all.iter().map(|d| d.bounds))
                && let Some(work) = union(all.iter().map(|d| d.work))
            {
                all = vec![Display {
                    bounds,
                    work,
                    primary: true,
                }];
            }
        }
    }
    all
}
pub(super) fn displays(target: Target) -> Vec<Display> {
    #[cfg(any(test, debug_assertions))]
    if let Some((_, display)) = super::fixture::current() {
        return vec![display];
    }
    unsafe extern "system" fn add(m: HMONITOR, _: HDC, _: *mut RECT, ctx: LPARAM) -> i32 {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if unsafe { GetMonitorInfoW(m, &mut info) } != 0 {
            let bounds = area(info.rcMonitor);
            if bounds.width > 0 && bounds.height > 0 {
                let display = Display {
                    bounds,
                    work: area(info.rcWork),
                    primary: info.dwFlags & MONITORINFOF_PRIMARY != 0,
                };
                unsafe { (*(ctx as *mut Vec<Display>)).push(display) }
            }
        }
        1
    }
    let mut all = Vec::<Display>::new();
    unsafe {
        EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(add),
            (&mut all as *mut Vec<Display>) as _,
        );
    }
    selected(all, target)
}
// A maximized window on a second monitor can cover it without ever taking
// focus. Examine only the bounds of ordinary, visible windows. Skip overlay
// windows, color keys and per-pixel alpha surfaces, which can look fullscreen.
pub(super) fn opaque_windows() -> Vec<Area> {
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> i32 {
        use crate::native::visibility::{bounds, ordinary, visible};
        let ex = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
        if ex & (WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW) != 0 || !visible(hwnd) || !ordinary(hwnd) {
            return 1;
        }
        if ex & WS_EX_LAYERED != 0 {
            let (mut opacity, mut flags) = (0, 0);
            if unsafe { GetLayeredWindowAttributes(hwnd, null_mut(), &mut opacity, &mut flags) } == 0
                || flags & LWA_COLORKEY != 0
                || flags & LWA_ALPHA == 0
                || opacity != 255
            {
                return 1;
            }
        }
        if let Some(r) = bounds(hwnd) {
            // EnumWindows borrows this vector synchronously.
            unsafe {
                (&mut *(data as *mut Vec<Area>)).push(area(r));
            }
        }
        1
    }
    let mut windows = Vec::<Area>::new();
    unsafe {
        EnumWindows(Some(visit), (&raw mut windows) as LPARAM);
    }
    windows
}
pub(super) fn covered(screens: &[Display], windows: &[Area]) -> bool {
    !screens.is_empty()
        && screens
            .iter()
            .all(|screen| windows.iter().any(|area| area.covers(&screen.work)))
}
pub(super) fn on_battery() -> bool {
    let mut power = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut power) != 0 && power.ACLineStatus == 0 && power.BatteryFlag != 128 }
}
pub(super) fn pointer() -> Option<POINT> {
    let mut pos = POINT::default();
    (unsafe { GetCursorPos(&mut pos) } != 0).then_some(pos)
}
const WINDOW_CLASS: *const u16 = w!("LitePet.Wallpaper");
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if let Some(result) = super::organizer::input::event(hwnd, msg, w, l) {
        return result;
    }
    match msg {
        WM_NCHITTEST | WM_MOUSEACTIVATE
            if unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 } & WS_EX_TRANSPARENT != 0 =>
        {
            if msg == WM_NCHITTEST {
                HTTRANSPARENT as _
            } else {
                MA_NOACTIVATE as _
            }
        }
        WM_ERASEBKGND => 1,
        _ => unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
}

/// A child of the desktop disappears with us, even on abnormal exit.
pub(super) struct Window {
    pub hwnd: HWND,
    host: Host,
    parent: HWND,
    pub organizer: bool,
    token: usize,
}
impl HasWindowHandle for Window {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let handle = NonZeroIsize::new(self.hwnd as isize).ok_or(HandleError::Unavailable)?;
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(Win32WindowHandle::new(handle))) })
    }
}
impl Window {
    pub fn create(host: Host, display: Display, organizer: bool) -> Result<Self> {
        ensure!(host.alive(), "桌面正在重新加载");
        let b = display.bounds;
        let parent = host.parent_for(organizer)?;
        let ex = WS_EX_TOOLWINDOW
            | WS_EX_LAYERED
            | if organizer {
                0
            } else {
                WS_EX_NOACTIVATE | WS_EX_TRANSPARENT
            };
        let flags = WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN | if organizer { 0 } else { WS_DISABLED };
        let hwnd = unsafe {
            let instance = GetModuleHandleW(null());
            let wc = WNDCLASSW {
                hInstance: instance,
                lpszClassName: WINDOW_CLASS,
                lpfnWndProc: Some(proc),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                ..Default::default()
            };
            ensure!(
                RegisterClassW(&wc) != 0 || GetLastError() == ERROR_CLASS_ALREADY_EXISTS,
                "无法注册壁纸窗口"
            );
            let mut pos = POINT { x: b.x, y: b.y };
            MapWindowPoints(null_mut(), parent, &mut pos, 1);
            CreateWindowExW(
                ex,
                WINDOW_CLASS,
                w!("LitePet · Wallpaper"),
                flags,
                pos.x,
                pos.y,
                b.width,
                b.height,
                parent,
                null_mut(),
                instance,
                null(),
            )
        };
        ensure!(
            !hwnd.is_null(),
            "无法创建桌面壁纸窗口（{}）",
            std::io::Error::last_os_error()
        );
        let token = uuid::Uuid::new_v4().as_u128() as usize | 1;
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, token as isize);
        }
        let window = Self {
            hwnd,
            host,
            parent,
            organizer,
            token,
        };
        ensure!(
            unsafe { SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA) } != 0,
            "无法设置桌面壁纸透明度"
        );
        window.place()?;
        Ok(window)
    }
    fn valid(&self) -> bool {
        unsafe {
            IsWindow(self.hwnd) != 0 && GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) as usize == self.token
        }
    }
    pub fn mounted(&self) -> bool {
        self.valid()
            && unsafe { GetParent(self.hwnd) } == self.parent
            && (!self.organizer || unsafe { GetParent(self.host.icons) } == self.parent)
    }
    pub fn hit(&self, point: POINT) -> bool {
        let h = unsafe { WindowFromPoint(point) };
        h == self.hwnd || unsafe { IsChild(self.hwnd, h) } != 0
    }
    pub fn placed(&self) -> bool {
        if !self.mounted() {
            return false;
        }
        if self.organizer {
            let mut next = unsafe { GetTopWindow(self.parent) };
            for _ in 0..256 {
                if next == self.hwnd {
                    return true;
                }
                if next.is_null() || next == self.host.icons {
                    return false;
                }
                next = unsafe { GetWindow(next, GW_HWNDNEXT) };
            }
            return false;
        }
        if let Some(backing) = self.host.backing {
            let mut next = unsafe { GetWindow(self.host.icons, GW_HWNDNEXT) };
            let mut found = false;
            for _ in 0..256 {
                if next == self.hwnd {
                    found = true
                }
                if next == backing {
                    return found;
                }
                if next.is_null() {
                    return false;
                }
                next = unsafe { GetWindow(next, GW_HWNDNEXT) };
            }
            false
        } else {
            true
        }
    }
    pub fn place(&self) -> Result<()> {
        ensure!(self.mounted(), "壁纸窗口已断开");
        let after = if !self.organizer && self.host.backing.is_some() {
            self.host.icons
        } else {
            HWND_TOP
        };
        let ok = unsafe {
            SetWindowPos(
                self.hwnd,
                after,
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW,
            )
        };
        ensure!(ok != 0 && self.placed(), "壁纸窗口层级异常");
        Ok(())
    }
    pub fn reveal(&self) -> Result<()> {
        ensure!(
            self.placed() && unsafe { SetLayeredWindowAttributes(self.hwnd, 0, 255, LWA_ALPHA) } != 0,
            "壁纸层未就绪"
        );
        Ok(())
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        if self.valid() {
            unsafe {
                ShowWindow(self.hwnd, SW_HIDE);
                DestroyWindow(self.hwnd);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn screen(x: i32, y: i32, primary: bool) -> Display {
        let b = Area {
            x,
            y,
            width: 1920,
            height: 1080,
        };
        Display {
            bounds: b,
            work: Area { height: 1040, ..b },
            primary,
        }
    }
    #[test]
    fn handles_offset_and_stacked_displays() {
        let all = vec![
            screen(-1920, -320, false),
            screen(0, 0, true),
            screen(0, 1080, false),
        ];
        assert_eq!(selected(all.clone(), Target::Primary), vec![all[1]]);
        assert_eq!(selected(all.clone(), Target::All).first(), Some(&all[1]));
        assert_eq!(
            selected(all, Target::Span)[0].bounds,
            Area {
                x: -1920,
                y: -320,
                width: 3840,
                height: 2480
            }
        );
    }
    #[test]
    fn shared_wallpaper_pauses_only_when_all_monitors_are_covered() {
        let a = screen(-1920, 220, false);
        let b = screen(0, 0, true);
        let monitors = [a, b];
        assert!(!covered(&monitors, &[a.bounds]));
        assert!(covered(&monitors, &[a.work, b.bounds]));
        assert!(covered(&[b], &[b.work, a.work]));
        assert!(!covered(&[b], &[a.work]));
        assert!(!covered(&[], &[a.work]));
    }
    #[test]
    fn cover_does_not_cross_monitor_boundaries() {
        let left = screen(-1920, 0, false);
        let right = screen(0, 0, true);
        assert!(left.bounds.covers(&left.work));
        assert!(!left.bounds.covers(&right.work));
        assert!(!right.work.covers(&right.bounds));
        assert!(!left.bounds.has(POINT { x: 0, y: 12 }));
    }
}
