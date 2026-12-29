//! The desktop's short prompt is a native single-line EDIT. Its window and
//! each queued action are owned by one Quick instance on the UI thread.
use super::*;
use std::{cell::Cell, rc::Rc};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::{
        Controls::{DRAWITEMSTRUCT, EM_SETCUEBANNER, EM_SETLIMITTEXT, ODS_FOCUS, ODS_SELECTED},
        Input::KeyboardAndMouse::{EnableWindow, GetKeyState, IsWindowEnabled, SetFocus, VK_SHIFT},
    },
};

const INPUT: u32 = 101;
const SUBMIT: u32 = 102;
const HISTORY: u32 = 103;
const CLOSE: u32 = 104;
const WIDTH: i32 = 264;
const HEIGHT: i32 = 94;
const TAIL: i32 = 11;

#[derive(Debug, PartialEq)]
pub enum QuickAction {
    Send(String),
    Close,
    History,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Layout {
    x: i32,
    y: i32,
    dpi: u32,
    tail: Option<i32>,
}

fn px(n: i32, dpi: u32) -> i32 {
    (n * dpi as i32 + 48) / 96
}

fn layout([x, y]: [i32; 2], area: RECT, dpi: u32) -> Layout {
    let w = px(WIDTH, dpi);
    let h = px(HEIGHT + TAIL, dpi);
    let left = (x - w / 2).clamp(area.left, (area.right - w).max(area.left));
    let above = y - h + px(3, dpi);
    let top = above.clamp(area.top, (area.bottom - h).max(area.top));
    let tail = (top == above).then(|| (x - left).clamp(px(20, dpi), w - px(20, dpi)));
    Layout {
        x: left,
        y: top,
        dpi,
        tail,
    }
}

struct Card {
    name: String,
    position: Cell<Layout>,
    detached: Cell<bool>,
    composing: Cell<bool>,
    ready: Cell<bool>,
    busy: Cell<bool>,
    pending: Cell<Option<QuickAction>>,
    font: Cell<HFONT>,
}

pub struct Quick {
    hwnd: HWND,
    card: Rc<Card>,
    anchor: [i32; 2],
}

impl Quick {
    pub fn open(_home: &Path, anchor: [i32; 2], name: &str, ready: bool, busy: bool) -> Result<Self> {
        let quick = Self::create(anchor, name, ready, busy)?;
        quick.focus();
        Ok(quick)
    }

    fn create(anchor: [i32; 2], name: &str, ready: bool, busy: bool) -> Result<Self> {
        let class = wide("LitePet.Quick");
        let hwnd = unsafe {
            let wc = WNDCLASSW {
                hInstance: instance(),
                lpszClassName: class.as_ptr(),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                lpfnWndProc: Some(window_proc),
                ..Default::default()
            };
            RegisterClassW(&wc);
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                class.as_ptr(),
                wide("快速提问").as_ptr(),
                WS_POPUP | WS_CLIPCHILDREN,
                anchor[0],
                anchor[1],
                1,
                1,
                null_mut(),
                null_mut(),
                instance(),
                null(),
            )
        };
        ensure!(!hwnd.is_null(), "无法打开快速提问");
        let position = layout(anchor, work_area(anchor[0], anchor[1]), dpi(hwnd));
        let card = Rc::new(Card {
            name: format!("问问 {}", name.trim()),
            position: Cell::new(position),
            ready: Cell::new(ready),
            busy: Cell::new(busy),
            composing: Cell::new(false),
            detached: Cell::new(false),
            pending: Cell::new(None),
            font: Cell::new(null_mut()),
        });
        let quick = Self { hwnd, card, anchor };
        // The state outlives the HWND, including nested paint and IME messages.
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Rc::as_ptr(&quick.card) as isize);
            for (id, label) in [
                (INPUT, ""),
                (SUBMIT, "发送"),
                (HISTORY, "对话记录"),
                (CLOSE, "关闭"),
            ] {
                let (class, style) = if id == INPUT {
                    ("EDIT", ES_AUTOHSCROLL)
                } else {
                    ("BUTTON", BS_OWNERDRAW)
                };
                let child = CreateWindowExW(
                    0,
                    wide(class).as_ptr(),
                    wide(label).as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | style as u32,
                    0,
                    0,
                    1,
                    1,
                    hwnd,
                    id as usize as HMENU,
                    instance(),
                    null(),
                );
                ensure!(!child.is_null(), "无法创建提问控件");
                ensure!(
                    SetWindowSubclass(child, Some(input_proc), id as usize, 0) != 0,
                    "无法启用输入控件"
                );
            }
            let edit = widget(hwnd, INPUT);
            SendMessageW(edit, EM_SETLIMITTEXT, 4000, 0);
            SendMessageW(edit, EM_SETCUEBANNER, 1, wide("想问点什么…").as_ptr() as LPARAM);
        }
        quick.card.place(hwnd, position);
        quick.card.status(hwnd);
        Ok(quick)
    }

    pub fn focus(&self) {
        unsafe {
            ShowWindow(self.hwnd, SW_SHOWNORMAL);
            SetForegroundWindow(self.hwnd);
            SetFocus(widget(self.hwnd, INPUT));
        }
    }

    pub fn update(&mut self, anchor: [i32; 2], ready: bool, busy: bool) {
        if self.card.ready.get() != ready || self.card.busy.get() != busy {
            self.card.ready.set(ready);
            self.card.busy.set(busy);
            self.card.status(self.hwnd);
        }
        if self.anchor != anchor && !self.card.detached.get() {
            self.anchor = anchor;
            self.card.place(
                self.hwnd,
                layout(anchor, work_area(anchor[0], anchor[1]), dpi(self.hwnd)),
            );
        }
    }

    pub fn poll(&self) -> Option<QuickAction> {
        self.card.pending.take()
    }
}

