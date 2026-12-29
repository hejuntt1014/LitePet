//! Shell images are premultiplied BGRA. A black/white raster fallback
//! recovers the transparency of legacy HICONs that only have a mask.
use super::*;
use image::{RgbaImage, imageops};
use litepet_core::art;
use windows::Win32::Foundation::SIZE;
use windows_sys::Win32::{
    Graphics::Gdi::*,
    Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL},
    UI::{
        Shell::{
            SHFILEINFOW, SHGFI_ADDOVERLAYS, SHGFI_ICON, SHGFI_PIDL, SHGFI_USEFILEATTRIBUTES, SHGetFileInfoW,
        },
        WindowsAndMessaging::{DI_NORMAL, DestroyIcon, DrawIconEx, HICON},
    },
};

struct Bitmap(HBITMAP);
impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.0);
        }
    }
}
struct Icon(HICON);
impl Drop for Icon {
    fn drop(&mut self) {
        unsafe {
            DestroyIcon(self.0);
        }
    }
}
struct MemoryDc(HDC);
impl MemoryDc {
    fn new() -> Result<Self> {
        let dc = unsafe { CreateCompatibleDC(null_mut()) };
        ensure!(!dc.is_null(), "无法创建图片绘图环境");
        Ok(Self(dc))
    }
}
impl Drop for MemoryDc {
    fn drop(&mut self) {
        unsafe {
            DeleteDC(self.0);
        }
    }
}

fn bitmap_info(w: i32, h: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        },
        ..Default::default()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Alpha {
    Premultiplied,
    Legacy,
    Straight,
}

pub(super) fn from_bgra(w: u32, h: u32, mut bgra: Vec<u8>, alpha_mode: Alpha) -> Result<RgbaImage> {
    let empty_alpha = alpha_mode == Alpha::Legacy && bgra.chunks_exact(4).all(|p| p[3] == 0);
    for p in bgra.chunks_exact_mut(4) {
        p.swap(0, 2);
        if empty_alpha {
            p[3] = 255;
        }
        let alpha = u32::from(p[3]);
        if alpha_mode == Alpha::Premultiplied && alpha > 0 && alpha < 255 {
            for c in &mut p[..3] {
                *c = ((u32::from(*c) * 255 + alpha / 2) / alpha).min(255) as u8;
            }
        } else if alpha == 0 {
            p[..3].fill(0);
        }
    }
    RgbaImage::from_raw(w, h, bgra).context("图片尺寸无效")
}

/// Borrowed handle. The clipboard keeps its own HBITMAP; factory images have
/// a separate Bitmap owner. Requesting a negative height gives top-down rows.
pub(super) fn bitmap_pixels(handle: HBITMAP, shell_icon: bool) -> Result<RgbaImage> {
    let mut bm = BITMAP::default();
    let n = unsafe {
        GetObjectW(
            handle,
            size_of::<BITMAP>() as i32,
            (&mut bm as *mut BITMAP).cast(),
        )
    };
    ensure!(n == size_of::<BITMAP>() as i32, "无法读取位图");
    let (w, h) = (bm.bmWidth, bm.bmHeight);
    let max = if shell_icon { 1024 } else { 8192 };
    ensure!(
        (1..=max).contains(&w) && (1..=max).contains(&h) && w * h <= 16_777_216,
        "图片尺寸超出限制"
    );
    let dc = MemoryDc::new()?;
    let mut info = bitmap_info(w, h);
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let rows = unsafe {
        GetDIBits(
            dc.0,
            handle,
            0,
            h as u32,
            pixels.as_mut_ptr().cast(),
            &mut info,
            DIB_RGB_COLORS,
        )
    };
    ensure!(rows == h, "无法读取位图像素");
    if shell_icon {
        ensure!(pixels.chunks_exact(4).any(|p| p[3] != 0), "图标没有透明通道");
    }
    let alpha = if shell_icon {
        Alpha::Premultiplied
    } else {
        Alpha::Legacy
    };
    from_bgra(w as u32, h as u32, pixels, alpha)
}

fn from_factory(path: &Path, size: i32) -> Result<RgbaImage> {
    let factory: shell::IShellItemImageFactory =
        unsafe { shell::SHCreateItemFromParsingName(PCWSTR(wide(path).as_ptr()), None) }?;
    let flags = shell::SIIGBF_ICONONLY | shell::SIIGBF_BIGGERSIZEOK;
    let handle = unsafe { factory.GetImage(SIZE { cx: size, cy: size }, flags) }?;
    let bitmap = Bitmap(handle.0);
    bitmap_pixels(bitmap.0, true)
}

