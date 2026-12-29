//! Win32 access for screen-space motion. Window identity includes the owner
//! PID so a stale handle cannot attach a game to a different application.
use super::{
    Point, Rect,
    geometry::{Desktop, Display, Survey, Window},
};
use crate::native::visibility::{bounds, ordinary, visible};
use std::{
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, POINT, RECT},
    Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO},
    UI::{
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON, VK_XBUTTON1, VK_XBUTTON2,
        },
        WindowsAndMessaging::{
            EnumWindows, GWL_EXSTYLE, GWL_STYLE, GetCursorPos, GetForegroundWindow,
            GetLayeredWindowAttributes, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW,
            GetWindowThreadProcessId, IsIconic, IsWindowVisible, IsZoomed, LWA_ALPHA, SWP_ASYNCWINDOWPOS,
            SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SetCursorPos, SetWindowPos,
            WS_CAPTION, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
        },
    },
};

pub(super) struct Windows;

fn rect(r: RECT) -> Rect {
    Rect {
        left: r.left as f32,
        top: r.top as f32,
        right: r.right as f32,
        bottom: r.bottom as f32,
    }
}

fn frame(h: HWND) -> Option<Rect> {
    bounds(h).map(rect)
}

fn pid(h: HWND) -> u32 {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(h, &mut pid);
    }
    pid
}

fn transparent(h: HWND, ex: u32) -> bool {
    let (mut opacity, mut flags) = (0, 0);
    ex & WS_EX_TRANSPARENT != 0
        || ex & WS_EX_LAYERED != 0
            && unsafe {
                GetLayeredWindowAttributes(h, null_mut(), &mut opacity, &mut flags) != 0
                    && flags & LWA_ALPHA != 0
                    && opacity == 0
            }
}

fn window(h: HWND) -> Option<Window> {
    let pid = pid(h);
    if pid == 0 || pid == std::process::id() || !visible(h) {
        return None;
    }
    let ex = unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } as u32;
    if ex & WS_EX_TOOLWINDOW != 0
        || transparent(h, ex)
        || unsafe { GetWindowTextLengthW(h) } <= 0
        || !ordinary(h)
    {
        return None;
    }
    let rect = frame(h)?;
    (rect.width() >= 160. && rect.height() >= 90.).then(|| Window {
        id: h as isize,
        pid,
        rect,
        maximized: unsafe { IsZoomed(h) != 0 },
    })
}

unsafe extern "system" fn screen(monitor: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> i32 {
    // SAFETY: EnumDisplayMonitors executes synchronously with this Vec alive.
    let displays = unsafe { &mut *(data as *mut Vec<Display>) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(monitor, &mut info) } != 0 {
        let d = Display {
            work: rect(info.rcWork),
            full: rect(info.rcMonitor),
        };
        if info.dwFlags & 1 != 0 {
            displays.insert(0, d)
        } else {
            displays.push(d)
        }
    }
    1
}

unsafe extern "system" fn visit(h: HWND, data: LPARAM) -> i32 {
    if let Some(win) = window(h) {
        // SAFETY: EnumWindows borrows the vector until it returns.
        unsafe { (&mut *(data as *mut Vec<Window>)).push(win) };
    }
    1
}

fn user_input() -> bool {
    [
        VK_LBUTTON,
        VK_RBUTTON,
        VK_MBUTTON,
        VK_XBUTTON1,
        VK_XBUTTON2,
        VK_ESCAPE,
    ]
    .into_iter()
    .any(|key| unsafe { GetAsyncKeyState(i32::from(key)) < 0 })
}

struct Occlusion {
    target: HWND,
    area: Rect,
    clear: bool,
}

/// Verify the live contact band in z order, including transient tooltips
/// and untitled popups left out of the slower ledge scan.
unsafe extern "system" fn occlusion(h: HWND, data: LPARAM) -> i32 {
    let hit = unsafe { &mut *(data as *mut Occlusion) };
    if h == hit.target {
        hit.clear = true;
        return 0;
    }
    if pid(h) == std::process::id() || unsafe { IsWindowVisible(h) == 0 || IsIconic(h) != 0 } {
        return 1;
    }
    let r = hit.area;
    let overlaps = |s: Rect| s.left < r.right && s.right > r.left && s.top < r.bottom && s.bottom > r.top;
    let mut outer = RECT::default();
    if unsafe { GetWindowRect(h, &mut outer) } == 0 || !overlaps(rect(outer)) {
        return 1;
    }
    let ex = unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } as u32;
    i32::from(!visible(h) || transparent(h, ex) || frame(h).is_some_and(|f| !overlaps(f)))
}

impl Desktop for Windows {
    fn survey(&mut self, windows: bool) -> Survey {
        let mut out = Survey::default();
        unsafe {
            EnumDisplayMonitors(
                null_mut(),
                null(),
                Some(screen),
                (&raw mut out.displays) as LPARAM,
            );
            if windows {
                EnumWindows(Some(visit), (&raw mut out.windows) as LPARAM);
            }
            let h = GetForegroundWindow();
            if !h.is_null() && pid(h) != std::process::id() && visible(h) && ordinary(h) {
                out.foreground = frame(h);
            }
        }
        out
    }

    fn cursor(&mut self) -> Option<Point> {
        let mut p = POINT::default();
        (unsafe { GetCursorPos(&mut p) } != 0).then_some((p.x as f32, p.y as f32))
    }

    fn frame(&mut self, win: Window) -> Option<Rect> {
        let h = win.id as HWND;
        if win.pid != pid(h) || !visible(h) {
            None
        } else {
            frame(h)
        }
    }

    fn slide(&mut self, win: Window, seam: Rect, dx: i32) -> bool {
        let h = win.id as HWND;
        if user_input()
            || dx.abs() > 32
            || win.maximized
            || window(h) != Some(win)
            || unsafe { GetWindowLongPtrW(h, GWL_STYLE) } as u32 & WS_CAPTION == 0
        {
            return false;
        }
        let mut hit = Occlusion {
            target: h,
            area: seam,
            clear: false,
        };
        unsafe {
            EnumWindows(Some(occlusion), (&raw mut hit) as LPARAM);
        }
        let mut outer = RECT::default();
        if !hit.clear || unsafe { GetWindowRect(h, &mut outer) } == 0 || pid(h) != win.pid {
            return false;
        }
        // No activation, resizing or z-order change. The asynchronous flag
        // keeps another application's event loop out of our render loop.
        unsafe {
            SetWindowPos(
                h,
                null_mut(),
                outer.left.saturating_add(dx),
                outer.top,
                0,
                0,
                SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOOWNERZORDER | SWP_NOZORDER,
            ) != 0
        }
    }

    fn carry(&mut self, from: Point, to: Point) -> bool {
        !user_input()
            && self.cursor() == Some(from)
            && unsafe { SetCursorPos(to.0.round() as i32, to.1.round() as i32) != 0 }
    }
}