impl Drop for Quick {
    fn drop(&mut self) {
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            DestroyWindow(self.hwnd);
            let font = self.card.font.get();
            if !font.is_null() {
                DeleteObject(font);
            }
        }
    }
}

fn widget(hwnd: HWND, id: u32) -> HWND {
    unsafe { GetDlgItem(hwnd, id as i32) }
}

fn font(size: i32, weight: i32) -> HFONT {
    unsafe {
        CreateFontW(
            -size,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            wide("Microsoft YaHei UI").as_ptr(),
        )
    }
}

impl Card {
    fn status(&self, hwnd: HWND) {
        let label = self.label(SUBMIT);
        unsafe {
            let submit = widget(hwnd, SUBMIT);
            SetWindowTextW(submit, wide(label).as_ptr());
            EnableWindow(submit, (!self.ready.get() || !self.busy.get()) as i32);
            InvalidateRect(hwnd, null(), 0);
            InvalidateRect(submit, null(), 0);
        }
    }

    fn label(&self, id: u32) -> &'static str {
        match id {
            CLOSE => "✕",
            HISTORY => "对话记录",
            _ if !self.ready.get() => "设置",
            _ if self.busy.get() => "等待",
            _ => "发送",
        }
    }

    fn hint(&self) -> &'static str {
        if !self.ready.get() {
            "先在设置中启用对话模型。"
        } else if self.busy.get() {
            "正在想上一条消息，稍后再问吧～"
        } else {
            "Enter 提问 · 点气泡看完整回答"
        }
    }

    fn place(&self, hwnd: HWND, pos: Layout) {
        let old = self.position.replace(pos);
        let px = |n| px(n, pos.dpi);
        let w = px(WIDTH);
        let h = px(HEIGHT);
        unsafe {
            let resize = self.font.get().is_null() || old.dpi != pos.dpi;
            if resize {
                let next = font(px(13), 400);
                let prev = self.font.replace(next);
                SendMessageW(widget(hwnd, INPUT), WM_SETFONT, next as WPARAM, 0);
                if !prev.is_null() {
                    DeleteObject(prev);
                }
                for (id, x, y, width, height) in [
                    (INPUT, 16, 38, 178, 21),
                    (SUBMIT, 204, 32, 50, 31),
                    (HISTORY, 168, 5, 60, 22),
                    (CLOSE, 232, 5, 22, 22),
                ] {
                    MoveWindow(widget(hwnd, id), px(x), px(y), px(width), px(height), 0);
                }
            }
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                pos.x,
                pos.y,
                w,
                px(HEIGHT + TAIL),
                SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            );
            if !resize && old.tail == pos.tail {
                return;
            }
            let region = CreateRoundRectRgn(0, 0, w + 1, h + 1, px(32), px(32));
            if region.is_null() {
                return;
            }
            if let Some(x) = pos.tail {
                let points = [
                    POINT {
                        x: x - px(8),
                        y: h - 1,
                    },
                    POINT {
                        x: x + px(8),
                        y: h - 1,
                    },
                    POINT {
                        x,
                        y: px(HEIGHT + TAIL),
                    },
                ];
                let tail = CreatePolygonRgn(points.as_ptr(), 3, WINDING);
                if !tail.is_null() {
                    CombineRgn(region, region, tail, RGN_OR);
                    DeleteObject(tail);
                }
            }
            if SetWindowRgn(hwnd, region, 1) == 0 {
                DeleteObject(region);
            }
            InvalidateRect(hwnd, null(), 0);
        }
    }

    fn act(&self, hwnd: HWND, id: u32) {
        let action = match id {
            CLOSE => QuickAction::Close,
            HISTORY => QuickAction::History,
            SUBMIT if !self.ready.get() => QuickAction::Settings,
            SUBMIT if !self.busy.get() && !self.composing.get() => {
                let mut value = [0u16; 4001];
                let count =
                    unsafe { GetWindowTextW(widget(hwnd, INPUT), value.as_mut_ptr(), value.len() as i32) };
                let value = String::from_utf16_lossy(&value[..count as usize]);
                let text = value.trim();
                if text.is_empty() {
                    unsafe {
                        SetFocus(widget(hwnd, INPUT));
                    }
                    return;
                }
                QuickAction::Send(text.to_owned())
            }
            _ => return,
        };
        self.pending.set(self.pending.take().or(Some(action)));
    }
}

