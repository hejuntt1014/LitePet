//! The optional icon layer is the only wallpaper view with file commands.
//! Dragged paths stay in Rust. A reply can use a single, short-lived native
//! drop and an ID from the current desktop enumeration, never arbitrary paths.
use super::desktop::{self, Display, Window};
use crate::desk::Desk;
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    collections::VecDeque,
    path::{Path, PathBuf},
    rc::Rc,
    time::{Duration, Instant},
};
use uuid::Uuid;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use wry::{DragDropEvent, WebView};

#[derive(Debug)]
pub(crate) enum Request {
    Panel(bool),
    Disable,
    StylesChanged,
    Weather(Value),
}

enum Message {
    Command(Value),
    Drag(DragDropEvent),
}
#[derive(Clone, Default)]
pub(super) struct Inbox(Rc<RefCell<VecDeque<Message>>>);

impl Inbox {
    pub fn receive(&self, raw: &str, nonce: &str) {
        if raw.len() > 4 * 1024 * 1024 || !raw.starts_with('{') {
            return;
        }
        let Ok(mut envelope) = serde_json::from_str::<Value>(raw) else {
            return;
        };
        if envelope["token"].as_str() != Some(nonce) || !envelope["msg"]["do"].is_string() {
            return;
        }
        let mut q = self.0.borrow_mut();
        if q.len() < 256 {
            q.push_back(Message::Command(envelope["msg"].take()));
        }
    }
    pub fn drag(&self, event: DragDropEvent) {
        let mut q = self.0.borrow_mut();
        if matches!(event, DragDropEvent::Over { .. })
            && matches!(q.back(), Some(Message::Drag(DragDropEvent::Over { .. })))
        {
            q.pop_back();
        }
        if q.len() < 256 {
            q.push_back(Message::Drag(event));
        }
    }
}
struct Pending {
    id: String,
    paths: Vec<PathBuf>,
    at: Instant,
}
pub(super) struct Board {
    pub(super) desk: Desk,
    pub inbox: Inbox,
    pub nonce: String,
    pub visible: bool,
    pub actions: Vec<Request>,
    pub opened: bool,
    started: bool,
    tracking: bool,
    pending: Option<Pending>,
    retry_layout: Option<Value>,
}

pub(super) fn work(display: Display) -> Value {
    let area = display.work;
    json!({"x":area.x-display.bounds.x,"y":area.y-display.bounds.y,"width":area.width,"height":area.height})
}

