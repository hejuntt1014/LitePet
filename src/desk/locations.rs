//! Desktop discovery is never called for a supplied test folder.
use super::files::{Entry, Root};
use anyhow::{Context, Result, ensure};
use std::{
    ffi::OsString,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    ptr,
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Foundation::{HANDLE, INVALID_HANDLE_VALUE, WAIT_TIMEOUT},
        Storage::FileSystem::*,
        System::{Com::CoTaskMemFree, Registry::*, Threading::WaitForSingleObject},
        UI::Shell::{FOLDERID_Desktop, FOLDERID_PublicDesktop, KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath},
    },
    core::{GUID, w},
};

pub(super) const ICONS: [(&str, &str); 5] = [
    ("{20D04FE0-3AEA-1069-A2D8-08002B30309D}", "此电脑"),
    ("{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}", "网络"),
    ("{645FF040-5081-101B-9F08-00AA002F954E}", "回收站"),
    ("{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0}", "控制面板"),
    ("{59031A47-3F72-44A7-89C5-5595FE6B30EE}", "用户文件夹"),
];

fn known(id: &GUID) -> Result<PathBuf> {
    let mut path = ptr::null_mut();
    // The known folder API follows the user's configured redirection. Do
    // not create missing roots or substitute a guessed profile directory.
    let status = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY as u32, ptr::null_mut(), &mut path) };
    if path.is_null() {
        anyhow::bail!("无法定位桌面目录")
    }
    let folder = unsafe {
        let mut len = 0;
        while *path.add(len) != 0 {
            len += 1;
        }
        let result = PathBuf::from(OsString::from_wide(std::slice::from_raw_parts(path, len)));
        CoTaskMemFree(path.cast());
        result
    };
    ensure!(status >= 0 && folder.is_absolute(), "无法定位桌面目录");
    Ok(folder)
}

fn visible(clsid: &str, default: bool) -> bool {
    let name: Vec<u16> = clsid.encode_utf16().chain([0]).collect();
    let mut state = 0u32;
    let mut size = 4u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel"),
            name.as_ptr(),
            RRF_RT_REG_DWORD,
            ptr::null_mut(),
            (&mut state as *mut u32).cast(),
            &mut size,
        )
    };
    if status == 0 { state == 0 } else { default }
}

#[derive(Default, PartialEq, Eq)]
pub(super) struct Snapshot {
    pub mine: Option<Root>,
    pub entries: Vec<Entry>,
}

struct Signal(HANDLE);
impl Signal {
    fn create(path: &Path) -> Option<Self> {
        let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
        let mask = FILE_NOTIFY_CHANGE_FILE_NAME
            | FILE_NOTIFY_CHANGE_DIR_NAME
            | FILE_NOTIFY_CHANGE_LAST_WRITE
            | FILE_NOTIFY_CHANGE_ATTRIBUTES
            | FILE_NOTIFY_CHANGE_SIZE;
        let handle = unsafe { FindFirstChangeNotificationW(wide.as_ptr(), 0, mask) };
        if handle == INVALID_HANDLE_VALUE || handle.is_null() {
            None
        } else {
            Some(Self(handle))
        }
    }
    fn quiet(&self) -> bool {
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_TIMEOUT }
    }
}
impl Drop for Signal {
    fn drop(&mut self) {
        unsafe {
            FindCloseChangeNotification(self.0);
        }
    }
}

// Notifications are armed before enumeration so writes during the scan
// trigger another pass. A periodic full refresh also covers registry changes,
// folder redirection and filesystems that do not support notifications.
pub(super) struct Scanner {
    signals: Vec<Signal>,
    next: Instant,
}
impl Scanner {
    pub fn new() -> Self {
        Self {
            signals: Vec::new(),
            next: Instant::now(),
        }
    }
    pub fn scan(&mut self, folder: Option<&Path>, immediate: bool) -> Result<Option<Snapshot>> {
        let now = Instant::now();
        if !immediate && now < self.next && self.signals.iter().all(Signal::quiet) {
            return Ok(None);
        }
        self.signals.clear();
        self.next = now + Duration::from_millis(1400);
        let mut entries = Vec::new();
        let user = match folder {
            Some(test) => test.to_owned(),
            None => known(&FOLDERID_Desktop)?,
        };
        let root = Root::inspect(user).context("无法访问桌面目录")?;
        if folder.is_none() {
            for (i, (clsid, name)) in ICONS.iter().enumerate() {
                if visible(clsid, i == 2) {
                    entries.push(Entry::system(clsid, name, i == 2));
                }
            }
        }
        let mut expected = 1;
        self.signals.extend(Signal::create(&root.path));
        root.scan(&mut entries)?;
        if folder.is_none()
            && let Ok(dir) = known(&FOLDERID_PublicDesktop)
            && let Ok(other) = Root::inspect(dir)
            && !root.same(&other)
        {
            expected += 1;
            self.signals.extend(Signal::create(&other.path));
            if other.scan(&mut entries).is_err() {
                self.next = now + Duration::from_millis(1400);
                return Ok(Some(Snapshot {
                    mine: Some(root),
                    entries,
                }));
            }
        }
        if self.signals.len() == expected {
            self.next = now + Duration::from_secs(12);
        }
        Ok(Some(Snapshot {
            mine: Some(root),
            entries,
        }))
    }
}
