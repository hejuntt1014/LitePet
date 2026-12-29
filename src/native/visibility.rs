//! Geometry shared by the pet's ledge scan and the wallpaper power policy.
//! Nothing here reads a window title, process name or screen contents.
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
    UI::WindowsAndMessaging::{GetClassNameW, GetWindowRect, IsIconic, IsWindowVisible},
};

pub(crate) fn bounds(h: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    // DWM excludes the invisible resize borders. GetWindowRect is needed for
    // windows that opt out of desktop composition.
    let ok = unsafe {
        DwmGetWindowAttribute(
            h,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&raw mut r).cast(),
            size_of::<RECT>() as u32,
        ) == 0
            || GetWindowRect(h, &mut r) != 0
    };
    (ok && r.left < r.right && r.top < r.bottom).then_some(r)
}

pub(crate) fn visible(h: HWND) -> bool {
    let mut cloak = 0_u32;
    unsafe {
        IsWindowVisible(h) != 0
            && IsIconic(h) == 0
            && !(DwmGetWindowAttribute(
                h,
                DWMWA_CLOAKED as u32,
                (&raw mut cloak).cast(),
                size_of::<u32>() as u32,
            ) == 0
                && cloak != 0)
    }
}

pub(crate) fn ordinary(h: HWND) -> bool {
    let mut name = [0u16; 64];
    let n = unsafe { GetClassNameW(h, name.as_mut_ptr(), name.len() as i32) };
    let name = String::from_utf16_lossy(&name[..n.max(0) as usize]);
    !matches!(
        name.as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow"
    )
}