impl Board {
    pub fn open(home: &Path, folder: Option<PathBuf>) -> Result<Self> {
        Ok(Self {
            desk: Desk::open(home, folder)?,
            inbox: Inbox::default(),
            nonce: Uuid::new_v4().to_string(),
            started: false,
            tracking: false,
            pending: None,
            visible: false,
            actions: vec![],
            opened: false,
            retry_layout: None,
        })
    }
    pub fn mount(&mut self, view: &WebView, display: Display, climate: &Value) -> Result<()> {
        if self.started {
            return Ok(());
        }
        self.started = true;
        let config = json!({"token":self.nonce,"area":work(display),"weather":climate["weather"],"groups":climate["groups"]});
        view.evaluate_script(&format!("window.LiteBoard.mount({config})"))
            .context("桌面收纳启动失败")
    }
    fn drag_event(&mut self, e: DragDropEvent, now: Instant) -> Vec<Value> {
        let mut token = None;
        let (kind, (x, y)) = match e {
            DragDropEvent::Enter { position, .. } => {
                self.pending = None;
                ("enter", position)
            }
            DragDropEvent::Over { position } => ("over", position),
            DragDropEvent::Drop { paths, position } if !paths.is_empty() && paths.len() <= 512 => {
                let id = Uuid::new_v4().to_string();
                token = Some(id.clone());
                self.pending = Some(Pending { id, paths, at: now });
                ("drop", position)
            }
            _ => {
                self.pending = None;
                ("leave", (0, 0))
            }
        };
        vec![json!({"drop":{"type":kind,"x":x,"y":y,"token":token}})]
    }
    fn command(&mut self, view: &WebView, window: &Window, msg: &Value, now: Instant) -> Result<Vec<Value>> {
        match msg["do"].as_str().unwrap_or_default() {
            "mounted" => self.visible = true,
            "failed" => bail!("桌面收纳未能载入"),
            "focus" => {
                // MoveFocus on an already focused WebView blurs the document and
                // cancels an active pointer gesture between down and move.
                use windows_sys::Win32::UI::{
                    Input::KeyboardAndMouse::GetFocus, WindowsAndMessaging::IsChild,
                };
                let focus = unsafe { GetFocus() };
                if self.visible && unsafe { IsChild(window.hwnd, focus) } == 0 {
                    let _ = view.focus();
                }
            }
            "tracking" => self.tracking = msg["active"] == true,
            "panel" => self.actions.push(Request::Panel(msg["page"] == "weather")),
            "disable" => self.actions.push(Request::Disable),
            "weather" => self.actions.push(Request::Weather(msg.clone())),
            "drop" => {
                let job = self.pending.take().context("请重新拖入文件")?;
                ensure!(
                    msg["token"] == job.id && now.saturating_duration_since(job.at) < Duration::from_secs(30),
                    "拖入已过期，请重试"
                );
                if msg["cancel"] != true {
                    return self
                        .desk
                        .dropped(window.hwnd, job.paths, msg["to"].as_str(), false);
                }
            }
            "start" if !self.visible => return self.desk.command(window.hwnd, msg),
            "save" => {
                let version = &msg["version"];
                return match self.desk.command(window.hwnd, msg) {
                    Ok(_) => {
                        self.retry_layout = None;
                        self.actions.push(Request::StylesChanged);
                        Ok(vec![json!({"layoutSaved":version})])
                    }
                    Err(e) => {
                        self.retry_layout = Some(msg.clone());
                        Ok(vec![json!({"layoutFailed":version,"toast":e.to_string()})])
                    }
                };
            }
            _ if self.visible => {
                self.opened |= msg["do"] == "open";
                return self.desk.command(window.hwnd, msg);
            }
            _ => {}
        }
        Ok(vec![])
    }
    pub fn tick(&mut self, view: &WebView, window: &Window, now: Instant) -> Result<()> {
        if !self.started {
            return Ok(());
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|p| now.saturating_duration_since(p.at) >= Duration::from_secs(30))
        {
            self.pending = None
        }
        // Calling Shell can re-enter the window procedure and enqueue fresh IPC.
        let queue = std::mem::take(&mut *self.inbox.0.borrow_mut());
        let mut messages = Vec::new();
        for event in queue {
            match event {
                Message::Drag(e) => messages.extend(self.drag_event(e, now)),
                Message::Command(cmd) => match self.command(view, window, &cmd, now) {
                    Ok(ms) => {
                        // The Shell drag loop blocks until release, so a drop back onto
                        // the desktop is already queued. Report it before the drag ends.
                        if cmd["do"] == "drag" {
                            let queue = std::mem::take(&mut *self.inbox.0.borrow_mut());
                            for event in queue {
                                match event {
                                    Message::Drag(e) => messages.extend(self.drag_event(e, now)),
                                    other => self.inbox.0.borrow_mut().push_back(other),
                                }
                            }
                        }
                        messages.extend(ms)
                    }
                    Err(e) if !self.visible || cmd["do"] == "failed" => return Err(e),
                    Err(e) => messages.push(json!({"toast":e.to_string()})),
                },
            }
        }
        if self.tracking {
            if unsafe { GetAsyncKeyState(VK_LBUTTON as i32) } >= 0 {
                self.tracking = false
            } else if desktop::pointer().is_some_and(|p| !window.hit(p)) {
                self.tracking = false;
                messages.push(json!({"dragOutside":true}));
            }
        }
        messages.extend(self.desk.tick(now));
        if !self.visible
            && let Some(error) = messages.iter().find_map(|m| m["toast"].as_str())
        {
            bail!("无法读取桌面：{error}")
        }
        if !messages.is_empty() {
            // A quoted JSON string keeps labels and shortcut names inert.
            let json = json!(serde_json::to_string(&messages)?);
            view.evaluate_script(&format!("window.LiteBoard.receive(JSON.parse({json}))"))
                .context("桌面图标无法更新")?;
        }
        Ok(())
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        // The last drag can land in the same message batch as Quit or a
        // monitor change. Flush only visual layout. Never replay file actions.
        let mut buffer = self.inbox.0.borrow_mut();
        let latest = buffer
            .iter_mut()
            .rev()
            .find_map(|event| match event {
                Message::Command(v) if v["do"] == "save" => Some(v.take()),
                _ => None,
            })
            .or_else(|| self.retry_layout.take());
        if let Some(save) = latest {
            let _ = self.desk.command(std::ptr::null_mut(), &save);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_another_windows_requests() {
        let q = Inbox::default();
        q.receive(r#"{"token":"wrong","msg":{"do":"start"}}"#, "current");
        q.receive("ready", "current");
        q.receive(r#"{"token":"current","msg":{"do":"list"}}"#, "current");
        assert_eq!(q.0.borrow().len(), 1);
    }
}
