//! DPI-aware placement for the GPUI window and the Windows system menu.
use super::*;
use serde::{Deserialize, Serialize};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    normal: Option<[i32; 4]>,
    dpi: u32,
    pub maximized: bool,
    pub compact: bool,
}

fn fit(layout: &Layout, area: RECT, scale: i32) -> [i32; 4] {
    let sw = (area.right - area.left).max(1);
    let sh = (area.bottom - area.top).max(1);
    let [x, y, w, h] = layout.normal.unwrap_or([area.left, area.top, 1060, 775]);
    let prior = if layout.normal.is_some() {
        layout.dpi.clamp(96, 768) as i32
    } else {
        96
    };
    let width = ((w.clamp(320, 32000) * scale) / prior)
        .max(800 * scale / 96)
        .min(sw);
    let height = ((h.clamp(220, 32000) * scale) / prior)
        .max(590 * scale / 96)
        .min(sh);
    if layout.normal.is_none()
        || x.saturating_add(80) < area.left
        || x >= area.right
        || y >= area.bottom
        || y.saturating_add(60) < area.top
    {
        [
            area.left + (sw - width) / 2,
            area.top + (sh - height) / 2,
            width,
            height,
        ]
    } else {
        [
            x.clamp(area.left, area.right - width),
            y.clamp(area.top, area.bottom - height),
            width,
            height,
        ]
    }
}
impl Layout {
    pub fn position(&self) -> [i32; 4] {
        let [x, y, w, h] = self.normal.unwrap_or([0; 4]);
        let x = x.saturating_add(w / 2);
        let y = y.saturating_add(h / 2);
        let area = work_area(x, y);
        let mut dx = 0;
        let mut dy = 0;
        let monitor = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) };
        let scale = if unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) } == 0 {
            dx.max(96)
        } else {
            system_dpi()
        };
        fit(self, area, scale as i32)
    }
    pub fn record(&mut self, hwnd: HWND) {
        unsafe {
            if IsWindow(hwnd) == 0 || IsIconic(hwnd) != 0 {
                return;
            }
            self.maximized = IsZoomed(hwnd) != 0;
            if !self.maximized {
                let mut r = RECT::default();
                if GetWindowRect(hwnd, &mut r) != 0 && r.right > r.left && r.bottom > r.top {
                    self.normal = Some([r.left, r.top, r.right - r.left, r.bottom - r.top]);
                    self.dpi = dpi(hwnd);
                }
            }
        }
    }
}

pub fn dark_border(hwnd: HWND, dark: bool) {
    let value = i32::from(dark);
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&value as *const i32).cast(),
            size_of::<i32>() as u32,
        );
    }
}

pub fn command(hwnd: HWND, action: &str) -> Result<()> {
    unsafe {
        let mut p = POINT::default();
        GetCursorPos(&mut p);
        let point = ((p.x as u16 as u32) | ((p.y as u16 as u32) << 16)) as isize;
        let maximized = IsZoomed(hwnd) != 0;
        let system = match action {
            "window.minimize" => SC_MINIMIZE,
            "window.maximize" => {
                if maximized {
                    SC_RESTORE
                } else {
                    SC_MAXIMIZE
                }
            }
            "window.move" | "window.n" | "window.ne" | "window.nw" => {
                if GetAsyncKeyState(VK_LBUTTON as i32) >= 0 {
                    return Ok(());
                }
                ReleaseCapture();
                let code = match action {
                    "window.n" => HTTOP,
                    "window.ne" => HTTOPRIGHT,
                    "window.nw" => HTTOPLEFT,
                    _ => HTCAPTION,
                };
                PostMessageW(hwnd, WM_NCLBUTTONDOWN, code as usize, point);
                return Ok(());
            }
            "window.menu" => {
                let menu = GetSystemMenu(hwnd, 0);
                if menu.is_null() {
                    return Ok(());
                }
                let enabled = |item, state| {
                    EnableMenuItem(
                        menu,
                        item,
                        MF_BYCOMMAND | if state { MF_ENABLED } else { MF_GRAYED },
                    );
                };
                enabled(SC_RESTORE, maximized);
                enabled(SC_SIZE, !maximized);
                enabled(SC_MOVE, !maximized);
                enabled(SC_MAXIMIZE, !maximized);
                let action = TrackPopupMenu(
                    menu,
                    TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
                    p.x,
                    p.y,
                    0,
                    hwnd,
                    null(),
                );
                if action == 0 {
                    return Ok(());
                }
                action as u32
            }
            _ => bail!("未知窗口操作"),
        };
        PostMessageW(hwnd, WM_SYSCOMMAND, system as usize, point);
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restores_without_hiding_caption_after_scale_or_display_change() {
        let area = RECT {
            left: -1600,
            top: 30,
            right: 0,
            bottom: 910,
        };
        let layout = Layout {
            normal: Some([-990, -5, 880, 650]),
            dpi: 96,
            ..Default::default()
        };
        assert_eq!(fit(&layout, area, 144), [-1320, 30, 1320, 880]);
        let layout = Layout {
            normal: Some([2900, 50, 1050, 775]),
            dpi: 96,
            ..Default::default()
        };
        assert_eq!(fit(&layout, area, 96), [-1325, 82, 1050, 775]);
    }
}
