//! Native per-pixel Windows sprites. A fully transparent pixel does not
//! participate in hit testing. The panel does not own these windows.
use super::*;
use image::RgbaImage;
use litepet_core::world::Rect;
use std::ffi::c_void;
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::Gdi::*;

pub struct Layer {
    pub hwnd: HWND,
    xy: Option<(i32, i32)>,
    visible: bool,
}

impl Layer {
    pub fn new(class: &[u16], name: &str) -> Result<Self> {
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                class.as_ptr(),
                wide(name).as_ptr(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                instance(),
                null(),
            )
        };
        ensure!(!hwnd.is_null(), "无法创建桌面透明窗口");
        Ok(Self {
            hwnd,
            xy: None,
            visible: false,
        })
    }
    pub fn has_pixels(&self) -> bool {
        self.xy.is_some()
    }
    pub fn hide(&mut self) {
        if self.visible {
            unsafe {
                ShowWindow(self.hwnd, SW_HIDE);
            }
            self.visible = false;
        }
    }
    fn show(&mut self) {
        if !self.visible {
            #[cfg(any(test, debug_assertions))]
            if crate::wallpaper::fixture::active() {
                let mut r = RECT::default();
                assert!(
                    unsafe {
                        GetWindowRect(self.hwnd, &mut r) != 0
                            && r.right <= GetSystemMetrics(SM_XVIRTUALSCREEN)
                    },
                    "test pet must remain offscreen"
                );
            }
            unsafe {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            self.visible = true;
        }
    }
    pub fn position(&mut self, x: i32, y: i32) {
        #[cfg(any(test, debug_assertions))]
        let x = crate::wallpaper::fixture::sprite_x(x);
        if self.xy != Some((x, y)) {
            unsafe {
                SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST,
                    x,
                    y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                );
            }
            self.xy = Some((x, y));
        }
        self.show();
    }
    pub fn paint(&mut self, image: &RgbaImage, x: i32, y: i32, clip: Option<Rect>) -> Result<()> {
        let width = image.width() as i32;
        let height = image.height() as i32;
        let surface = Surface::new(width, height)?;
        let pixels = unsafe {
            std::slice::from_raw_parts_mut(surface.bits.cast::<u8>(), (width * height * 4) as usize)
        };
        for (idx, (pixel, out)) in image.pixels().zip(pixels.chunks_exact_mut(4)).enumerate() {
            let [r, g, b, a] = pixel.0;
            // Near-transparent provider noise must not intercept clicks in the empty part of a sprite.
            if a <= 8
                || clip.is_some_and(|rect| {
                    !rect.contains((x + idx as i32 % width) as f32, (y + idx as i32 / width) as f32)
                })
            {
                out.fill(0);
            } else {
                let mul = |c: u8| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
                out.copy_from_slice(&[mul(b), mul(g), mul(r), a]);
            }
        }
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        #[cfg(any(test, debug_assertions))]
        let x = crate::wallpaper::fixture::sprite_x(x);
        let ok = unsafe {
            UpdateLayeredWindow(
                self.hwnd,
                null_mut(),
                &POINT { x, y },
                &SIZE {
                    cx: width,
                    cy: height,
                },
                surface.dc,
                &POINT { x: 0, y: 0 },
                0,
                &blend,
                ULW_ALPHA,
            )
        };
        ensure!(ok != 0, "无法更新桌面图像");
        self.xy = Some((x, y));
        self.show();
        Ok(())
    }
}
impl Drop for Layer {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}