const INK: u32 = 0x6b4630;
const PAPER: u32 = 0xfff0dc;

fn color(rgb: u32) -> u32 {
    rgb.swap_bytes() >> 8
}
fn rounded(dc: HDC, r: RECT, radius: i32, fill: u32) {
    unsafe {
        let old_pen = SelectObject(dc, GetStockObject(NULL_PEN));
        let old_brush = SelectObject(dc, GetStockObject(DC_BRUSH));
        SetDCBrushColor(dc, color(fill));
        RoundRect(dc, r.left, r.top, r.right, r.bottom, radius * 2, radius * 2);
        SelectObject(dc, old_pen);
        SelectObject(dc, old_brush);
    }
}
fn draw(dc: HDC, mut r: RECT, text: &str, size: i32, bold: bool, ink: u32, center: bool) {
    unsafe {
        let face = font(size, if bold { 650 } else { 400 });
        let old = SelectObject(dc, face);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, color(ink));
        let format = DT_SINGLELINE
            | DT_VCENTER
            | DT_NOPREFIX
            | DT_END_ELLIPSIS
            | if center { DT_CENTER } else { DT_LEFT };
        DrawTextW(dc, wide(text).as_ptr(), -1, &mut r, format);
        SelectObject(dc, old);
        DeleteObject(face);
    }
}

impl Card {
    fn paint(&self, hwnd: HWND) {
        // Composite in memory so moving the card never exposes a partial gradient.
        let dpi = self.position.get().dpi;
        let (w, h) = (px(WIDTH, dpi), px(HEIGHT + TAIL, dpi));
        unsafe {
            let mut paint = PAINTSTRUCT::default();
            let target = BeginPaint(hwnd, &mut paint);
            let dc = CreateCompatibleDC(target);
            let bitmap = CreateCompatibleBitmap(target, w, h);
            if !dc.is_null() && !bitmap.is_null() {
                let old = SelectObject(dc, bitmap);
                self.background(dc);
                BitBlt(target, 0, 0, w, h, dc, 0, 0, SRCCOPY);
                SelectObject(dc, old);
            } else {
                self.background(target);
            }
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
            if !dc.is_null() {
                DeleteDC(dc);
            }
            EndPaint(hwnd, &paint);
        }
    }

    fn background(&self, dc: HDC) {
        let dpi = self.position.get().dpi;
        let px = |v| px(v, dpi);
        let rect = |x, y, right, bottom| RECT {
            left: px(x),
            top: px(y),
            right: px(right),
            bottom: px(bottom),
        };
        unsafe {
            let brush = GetStockObject(DC_BRUSH);
            SetDCBrushColor(dc, color(0xf3d9b5));
            FillRect(dc, &rect(0, 0, WIDTH, HEIGHT + TAIL), brush);
            let saved = SaveDC(dc);
            let clip = CreateRoundRectRgn(
                px(1),
                px(1),
                px(WIDTH - 1) + 1,
                px(HEIGHT - 1) + 1,
                px(30),
                px(30),
            );
            if !clip.is_null() {
                ExtSelectClipRgn(dc, clip, RGN_AND);
                DeleteObject(clip);
            }
            let h = px(HEIGHT);
            for y in 0..h {
                let tone = 0xfffcf6 - ((12 * y / h) as u32 * 256 + (26 * y / h) as u32);
                SetDCBrushColor(dc, color(tone));
                FillRect(
                    dc,
                    &RECT {
                        left: 0,
                        top: y,
                        right: px(WIDTH),
                        bottom: y + 1,
                    },
                    brush,
                );
            }
            RestoreDC(dc, saved);
            if let Some(x) = self.position.get().tail {
                SetDCBrushColor(dc, color(PAPER));
                FillRect(
                    dc,
                    &RECT {
                        left: x - px(8),
                        top: h - px(2),
                        right: x + px(8),
                        bottom: px(HEIGHT + TAIL),
                    },
                    brush,
                );
            }
            rounded(dc, rect(10, 32, 200, 63), px(6), 0xf0cfa0);
            rounded(dc, rect(12, 34, 198, 61), px(5), 0xffffff);
            draw(dc, rect(11, 4, 163, 28), &self.name, px(13), true, INK, false);
            draw(
                dc,
                rect(11, 65, 256, 88),
                self.hint(),
                px(11),
                false,
                0x8a6a50,
                false,
            );
        }
    }

