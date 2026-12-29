// Off-screen host used only by local Windows tests, behind no Explorer windows.
use super::{Display, Host, desktop};
use anyhow::{Result, ensure};
use std::ptr::{null, null_mut};
use windows_sys::{
    Win32::{
        Foundation::{HWND, RECT},
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
    core::w,
};

pub(crate) struct Parent(pub(crate) HWND);
impl Drop for Parent {
    fn drop(&mut self) {
        ACTIVE.set(None);
        unsafe {
            DestroyWindow(self.0);
        }
    }
}

thread_local! {
    static ACTIVE: std::cell::Cell<Option<(Host, Display)>> = const {std::cell::Cell::new(None)};
}
pub(super) fn current() -> Option<(Host, Display)> {
    ACTIVE.get()
}
pub(crate) fn sprite_x(x: i32) -> i32 {
    // Layer::paint caps surfaces at 4096 pixels. Leave the simulation and
    // clipping in real coordinates and translate only the final Win32 blit.
    current().map_or(x, |(_, d)| {
        d.bounds
            .x
            .saturating_sub(4096)
            .saturating_add(x.min(d.bounds.width - 1))
    })
}

pub(crate) fn active() -> bool {
    current().is_some()
}
pub(crate) fn isolate() -> Result<Parent> {
    let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    let (parent, host, mut display) = fixture(w, h)?;
    let work = crate::native::work_area(0, 0);
    display.work.x += work.left;
    display.work.y += work.top;
    display.work.width = work.right - work.left;
    display.work.height = work.bottom - work.top;
    ACTIVE.set(Some((host, display)));
    Ok(parent)
}
pub(super) fn fixture(width: i32, height: i32) -> Result<(Parent, Host, Display)> {
    unsafe {
        let instance = GetModuleHandleW(null());
        let left = GetSystemMetrics(SM_XVIRTUALSCREEN) - width - 100;
        let h = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            w!("STATIC"),
            w!("LitePet Test Surface"),
            WS_POPUP | WS_CLIPCHILDREN,
            left,
            0,
            width,
            height,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        ensure!(!h.is_null(), "test host create");
        let parent = Parent(h);
        let icons = CreateWindowExW(
            0,
            w!("STATIC"),
            w!("Test items"),
            WS_CHILD | WS_VISIBLE,
            0,
            0,
            width,
            height,
            h,
            null_mut(),
            instance,
            null(),
        );
        ensure!(!icons.is_null(), "test desktop create");
        ShowWindow(h, SW_SHOWNOACTIVATE);
        let mut r = RECT::default();
        ensure!(
            GetWindowRect(h, &mut r) != 0 && r.right <= GetSystemMetrics(SM_XVIRTUALSCREEN),
            "test window must be outside the desktop"
        );
        let bounds = desktop::Area {
            x: r.left,
            y: r.top,
            width: r.right - r.left,
            height: r.bottom - r.top,
        };
        Ok((
            parent,
            Host::isolated(h, icons),
            Display {
                bounds,
                work: bounds,
                primary: true,
            },
        ))
    }
}