fn raster(icon: HICON, size: i32, background: u8) -> Result<Vec<u8>> {
    let dc = MemoryDc::new()?;
    let info = bitmap_info(size, size);
    let mut bits = null_mut();
    let bitmap = Bitmap(unsafe { CreateDIBSection(dc.0, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0) });
    ensure!(!bitmap.0.is_null() && !bits.is_null(), "无法创建图标缓冲区");
    let bytes = (size * size * 4) as usize;
    unsafe {
        let old = SelectObject(dc.0, bitmap.0);
        ensure!(!old.is_null(), "无法选择图标缓冲区");
        std::ptr::write_bytes(bits.cast::<u8>(), background, bytes);
        let drawn = DrawIconEx(dc.0, 0, 0, icon, size, size, 0, null_mut(), DI_NORMAL);
        GdiFlush();
        SelectObject(dc.0, old);
        ensure!(drawn != 0, "无法绘制文件图标");
        Ok(std::slice::from_raw_parts(bits.cast::<u8>(), bytes).to_vec())
    }
}

fn from_icon(path: &Path, size: i32) -> Result<RgbaImage> {
    let mut info = SHFILEINFOW::default();
    let bytes = size_of::<SHFILEINFOW>() as u32;
    let result = if namespace(path) {
        let id = Pidl::parse(path)?;
        unsafe { SHGetFileInfoW(id.0.cast(), 0, &mut info, bytes, SHGFI_ICON | SHGFI_PIDL) }
    } else {
        let name = wide(path);
        let result =
            unsafe { SHGetFileInfoW(name.as_ptr(), 0, &mut info, bytes, SHGFI_ICON | SHGFI_ADDOVERLAYS) };
        if result == 0 {
            let attr = if path.is_dir() {
                FILE_ATTRIBUTE_DIRECTORY
            } else {
                FILE_ATTRIBUTE_NORMAL
            };
            unsafe {
                SHGetFileInfoW(
                    name.as_ptr(),
                    attr,
                    &mut info,
                    bytes,
                    SHGFI_ICON | SHGFI_USEFILEATTRIBUTES,
                )
            }
        } else {
            result
        }
    };
    ensure!(result != 0 && !info.hIcon.is_null(), "系统没有提供可用图标");
    let handle = Icon(info.hIcon);
    let mut dark = raster(handle.0, size, 0)?;
    let light = raster(handle.0, size, 255)?;
    for (pixel, white) in dark.chunks_exact_mut(4).zip(light.chunks_exact(4)) {
        let difference = (0..3)
            .map(|i| white[i].saturating_sub(pixel[i]) as u16)
            .sum::<u16>();
        pixel[3] = 255 - ((difference + 1) / 3) as u8;
    }
    ensure!(dark.chunks_exact(4).any(|p| p[3] != 0), "图标为空");
    from_bgra(size as u32, size as u32, dark, Alpha::Premultiplied)
}

pub(in crate::desk) fn icon(path: &Path, size: u32) -> Result<String> {
    if !namespace(path) {
        filesystem_path(path)?;
    }
    let _sta = Apartment::enter()?;
    let size = size.clamp(16, 256);
    let raw = from_factory(path, size as i32).or_else(|_| from_icon(path, size as i32))?;
    let ratio = size as f32 / raw.width().max(raw.height()) as f32;
    let w = ((raw.width() as f32 * ratio).round() as u32).clamp(1, size);
    let h = ((raw.height() as f32 * ratio).round() as u32).clamp(1, size);
    let mut out = RgbaImage::new(size, size);
    imageops::replace(
        &mut out,
        &art::resize(&raw, w, h),
        ((size - w) / 2).into(),
        ((size - h) / 2).into(),
    );
    Ok(crate::store::uri(&art::png(&out)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::STANDARD};

    #[test]
    fn shell_bgra_is_unpremultiplied_and_legacy_zero_alpha_is_opaque() {
        let img = from_bgra(2, 1, vec![16, 32, 64, 128, 0, 0, 0, 0], Alpha::Premultiplied).unwrap();
        assert_eq!(img.into_raw(), vec![128, 64, 32, 128, 0, 0, 0, 0]);
        let img = from_bgra(1, 1, vec![5, 20, 40, 0], Alpha::Legacy).unwrap();
        assert_eq!(img.into_raw(), vec![40, 20, 5, 255]);
    }

    #[test]
    fn temp_files_folders_and_shortcuts_produce_transparent_png_icons() {
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile};
        use windows_core::Interface;
        let _sta = Apartment::enter().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("样本 文档.txt");
        std::fs::write(&file, b"fixture").unwrap();
        let shortcut = dir.path().join("样本 快捷方式.lnk");
        unsafe {
            let link: shell::IShellLinkW =
                CoCreateInstance(&shell::ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            link.SetPath(PCWSTR(wide(&file).as_ptr())).unwrap();
            link.cast::<IPersistFile>()
                .unwrap()
                .Save(PCWSTR(wide(&shortcut).as_ptr()), true)
                .unwrap();
        }
        for path in [dir.path(), file.as_path(), shortcut.as_path()] {
            let uri = icon(path, 64).unwrap();
            let bytes = STANDARD
                .decode(uri.strip_prefix("data:image/png;base64,").unwrap())
                .unwrap();
            let pixels = art::decode(&bytes).unwrap();
            assert_eq!(pixels.dimensions(), (64, 64));
            assert!(pixels.pixels().any(|p| p[3] > 0));
            assert!(pixels.pixels().any(|p| p[3] < 255));
        }
    }
}