    fn draw_button(&self, item: &DRAWITEMSTRUCT) {
        let id = item.CtlID;
        let dpi = self.position.get().dpi;
        let px = |v| px(v, dpi);
        let dc = item.hDC;
        let r = item.rcItem;
        let submit = id == SUBMIT;
        let selected = item.itemState & (ODS_FOCUS | ODS_SELECTED) != 0;
        let waiting = submit && self.ready.get() && self.busy.get();
        let bg = if submit { 0xfff6e9 } else { 0xfffaf1 };
        unsafe {
            SetDCBrushColor(dc, color(bg));
            FillRect(dc, &r, GetStockObject(DC_BRUSH));
        }
        if submit || selected {
            let fill = match (waiting, selected, submit) {
                (true, _, _) => 0xf8e3ca,
                (_, true, true) => 0xf3a64f,
                (_, _, true) => 0xf6b65a,
                _ => 0xffe1a8,
            };
            rounded(dc, r, px(7), fill);
        }
        let size = if id == HISTORY { 11 } else { 12 };
        draw(
            dc,
            r,
            self.label(id),
            px(size),
            submit,
            if waiting { 0x996d4a } else { INK },
            true,
        );
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let Some(card) = (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Card).as_ref() else {
            return DefWindowProcW(hwnd, msg, w, l);
        };
        match msg {
            WM_CLOSE => card.act(hwnd, CLOSE),
            WM_ACTIVATE if w & 0xffff == WA_INACTIVE as usize && !card.composing.get() => {
                card.act(hwnd, CLOSE)
            }
            WM_COMMAND if (w >> 16) == BN_CLICKED as usize && l != 0 => card.act(hwnd, (w & 0xffff) as u32),
            WM_PAINT => card.paint(hwnd),
            WM_PRINTCLIENT if w != 0 => card.background(w as HDC),
            WM_ERASEBKGND => return 1,
            WM_CTLCOLOREDIT => {
                SetBkColor(w as HDC, 0xffffff);
                SetTextColor(w as HDC, color(INK));
                return GetStockObject(WHITE_BRUSH) as LRESULT;
            }
            WM_DRAWITEM if l != 0 => {
                card.draw_button(&*(l as *const DRAWITEMSTRUCT));
                return 1;
            }
            WM_NCHITTEST => {
                let pos = card.position.get();
                let x = (l as i16) as i32 - pos.x;
                let y = ((l >> 16) as i16) as i32 - pos.y;
                if x < px(166, pos.dpi) && y < px(29, pos.dpi) {
                    return HTCAPTION as LRESULT;
                }
                return HTCLIENT as LRESULT;
            }
            WM_ENTERSIZEMOVE => {
                card.detached.set(true);
            }
            WM_EXITSIZEMOVE => {
                let mut r = RECT::default();
                GetWindowRect(hwnd, &mut r);
                let area = work_area(r.left, r.top);
                let mut pos = card.position.get();
                pos.x = r
                    .left
                    .clamp(area.left, (area.right - px(WIDTH, pos.dpi)).max(area.left));
                pos.y = r
                    .top
                    .clamp(area.top, (area.bottom - px(HEIGHT, pos.dpi)).max(area.top));
                pos.tail = None;
                card.place(hwnd, pos);
            }
            WM_DPICHANGED if l != 0 => {
                let r = *(l as *const RECT);
                card.place(
                    hwnd,
                    Layout {
                        x: r.left,
                        y: r.top,
                        dpi: (w & 0xffff) as u32,
                        tail: None,
                    },
                );
            }
            _ => return DefWindowProcW(hwnd, msg, w, l),
        }
        0
    }
}