/// A top-down DIB selected into a private memory DC for its entire lifetime.
struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut c_void,
}
impl Surface {
    fn new(width: i32, height: i32) -> Result<Self> {
        ensure!(
            (1..=4096).contains(&width) && (1..=4096).contains(&height),
            "窗口尺寸超出范围"
        );
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = width;
        info.bmiHeader.biHeight = -height;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits = null_mut();
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            ensure!(!dc.is_null(), "无法创建绘图上下文");
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() {
                DeleteDC(dc);
                bail!("无法创建位图")
            }
            let old = SelectObject(dc, bitmap);
            Ok(Self {
                dc,
                bitmap,
                old,
                bits,
            })
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

/// Alpha mask for desktop labels. Keep GDI allocation out of the per-frame path.
pub(crate) fn text_mask(
    text: &str,
    size: u32,
    bold: bool,
    face: litepet_desktop::Face,
    limit: u32,
) -> Option<RgbaImage> {
    use litepet_desktop::Face;
    let height = size as i32 * 2;
    let text = wide(text);
    let tile = matches!(face, Face::Tile);
    let stride = (limit as i32 * 2)
        .min(4096)
        .min((text.len() as i32 * height).max(64));
    let rows = if tile { 4 * height } else { 2 * height };
    let surface = Surface::new(stride, rows).ok()?;
    let mut bounds = RECT {
        left: 0,
        top: 0,
        right: stride,
        bottom: rows,
    };
    fn register(data: &'static [u8]) -> bool {
        let mut count = 0;
        unsafe {
            !AddFontMemResourceEx(
                data.as_ptr().cast(),
                data.len() as u32,
                null_mut(),
                &raw mut count,
            )
            .is_null()
        }
    }
    unsafe {
        static TITLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        static NUMBER: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let (family, weight) = match face {
            Face::Title
                if *TITLE.get_or_init(|| register(include_bytes!("../../assets/desktop/title.ttf"))) =>
            {
                ("ZCOOL KuaiLe", 400)
            }
            Face::Number
                if *NUMBER.get_or_init(|| register(include_bytes!("../../assets/desktop/num.ttf"))) =>
            {
                ("Baloo 2", 800)
            }
            _ => ("Microsoft YaHei UI", if bold { 700 } else { 500 }),
        };
        let font = CreateFontW(
            -height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET as _,
            0,
            0,
            ANTIALIASED_QUALITY as _,
            0,
            wide(family).as_ptr(),
        );
        if font.is_null() {
            return None;
        }
        let old = SelectObject(surface.dc, font);
        SetBkColor(surface.dc, 0);
        SetTextColor(surface.dc, 0xffffff);
        std::ptr::write_bytes(surface.bits.cast::<u8>(), 0, (stride * rows * 4) as usize);
        let flags = if tile {
            let mut metrics: TEXTMETRICW = std::mem::zeroed();
            GetTextMetricsW(surface.dc, &mut metrics);
            bounds.bottom = (metrics.tmHeight * 2).clamp(1, rows);
            DT_WORDBREAK | DT_EDITCONTROL | DT_CENTER | DT_NOPREFIX
        } else {
            let flags = DT_SINGLELINE | DT_NOPREFIX;
            DrawTextW(surface.dc, text.as_ptr(), -1, &mut bounds, flags | DT_CALCRECT);
            bounds.right = bounds.right.clamp(1, stride);
            bounds.bottom = bounds.bottom.clamp(1, rows);
            flags
        };
        DrawTextW(
            surface.dc,
            text.as_ptr(),
            -1,
            &mut bounds,
            flags | DT_END_ELLIPSIS,
        );
        GdiFlush();
        SelectObject(surface.dc, old);
        DeleteObject(font);
        let data = std::slice::from_raw_parts(surface.bits.cast::<u8>(), (stride * rows * 4) as usize);
        Some(RgbaImage::from_fn(
            (bounds.right as u32).div_ceil(2),
            (bounds.bottom as u32).div_ceil(2),
            |x, y| {
                let row = stride as usize * 4;
                let i = 2 * (y as usize * row + x as usize * 4);
                let a = data[i] as u16 + data[i + 4] as u16 + data[i + row] as u16 + data[i + row + 4] as u16;
                image::Rgba([255, 255, 255, ((a + 2) / 4) as u8])
            },
        ))
    }
}

/// A text mask rendered with the user's system fonts, composited over a
/// softly outlined speech balloon. Only regenerated when the text changes.
pub fn balloon(text: &str, dpi: u32) -> Result<RgbaImage> {
    let scale = (dpi as f32 / 96.).clamp(1., 3.);
    let px = |n: i32| (n as f32 * scale).round() as i32;
    let text = wide(text);
    let surface = Surface::new(px(286), px(142))?;
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: px(256),
        bottom: px(114),
    };
    let style = DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL;
    let (w, h) = unsafe {
        let font = CreateFontW(
            -px(15),
            0,
            0,
            0,
            500,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            ANTIALIASED_QUALITY as u32,
            0,
            wide("Microsoft YaHei UI").as_ptr(),
        );
        let old = SelectObject(surface.dc, font);
        SetTextColor(surface.dc, 0xffffff);
        SetBkColor(surface.dc, 0);
        std::ptr::write_bytes(surface.bits.cast::<u8>(), 0, (px(286) * px(142) * 4) as usize);
        DrawTextW(surface.dc, text.as_ptr(), -1, &mut rect, style | DT_CALCRECT);
        let w = (rect.right + px(5)).clamp(px(60), px(266));
        let h = (rect.bottom + px(3)).clamp(px(22), px(132));
        rect.right = w;
        rect.bottom = h;
        DrawTextW(
            surface.dc,
            text.as_ptr(),
            -1,
            &mut rect,
            style | DT_CENTER | DT_END_ELLIPSIS,
        );
        GdiFlush();
        SelectObject(surface.dc, old);
        DeleteObject(font);
        (w, h)
    };
    let width = w + px(32);
    let height = h + px(21);
    let pixels =
        unsafe { std::slice::from_raw_parts(surface.bits.cast::<u8>(), (px(286) * px(142) * 4) as usize) };
    let radius = px(18) as f32;
    Ok(RgbaImage::from_fn(
        width as u32,
        (height + px(10)) as u32,
        |x, y| {
            let x = x as i32;
            let y = y as i32;
            let dx = ((x - width / 2).abs() as f32 - width as f32 * 0.5 + radius).max(0.);
            let dy = ((y - height / 2).abs() as f32 - height as f32 * 0.5 + radius).max(0.);
            let mut d = dx.hypot(dy) - radius;
            if y > height - px(4) && (x - width / 2).abs() < px(15) {
                d = d.min(((x - width / 2).abs() + y - height - px(9)) as f32);
            }
            if d > 0. {
                return image::Rgba([0, 0, 0, 0]);
            }
            if d >= -1.4 * scale {
                return image::Rgba([196, 171, 233, 245]);
            }
            let tx = x - px(16);
            let ty = y - px(10);
            let alpha = if tx >= 0 && ty >= 0 && tx < w && ty < h {
                pixels[((ty * px(286) + tx) * 4) as usize] as u32
            } else {
                0
            };
            let blend = |a: u32, b: u32| ((a * (255 - alpha) + b * alpha) / 255) as u8;
            image::Rgba([blend(255, 49), blend(253, 38), blend(255, 74), 250])
        },
    ))
}
