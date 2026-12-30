use super::{Focus, activity::Sample};

#[cfg(windows)]
pub(super) use native::*;
#[cfg(windows)]
pub(crate) use native::{song as desktop_song, system as desktop_system};

#[cfg(not(windows))]
pub(super) use fallback::*;

/// WinRT operations are issued on an MTA worker. The controls and PDF APIs
/// return different async types but share the same status/cancel contract.
#[cfg(windows)]
macro_rules! wait_for {
    ($deadline:expr, $operation:expr) => {{
        (|| -> anyhow::Result<_> {
            let operation = $operation?;
            while operation.Status()?.0 == 0 {
                if std::time::Instant::now() >= $deadline {
                    let _ = operation.Cancel();
                    anyhow::bail!("Windows 服务响应超时")
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Ok(operation.GetResults()?)
        })()
    }};
}
#[cfg(windows)]
pub(super) use wait_for;

#[cfg(not(windows))]
mod fallback {
    use super::{Focus, Sample};
    pub(crate) fn idle() -> u64 {
        0
    }
    pub(crate) fn pulse() -> Option<(u32, (i32, i32))> {
        None
    }
    pub(crate) fn foreground(_: bool) -> (bool, Option<Focus>) {
        (false, None)
    }
    pub(crate) fn capture(_: &Focus) -> Option<image::RgbImage> {
        None
    }
    pub(crate) fn system() -> Sample {
        Sample::default()
    }
    pub(crate) fn song() -> Option<String> {
        None
    }
}

#[cfg(any(windows, test))]
fn private(app: &str, title: &str) -> bool {
    const APPS: &[&str] = &[
        "1password",
        "keepass",
        "bitwarden",
        "lastpass",
        "dashlane",
        "enpass",
        "nordpass",
        "protonpass",
        "roboform",
        "credentialui",
        "consent",
        "logonui",
        "lockapp",
        "authenticator",
    ];
    const TITLES: &[&str] = &[
        "inprivate",
        "incognito",
        "private browsing",
        "private window",
        "隐身",
        "无痕",
        "隐私浏览",
        "隐私窗口",
        "私人浏览",
        "网上银行",
        "网上支付",
        "网银",
        "online banking",
        "bank account",
        "password",
        "密码",
        "口令",
        "验证码",
        "钱包",
        "助记词",
        "api key",
        "api 密钥",
        "密钥",
        "secret",
        "private key",
        "recovery phrase",
        "恢复代码",
        ".env",
        "登录",
        "sign in",
        "log in",
    ];
    let app = app.to_lowercase();
    let title = title.to_lowercase();
    app.is_empty()
        || title.trim().is_empty()
        || APPS.iter().any(|s| app.contains(s))
        || TITLES.iter().any(|s| title.contains(s))
}

#[cfg(windows)]
mod native {
    use super::{Focus, Sample, private};
    use image::RgbImage;
    use std::{
        mem::size_of,
        ptr::{null, null_mut},
    };
    use windows_sys::Win32::{
        Foundation::{CloseHandle, FILETIME, HWND, POINT, RECT},
        Graphics::{
            Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
            Gdi::{
                BI_RGB, BITMAPINFO, BITMAPINFOHEADER, ClientToScreen, CreateCompatibleBitmap,
                CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits,
                GetMonitorInfoW, HALFTONE, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
                ReleaseDC, SRCCOPY, SelectObject, SetBrushOrgEx, SetStretchBltMode, StretchBlt,
            },
        },
        System::{
            Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize},
            Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
            SystemInformation::GetTickCount,
            Threading::{
                GetCurrentProcessId, GetSystemTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
                QueryFullProcessImageNameW,
            },
        },
        UI::{
            Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
            WindowsAndMessaging::{
                GW_HWNDPREV, GWL_EXSTYLE, GetClassNameW, GetClientRect, GetCursorPos, GetForegroundWindow,
                GetShellWindow, GetWindow, GetWindowDisplayAffinity, GetWindowLongPtrW, GetWindowRect,
                GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, WS_EX_LAYERED,
            },
        },
    };

    fn last_input() -> Option<u32> {
        let mut info = LASTINPUTINFO {
            cbSize: size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        // SAFETY: Win32 writes the sized stack allocation.
        (unsafe { GetLastInputInfo(&mut info) } != 0).then_some(info.dwTime)
    }

    pub(crate) fn idle() -> u64 {
        last_input().map_or(0, |last| {
            u64::from(unsafe { GetTickCount() }.wrapping_sub(last)) / 1000
        })
    }

    pub(crate) fn pulse() -> Option<(u32, (i32, i32))> {
        let stamp = last_input()?;
        let mut point = POINT::default();
        // SAFETY: fills one POINT.
        (unsafe { GetCursorPos(&mut point) } != 0).then_some((stamp, (point.x, point.y)))
    }

    fn process_name(pid: u32) -> Option<String> {
        let mut name = [0u16; 1024];
        let mut len = name.len() as u32;
        // SAFETY: the handle is acquired for the query only, then immediately closed.
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                return None;
            }
            let ok = QueryFullProcessImageNameW(process, 0, name.as_mut_ptr(), &mut len);
            CloseHandle(process);
            if ok == 0 {
                return None;
            }
        }
        let path = String::from_utf16_lossy(&name[..len as usize]);
        std::path::Path::new(&path)
            .file_stem()?
            .to_str()
            .map(str::to_owned)
    }

    fn frame(hwnd: HWND) -> Option<RECT> {
        let mut r = RECT::default();
        // SAFETY: DWM receives a pointer to the exact RECT requested.
        unsafe {
            if DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS as u32,
                (&mut r as *mut RECT).cast(),
                size_of::<RECT>() as u32,
            ) != 0
                && GetWindowRect(hwnd, &mut r) == 0
            {
                return None;
            }
        }
        Some(r)
    }

    fn fullscreen(hwnd: HWND) -> bool {
        let Some(r) = frame(hwnd) else { return false };
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: a stale HWND or monitor simply fails.
        let ok = unsafe { GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info) };
        let m = info.rcMonitor;
        ok != 0 && r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }

    /// Full-screen avoidance never needs a title or process lookup.
    pub(crate) fn foreground(read_details: bool) -> (bool, Option<Focus>) {
        // SAFETY: best-effort Win32 queries; only stack buffers are written.
        unsafe {
            let hwnd = GetForegroundWindow();
            let mut pid = 0;
            if hwnd.is_null()
                || hwnd == GetShellWindow()
                || IsWindowVisible(hwnd) == 0
                || IsIconic(hwnd) != 0
                || GetWindowThreadProcessId(hwnd, &mut pid) == 0
                || pid == GetCurrentProcessId()
            {
                return (false, None);
            }
            let mut class = [0u16; 64];
            let n = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
            let class = String::from_utf16_lossy(&class[..n.max(0) as usize]);
            if matches!(
                class.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
            ) {
                return (false, None);
            }
            if fullscreen(hwnd) {
                return (true, None);
            }
            if !read_details {
                return (false, None);
            }
            let mut affinity = 0;
            if GetWindowDisplayAffinity(hwnd, &mut affinity) != 0 && affinity != 0 {
                return (false, None);
            }
            let Some(app) = process_name(pid) else {
                return (false, None);
            };
            let mut text = [0u16; 1024];
            let n = GetWindowTextW(hwnd, text.as_mut_ptr(), text.len() as i32);
            if n <= 0 || n as usize >= text.len() - 1 {
                return (false, None);
            }
            let title = String::from_utf16_lossy(&text[..n as usize]);
            if private(&app, &title) {
                return (false, None);
            }
            (
                false,
                Some(Focus {
                    hwnd: hwnd as isize,
                    pid,
                    app,
                    title,
                }),
            )
        }
    }

    fn visible_client(hwnd: HWND) -> Option<(i32, i32)> {
        let mut client = RECT::default();
        let mut origin = POINT::default();
        // The composited view must not include unrelated notifications or
        // floating windows. Bound the walk, and fail closed if uncertain.
        // SAFETY: each Win32 query only borrows its correctly sized output.
        unsafe {
            if GetClientRect(hwnd, &mut client) == 0 || ClientToScreen(hwnd, &mut origin) == 0 {
                return None;
            }
            let (w, h) = (client.right, client.bottom);
            if !(64..=16384).contains(&w) || !(64..=16384).contains(&h) {
                return None;
            }
            let mut above = hwnd;
            for _ in 0..256 {
                above = GetWindow(above, GW_HWNDPREV);
                if above.is_null() {
                    return Some((w, h));
                }
                if IsWindowVisible(above) == 0 || IsIconic(above) != 0 {
                    continue;
                }
                let mut cloaked = 0u32;
                if DwmGetWindowAttribute(above, DWMWA_CLOAKED as u32, (&mut cloaked as *mut u32).cast(), 4)
                    == 0
                    && cloaked != 0
                {
                    continue;
                }
                let r = frame(above)?;
                if r.right <= origin.x
                    || r.left >= origin.x.saturating_add(w)
                    || r.bottom <= origin.y
                    || r.top >= origin.y.saturating_add(h)
                {
                    continue;
                }
                let mut pid = 0;
                GetWindowThreadProcessId(above, &mut pid);
                if pid == GetCurrentProcessId()
                    && GetWindowLongPtrW(above, GWL_EXSTYLE) as u32 & WS_EX_LAYERED != 0
                {
                    continue;
                }
                return None;
            }
        }
        None
    }

    pub(crate) fn capture(focus: &Focus) -> Option<RgbImage> {
        let hwnd = focus.hwnd as HWND;
        if idle() >= 60 || foreground(true).1.as_ref() != Some(focus) {
            return None;
        }
        let (w, h) = visible_client(hwnd)?;
        let scale = (1280.0 / w.max(h) as f64).min(1.);
        let width = ((w as f64 * scale).round() as i32).max(1);
        let height = ((h as f64 * scale).round() as i32).max(1);
        let mut bgra = vec![0u8; (width * height * 4) as usize];
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: the source is the foreground window's client DC only. The
        // destination is capped at 1280x1280. Restore the DC before GetDIBits.
        let lines = unsafe {
            let source = GetDC(hwnd);
            if source.is_null() {
                return None;
            }
            let memory = CreateCompatibleDC(source);
            let bitmap = CreateCompatibleBitmap(source, width, height);
            let mut lines = 0;
            if !memory.is_null() && !bitmap.is_null() {
                let saved = SelectObject(memory, bitmap);
                if !saved.is_null() {
                    SetStretchBltMode(memory, HALFTONE);
                    SetBrushOrgEx(memory, 0, 0, null_mut());
                    let ok = StretchBlt(memory, 0, 0, width, height, source, 0, 0, w, h, SRCCOPY);
                    SelectObject(memory, saved);
                    if ok != 0 {
                        lines = GetDIBits(
                            memory,
                            bitmap,
                            0,
                            height as u32,
                            bgra.as_mut_ptr().cast(),
                            &mut info,
                            DIB_RGB_COLORS,
                        );
                    }
                }
            }
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
            if !memory.is_null() {
                DeleteDC(memory);
            }
            ReleaseDC(hwnd, source);
            lines
        };
        if lines != height
            || foreground(true).1.as_ref() != Some(focus)
            || visible_client(hwnd) != Some((w, h))
        {
            return None;
        }
        let rgb: Vec<u8> = bgra.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
        if rgb.iter().all(|v| *v == rgb[0]) {
            return None;
        }
        RgbImage::from_raw(width as u32, height as u32, rgb)
    }

    pub(crate) fn system() -> Sample {
        let mut power = SYSTEM_POWER_STATUS::default();
        let mut idle = FILETIME::default();
        let mut kernel = idle;
        let mut user = idle;
        let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
        // SAFETY: each pointer is to a distinct Win32 output structure.
        let valid = unsafe { GetSystemPowerStatus(&mut power) } != 0;
        let times = (unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } != 0)
            .then(|| (ticks(idle), ticks(kernel), ticks(user)));
        let battery = (valid && power.BatteryFlag & 128 == 0 && power.BatteryLifePercent <= 100)
            .then_some(power.BatteryLifePercent);
        Sample {
            battery,
            charging: valid && power.ACLineStatus == 1,
            times,
        }
    }

    pub(crate) struct Apartment;

    impl Apartment {
        pub(crate) fn init() -> Option<Self> {
            // SAFETY: the worker is dedicated to this MTA and the guard
            // uninitializes it on the very same thread.
            (unsafe { CoInitializeEx(null(), COINIT_MULTITHREADED as u32) } >= 0).then(|| Self)
        }
    }
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe {
                CoUninitialize();
            }
        }
    }

    pub(crate) fn song() -> Option<String> {
        use windows::Media::Control::{
            GlobalSystemMediaTransportControlsSessionManager as Manager,
            GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
        };
        let _apartment = Apartment::init()?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        let session = wait_for!(deadline, Manager::RequestAsync())
            .ok()?
            .GetCurrentSession()
            .ok()?;
        if session.GetPlaybackInfo().ok()?.PlaybackStatus().ok()? != Status::Playing {
            return None;
        }
        let meta = wait_for!(deadline, session.TryGetMediaPropertiesAsync()).ok()?;
        let title = meta.Title().ok()?.to_string();
        let app = session.SourceAppUserModelId().ok()?.to_string();
        if private(&app, &title) {
            return None;
        }
        let artist = meta.Artist().ok()?.to_string();
        let label = if artist.trim().is_empty() {
            title
        } else {
            format!("{title} · {artist}")
        };
        Some(label.chars().filter(|c| !c.is_control()).take(100).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incomplete_or_sensitive_titles_are_not_observations() {
        assert!(private("KeePassXC", "vault"));
        assert!(private("chrome", "个人 - 无痕模式"));
        assert!(private("msedge", "New InPrivate Tab"));
        assert!(private("Code", ".env.local - demo"));
        assert!(private("browser", "网上银行"));
        assert!(private("", "doc"));
        assert!(private("unknown", ""));
        assert!(!private("Code", "main.rs - demo"));
    }
}