// Retain the stock edit procedure for composition, candidate selection,
// clipboard shortcuts, caret navigation and accessibility.
unsafe extern "system" fn input_proc(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    unsafe {
        if msg == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, Some(input_proc), id);
            return DefSubclassProc(hwnd, msg, w, l);
        }
        let parent = GetParent(hwnd);
        let Some(card) = (GetWindowLongPtrW(parent, GWLP_USERDATA) as *const Card).as_ref() else {
            return DefSubclassProc(hwnd, msg, w, l);
        };
        match msg {
            WM_IME_STARTCOMPOSITION => card.composing.set(true),
            WM_IME_ENDCOMPOSITION => card.composing.set(false),
            WM_KEYDOWN if !card.composing.get() && matches!(w, 9 | 13 | 27) => {
                if l & (1 << 30) != 0 {
                    return 0;
                }
                let shift = GetKeyState(VK_SHIFT as i32) < 0;
                match w {
                    9 => {
                        let mut next = id as u32;
                        for _ in 0..4 {
                            next = INPUT + (next - INPUT + if shift { 3 } else { 1 }) % 4;
                            let target = widget(parent, next);
                            if IsWindowEnabled(target) != 0 {
                                SetFocus(target);
                                break;
                            }
                        }
                    }
                    13 if !shift => card.act(parent, if id as u32 == INPUT { SUBMIT } else { id as u32 }),
                    27 => card.act(parent, CLOSE),
                    _ => {}
                }
                return 0;
            }
            WM_CHAR if matches!(w, 9 | 13 | 27) && !card.composing.get() => return 0,
            _ => {}
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_pet_on_a_scaled_secondary_screen() {
        let work = RECT {
            left: -1920,
            top: 80,
            right: 0,
            bottom: 1160,
        };
        let high = layout([-1850, 90], work, 144);
        assert_eq!((high.x, high.y, high.tail), (-1920, 80, None));
        let edge = layout([-12, 900], work, 144);
        assert_eq!(edge.x + px(WIDTH, 144), 0);
        assert_eq!(edge.tail, Some(px(WIDTH - 20, 144)));
        assert_eq!(edge.y + px(HEIGHT + TAIL, 144), 900 + px(3, 144));
    }

    #[test]
    fn native_edit_preserves_composition_and_drafts() {
        let mut q = Quick::create([240, 290], "小可酱", true, false).unwrap();
        let edit = widget(q.hwnd, INPUT);
        let enter = || unsafe { SendMessageW(edit, WM_KEYDOWN, 13, 0) };
        enter();
        assert_eq!(q.poll(), None);
        unsafe {
            SetWindowTextW(edit, wide("  早安，小可酱！🐾  ").as_ptr());
            SendMessageW(edit, WM_IME_STARTCOMPOSITION, 0, 0);
        }
        enter();
        assert_eq!(q.poll(), None);
        unsafe {
            SendMessageW(edit, WM_IME_ENDCOMPOSITION, 0, 0);
        }
        q.update([240, 291], true, true);
        enter();
        assert_eq!(q.poll(), None);
        q.update([240, 292], true, false);
        enter();
        assert_eq!(q.poll(), Some(QuickAction::Send("早安，小可酱！🐾".into())));
        assert_eq!(q.poll(), None);
        unsafe {
            SendMessageW(edit, WM_KEYDOWN, 27, 0);
        }
        assert_eq!(q.poll(), Some(QuickAction::Close));
    }

    #[test]
    fn buttons_and_closes_belong_to_their_own_popups() {
        let a = Quick::create([480, 390], "小可酱", false, false).unwrap();
        let b = Quick::create([480, 390], "团子", true, false).unwrap();
        unsafe {
            SendMessageW(widget(a.hwnd, SUBMIT), BM_CLICK, 0, 0);
            SendMessageW(widget(b.hwnd, HISTORY), BM_CLICK, 0, 0);
        }
        assert_eq!(a.poll(), Some(QuickAction::Settings));
        assert_eq!(b.poll(), Some(QuickAction::History));
        unsafe {
            SendMessageW(a.hwnd, WM_CLOSE, 0, 0);
        }
        drop(a);
        assert_eq!(b.poll(), None);
        unsafe {
            SendMessageW(widget(b.hwnd, CLOSE), BM_CLICK, 0, 0);
        }
        assert_eq!(b.poll(), Some(QuickAction::Close));
    }
}
