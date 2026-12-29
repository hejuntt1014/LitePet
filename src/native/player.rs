//! The game has its own bounded WebView and can remain open with the house closed.
use super::{panel::Panel, *};
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use windows_sys::Win32::Graphics::Gdi::*;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Layout {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    scale: f32,
    tail: Option<i32>,
    short: bool,
}

#[derive(Clone, Copy, Default)]
struct Placement {
    // Collapsing a following window holds the title bar in place temporarily.
    // A drag is persistent and must survive both collapse and expansion.
    dragged: Option<[i32; 2]>,
    folded: Option<[i32; 2]>,
}

impl Placement {
    fn origin(self) -> Option<[i32; 2]> {
        self.folded.or(self.dragged)
    }

    fn move_to(&mut self, origin: [i32; 2]) {
        self.dragged = Some(origin);
        if self.folded.is_some() {
            self.folded = Some(origin);
        }
    }

    fn toggle(&mut self, window: Layout) {
        if self.folded.is_some() {
            self.expand();
        } else {
            self.folded = Some([window.x, window.y]);
        }
    }

    fn expand(&mut self) {
        self.folded = None;
    }
}

fn target_screen(hwnd: HWND, anchor: Option<[i32; 2]>) -> (RECT, u32) {
    // A dragged window can straddle two monitors. Use its largest visible
    // portion rather than a corner which may still be on the previous screen.
    unsafe {
        let current = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let monitor = match anchor {
            Some([x, y]) => MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST),
            None => current,
        };
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            let [x, y] = anchor.unwrap_or_default();
            return (work_area(x, y), dpi(hwnd));
        }
        // Before following the pet to a different display the HWND still
        // reports the old DPI. Size for the destination on the first move.
        let (mut x, mut y) = (0, 0);
        let monitor_dpi = if monitor != current
            && GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) == 0
            && x > 0
        {
            x
        } else {
            dpi(hwnd)
        };
        (info.rcWork, monitor_dpi)
    }
}

fn layout(logical: [f32; 2], area: RECT, dpi: u32, head: Option<[i32; 2]>, placement: Placement) -> Layout {
    let free = placement.origin();
    let short = placement.folded.is_some();
    let [width, height] = logical;
    let dw = (area.right - area.left).max(1);
    let dh = (area.bottom - area.top).max(1);
    let scale = (dpi as f32 / 96.).min(dw as f32 / width).min(dh as f32 / height);
    let px = |n: f32| (n * scale).round() as i32;
    let w = px(width).clamp(1, dw);
    let h = px(if short { 76. } else { height }).clamp(1, dh);
    let middle = [area.left + (dw - w) / 2, area.top + (dh - h) / 2];
    let [cx, cy] = head.unwrap_or_default();
    let attach = head.is_some() && free.is_none() && !short && cy - h + px(6.) >= area.top;
    let origin = if attach {
        [cx - w / 2, cy - h + px(6.)]
    } else if head.is_some() && free.is_none() {
        [cx - w / 2, area.top + px(8.)]
    } else {
        free.unwrap_or(middle)
    };
    let x = origin[0].clamp(area.left, (area.right - w).max(area.left));
    let y = origin[1].clamp(area.top, (area.bottom - h).max(area.top));
    let tail = attach.then(|| (((cx - x) as f32 / scale).round() as i32).clamp(34, width as i32 - 34));
    Layout {
        x,
        y,
        w,
        h,
        scale,
        tail,
        short,
    }
}

pub struct Player {
    pub panel: Panel,
    logical: [f32; 2],
    placement: Placement,
    last: Option<Layout>,
    checked: Instant,
    pub stickers_sent: bool,
}
impl Player {
    pub fn new(home: &Path, w: u32, h: u32) -> Result<Self> {
        let logical = [w as f32 + 72., h as f32 + 184.];
        let panel = Panel::window(home, logical)?;
        Ok(Self {
            panel,
            logical,
            placement: Placement::default(),
            last: None,
            checked: Instant::now(),
            stickers_sent: false,
        })
    }
    pub fn state(&self) -> Value {
        json!({"tail":self.last.and_then(|l|l.tail),"collapsed":self.last.is_some_and(|l|l.short)})
    }
    pub fn follow(&mut self, head: Option<[i32; 2]>, force: bool) {
        if !force && self.checked.elapsed() < Duration::from_millis(55) {
            return;
        }
        self.checked = Instant::now();
        let origin = self.placement.origin();
        let hwnd = self.panel.hwnd();
        let (area, dpi) = target_screen(hwnd, head.filter(|_| origin.is_none()));
        let old = self.last;
        let l = layout(self.logical, area, dpi, head, self.placement);
        let flags = SWP_NOACTIVATE | SWP_NOOWNERZORDER;
        #[cfg(debug_assertions)]
        let (l, flags) = if self.panel.isolated {
            let hidden = Layout {
                x: super::panel::isolated_left(l.w),
                y: 0,
                tail: None,
                ..l
            };
            (hidden, flags | SWP_NOZORDER)
        } else {
            (l, flags)
        };
        if old == Some(l) && !force {
            return;
        }
        unsafe {
            SetWindowPos(hwnd, HWND_TOPMOST, l.x, l.y, l.w, l.h, flags);
        }
        self.last = Some(l);
        if force || old.is_none_or(|p| p.w != l.w || p.h != l.h || p.tail != l.tail || p.scale != l.scale) {
            shape(hwnd, l);
            self.panel.resize();
            self.panel.send("geometry", &self.state());
        }
    }
    pub fn focus(&mut self, head: Option<[i32; 2]>) {
        self.placement.expand();
        self.follow(head, true);
        self.panel.focus();
    }
    pub fn collapse(&mut self, head: Option<[i32; 2]>) {
        if let Some(window) = self.last {
            self.placement.toggle(window);
        }
        self.follow(head, true);
    }
    pub fn drag(&mut self, head: Option<[i32; 2]>) {
        #[cfg(debug_assertions)]
        if self.panel.isolated {
            return;
        }
        let hwnd = self.panel.hwnd();
        unsafe {
            ReleaseCapture();
            let mut p = POINT::default();
            GetCursorPos(&mut p);
            let at = ((p.x as u16 as u32) | ((p.y as u16 as u32) << 16)) as LPARAM;
            SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION as WPARAM, at);
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect) != 0
                && self.last.is_none_or(|l| l.x != rect.left || l.y != rect.top)
            {
                self.placement.move_to([rect.left, rect.top]);
            }
        }
        self.follow(head, true);
    }
}

