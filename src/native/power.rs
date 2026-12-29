//! Monitor the current interactive session only. Screen, lock, and suspend
//! notifications are independent, and can arrive in either order on resume.
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM},
    System::{Power::*, RemoteDesktop::*, SystemServices::GUID_SESSION_DISPLAY_STATUS},
    UI::WindowsAndMessaging::*,
};

#[derive(Debug, Copy, Clone)]
pub enum Change {
    DisplayOff(bool),
    Locked(bool),
    Disconnected(bool),
    Sleeping(bool),
}

#[derive(Default)]
struct Session {
    off: bool,
    locked: bool,
    away: bool,
    sleeping: bool,
}
impl Session {
    fn paused(&self) -> bool {
        self.off || self.locked || self.away || self.sleeping
    }
    fn update(&mut self, event: Change) -> bool {
        let before = self.paused();
        match event {
            Change::DisplayOff(v) => self.off = v,
            Change::Locked(v) => self.locked = v,
            Change::Disconnected(v) => self.away = v,
            Change::Sleeping(v) => self.sleeping = v,
        }
        before != self.paused()
    }
}
pub struct Watch {
    hwnd: HWND,
    display: HPOWERNOTIFY,
    session: bool,
    active: Session,
}
impl Watch {
    pub fn new(hwnd: HWND) -> Self {
        unsafe {
            Self {
                hwnd,
                display: RegisterPowerSettingNotification(
                    hwnd,
                    &GUID_SESSION_DISPLAY_STATUS,
                    DEVICE_NOTIFY_WINDOW_HANDLE,
                ),
                session: WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) != 0,
                active: Session::default(),
            }
        }
    }
    pub fn paused(&self) -> bool {
        self.active.paused()
    }
    pub fn update(&mut self, event: Change) -> bool {
        self.active.update(event)
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            if self.display != 0 {
                UnregisterPowerSettingNotification(self.display);
            }
            if self.session {
                WTSUnRegisterSessionNotification(self.hwnd);
            }
        }
    }
}

pub fn session(value: u32) -> Option<Change> {
    match value {
        WTS_SESSION_LOCK => Some(Change::Locked(true)),
        WTS_SESSION_UNLOCK => Some(Change::Locked(false)),
        WTS_REMOTE_DISCONNECT | WTS_CONSOLE_DISCONNECT => Some(Change::Disconnected(true)),
        WTS_REMOTE_CONNECT | WTS_CONSOLE_CONNECT => Some(Change::Disconnected(false)),
        _ => None,
    }
}

/// Called exclusively during dispatch of WM_POWERBROADCAST, while Windows
/// still owns the supplied POWERBROADCAST_SETTING record.
pub unsafe fn broadcast(value: u32, data: LPARAM) -> Option<Change> {
    match value {
        PBT_APMSUSPEND => Some(Change::Sleeping(true)),
        PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND => Some(Change::Sleeping(false)),
        PBT_POWERSETTINGCHANGE if data != 0 => {
            let record = unsafe { &*(data as *const POWERBROADCAST_SETTING) };
            let a = record.PowerSetting;
            let b = GUID_SESSION_DISPLAY_STATUS;
            if (a.data1, a.data2, a.data3, a.data4) != (b.data1, b.data2, b.data3, b.data4)
                || record.DataLength != 4
            {
                return None;
            }
            // The little-endian DWORD is 0 (off), 1 (on) or 2 (dimmed).
            Some(Change::DisplayOff(record.Data[0] == 0))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interleaved_lock_sleep_and_display_events_resume_once() {
        let mut s = Session::default();
        assert!(s.update(session(WTS_SESSION_LOCK).unwrap()));
        assert!(!s.update(Change::DisplayOff(true)));
        assert!(!s.update(Change::Sleeping(true)));
        assert!(!s.update(Change::Sleeping(false)));
        assert!(!s.update(session(WTS_SESSION_UNLOCK).unwrap()));
        assert!(s.paused());
        assert!(s.update(Change::DisplayOff(false)));
        assert!(!s.paused());
        assert!(s.update(session(WTS_REMOTE_DISCONNECT).unwrap()));
        assert!(s.update(session(WTS_CONSOLE_CONNECT).unwrap()));
        assert!(!s.paused());
    }
    #[test]
    fn dimming_does_not_suspend_playback() {
        let mut record = POWERBROADCAST_SETTING {
            PowerSetting: GUID_SESSION_DISPLAY_STATUS,
            DataLength: 4,
            Data: [2],
        };
        let ptr = (&raw mut record) as LPARAM;
        assert!(matches!(
            unsafe { broadcast(PBT_POWERSETTINGCHANGE, ptr) },
            Some(Change::DisplayOff(false))
        ));
        record.Data = [0];
        assert!(matches!(
            unsafe { broadcast(PBT_POWERSETTINGCHANGE, (&raw mut record) as LPARAM) },
            Some(Change::DisplayOff(true))
        ));
        assert!(unsafe { broadcast(PBT_POWERSETTINGCHANGE, 0) }.is_none());
    }
}
