//! The child HWND owns its own events; no desktop-wide hooks.
use std::{cell::RefCell, collections::HashMap, path::PathBuf};
use windows_sys::Win32::{
    Foundation::*,
    UI::{
        Input::KeyboardAndMouse::*,
        Shell::{DragAcceptFiles, DragQueryPoint},
        WindowsAndMessaging::*,
    },
};

pub enum Input {
    Down([f32; 2], bool, bool, bool),
    Move([f32; 2]),
    Up([f32; 2]),
    Wheel([f32; 2], i32),
    Key(u16, bool, bool),
    Text(u16),
    Drop([f32; 2], Vec<PathBuf>),
    Cancel,
}
pub struct Queue {
    hwnd: HWND,
}
thread_local! {
    static QUEUES:RefCell<HashMap<usize,(f32,Vec<Input>)>>=RefCell::default();
}
impl Queue {
    pub fn new(hwnd: HWND, dpi: f32) -> Self {
        QUEUES.with_borrow_mut(|map| map.insert(hwnd as usize, (dpi, Vec::new())));
        unsafe {
            DragAcceptFiles(hwnd, 1);
        }
        Self { hwnd }
    }
    pub fn drain(&self) -> Vec<Input> {
        QUEUES.with_borrow_mut(|map| {
            map.get_mut(&(self.hwnd as usize))
                .map(|(_, q)| std::mem::take(q))
                .unwrap_or_default()
        })
    }
}
impl Drop for Queue {
    fn drop(&mut self) {
        QUEUES.with_borrow_mut(|map| map.remove(&(self.hwnd as usize)));
    }
}
pub(crate) fn event(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    let scale = QUEUES
        .try_with(|r| r.borrow().get(&(hwnd as usize)).map(|x| x.0))
        .ok()??;
    let pos = || [(l as i16) as f32 / scale, ((l >> 16) as i16) as f32 / scale];
    let key = |v: u16| unsafe { GetKeyState(v.into()) < 0 };
    let input = match msg {
        WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
            unsafe {
                SetFocus(hwnd);
                if msg == WM_LBUTTONDOWN {
                    SetCapture(hwnd);
                }
            }
            Input::Down(pos(), msg == WM_RBUTTONDOWN, key(VK_CONTROL), key(VK_SHIFT))
        }
        WM_LBUTTONUP => {
            if unsafe { GetCapture() } == hwnd {
                unsafe {
                    ReleaseCapture();
                }
            }
            Input::Up(pos())
        }
        WM_MOUSEMOVE => Input::Move(pos()),
        WM_MOUSEWHEEL => {
            let mut p = POINT {
                x: l as i16 as i32,
                y: (l >> 16) as i16 as i32,
            };
            unsafe {
                windows_sys::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut p);
            }
            Input::Wheel([p.x as f32 / scale, p.y as f32 / scale], (w >> 16) as i16 as i32)
        }
        WM_CHAR => Input::Text(w as u16),
        WM_KEYDOWN
            if l & (1 << 30) == 0
                || w == VK_BACK as usize
                || w == VK_UP as usize
                || w == VK_DOWN as usize =>
        {
            Input::Key(w as u16, key(VK_CONTROL), key(VK_MENU))
        }
        WM_KILLFOCUS | WM_CANCELMODE => Input::Cancel,
        WM_DROPFILES => {
            let mut p = POINT::default();
            unsafe {
                DragQueryPoint(w as _, &mut p);
            }
            Input::Drop(
                [p.x as f32 / scale, p.y as f32 / scale],
                crate::native::drop_paths(w as _),
            )
        }
        _ => return None,
    };
    QUEUES.with_borrow_mut(|map| {
        if let Some((_, q)) = map.get_mut(&(hwnd as usize)) {
            if matches!(input, Input::Move(_)) && matches!(q.last(), Some(Input::Move(_))) {
                q.pop();
            }
            q.push(input);
        }
    });
    Some(0)
}
