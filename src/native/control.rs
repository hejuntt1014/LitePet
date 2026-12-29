//! The tray, sprites and game belong to the Win32 actor. GPUI owns its own
//! Windows dispatcher. No settings are serialized or sent to a web runtime.
use super::*;
use serde_json::Value;
use std::sync::mpsc;
use std::time::Duration;

pub(crate) enum Reply {
    Command(Value),
    Files(Vec<PathBuf>),
    Bounds,
}

#[derive(Clone)]
pub(crate) struct Commands {
    sender: mpsc::Sender<Reply>,
    owner: isize,
}

impl Commands {
    pub(crate) fn post(&self, reply: Reply) {
        if self.sender.send(reply).is_ok() {
            unsafe {
                PostMessageW(self.owner as HWND, WM_NULL, 0, 0);
            }
        }
    }
}

pub(crate) type Update = (String, Value);

pub struct Control {
    hwnd: HWND,
    pub page: String,
    pub ready: bool,
    session: uuid::Uuid,
    revision: u64,
    isolated: bool,
    updates: async_channel::Sender<Update>,
    input: mpsc::Receiver<Reply>,
}

impl Control {
    pub fn open(owner: HWND, page: &str, layout: &frame::Layout, isolated: bool) -> Result<Self> {
        let (updates, receiver) = async_channel::unbounded();
        let (sender, input) = mpsc::channel();
        let (created, ready) = mpsc::sync_channel(1);
        let options = crate::house::Placement {
            rect: layout.position(),
            maximized: !isolated && layout.maximized,
            isolated,
        };
        let commands = Commands {
            sender,
            owner: owner as isize,
        };
        std::thread::Builder::new()
            .name("LitePet GPUI".into())
            .stack_size(32 * 1024 * 1024)
            .spawn(move || crate::house::run(options, receiver, commands, created))?;
        let hwnd = ready
            .recv_timeout(Duration::from_secs(15))
            .map_err(|_| anyhow::anyhow!("无法初始化宠物小屋的图形界面"))?? as HWND;
        Ok(Self {
            hwnd,
            page: page.to_owned(),
            ready: false,
            isolated,
            session: uuid::Uuid::new_v4(),
            revision: 0,
            updates,
            input,
        })
    }

    pub fn session(&self) -> uuid::Uuid {
        self.session
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn set_page(&mut self, page: &str) {
        if self.page != page {
            self.page = page.to_owned();
            self.revision = self.revision.wrapping_add(1);
        }
    }
    pub fn navigate(&mut self, page: &str) {
        self.set_page(page);
        self.send("go", Value::String(page.to_owned()));
        self.focus();
    }

    pub fn focus(&self) {
        let hwnd = self.hwnd;
        unsafe {
            if IsIconic(hwnd) != 0 || IsWindowVisible(hwnd) == 0 {
                ShowWindowAsync(
                    hwnd,
                    if self.isolated {
                        SW_SHOWNOACTIVATE
                    } else {
                        SW_RESTORE
                    },
                );
            }
            if !self.isolated {
                SetForegroundWindow(hwnd);
            }
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }
    pub fn maximized(&self) -> bool {
        unsafe { IsZoomed(self.hwnd) != 0 }
    }
    pub fn minimized(&self) -> bool {
        unsafe { IsIconic(self.hwnd) != 0 }
    }
    pub fn send(&self, name: &str, data: Value) {
        let _ = self.updates.try_send((name.to_owned(), data));
    }
    pub(crate) fn poll(&self) -> Option<Event> {
        match self.input.try_recv() {
            Ok(Reply::Command(v)) => Some(Event::Command(v)),
            Ok(Reply::Files(paths)) => Some(Event::Drop(paths)),
            Ok(Reply::Bounds) => Some(Event::WindowChanged),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Event::Close),
        }
    }
}

impl Drop for Control {
    fn drop(&mut self) {
        // Closing the sole sender wakes the GPUI receiver even when minimized.
        self.updates.close();
    }
}