/// Keep the corners and the two sides of the speech tail click-through.
fn shape(hwnd: HWND, l: Layout) {
    let px = |n: i32| (n as f32 * l.scale).round() as i32;
    let edge = px(15);
    let bottom = l.h - if l.short { edge } else { px(27) };
    unsafe {
        let body = CreateRoundRectRgn(edge, edge, l.w - edge + 1, bottom + 1, px(53), px(53));
        if body.is_null() {
            return;
        }
        if let Some(tip) = l.tail {
            let points = [
                POINT {
                    x: px(tip - 50),
                    y: bottom - px(2),
                },
                POINT {
                    x: px(tip + 50),
                    y: bottom - px(2),
                },
                POINT {
                    x: px(tip + 4),
                    y: l.h - px(1),
                },
            ];
            let tail = CreatePolygonRgn(points.as_ptr(), 3, WINDING);
            if !tail.is_null() {
                CombineRgn(body, body, tail, RGN_OR);
                DeleteObject(tail);
            }
        }
        if SetWindowRgn(hwnd, body, 1) == 0 {
            DeleteObject(body);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clamps_to_secondary_screen_and_only_points_to_visible_pet() {
        let area = RECT {
            left: -1440,
            top: 30,
            right: 0,
            bottom: 890,
        };
        let mut placement = Placement::default();
        let near = layout([720., 640.], area, 96, Some([-112, 875]), placement);
        assert_eq!(near.x, -720);
        assert!(near.tail.is_some());
        assert_eq!(near.tail.unwrap() + near.x, -112);
        let high = layout([720., 640.], area, 192, Some([-50, 400]), placement);
        assert!(high.tail.is_none() && high.y + high.h <= area.bottom);
        placement.toggle(near);
        let short = layout([720., 640.], area, 96, None, placement);
        assert_eq!(short.h, 76);
        assert_eq!(short.x, -720);
    }

    #[test]
    fn returning_to_a_folded_game_restores_drag_or_resumes_following() {
        let screen = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        let mut p = Placement::default();
        let at = |p, x| layout([692., 620.], screen, 120, Some([x, 1000]), p);
        let original = at(p, 500);
        p.toggle(original);
        let folded = at(p, 1300);
        assert_eq!([folded.x, folded.y], [original.x, original.y]);
        assert!(folded.short && folded.tail.is_none());
        p.expand();
        let resumed = at(p, 1300);
        assert!(!resumed.short && resumed.tail.is_some());
        assert_eq!(resumed.x, 1300 - resumed.w / 2);

        p.move_to([75, 120]);
        let manual = at(p, 1300);
        assert!(manual.tail.is_none());
        p.toggle(manual);
        let folded = at(p, 700);
        assert!(folded.short);
        assert_eq!([folded.x, folded.y], [75, 120]);
        p.expand();
        assert_eq!(at(p, 700), manual);
        p.toggle(manual);
        p.move_to([640, 150]);
        let moved = at(p, 700);
        p.toggle(moved);
        let restored = at(p, 400);
        assert!(!restored.short && restored.tail.is_none());
        assert_eq!([restored.x, restored.y], [640, 150]);
    }

    #[test]
    fn folded_drag_to_a_monitor_edge_keeps_the_entire_restored_board_visible() {
        for (area, dpi) in [
            (
                RECT {
                    left: -1920,
                    top: 40,
                    right: 0,
                    bottom: 1080,
                },
                144,
            ),
            (
                RECT {
                    left: 135,
                    top: -1260,
                    right: 1090,
                    bottom: -35,
                },
                192,
            ),
            (
                RECT {
                    left: 1920,
                    top: 90,
                    right: 2550,
                    bottom: 530,
                },
                120,
            ),
        ] {
            let mut p = Placement::default();
            let at = |p| layout([1032., 864.], area, dpi, Some([200, 800]), p);
            p.toggle(at(p));
            p.move_to([area.right - 8, area.bottom - 8]);
            let short = at(p);
            p.expand();
            let full = at(p);
            assert!(short.short && !full.short);
            assert_eq!(short.w, full.w);
            assert_eq!(short.scale, full.scale);
            for window in [short, full] {
                assert!(window.x >= area.left && window.y >= area.top);
                assert_eq!(window.x + window.w, area.right);
                assert_eq!(window.y + window.h, area.bottom);
                assert!(window.tail.is_none());
            }
        }
    }
}
