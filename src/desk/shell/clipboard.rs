//! Clipboard reads borrow Windows-owned handles. Clipboard writes build a
//! complete data object before replacing the owner's existing clipboard.
use super::*;
use litepet_core::art;
use sha2::{Digest, Sha256};
use std::cell::Cell;
use uuid::Uuid;
use windows::Win32::{
    Foundation::HGLOBAL as GlobalHandle,
    System::{
        Com::{DVASPECT_CONTENT, FORMATETC, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL},
        Ole::{OleFlushClipboard, OleSetClipboard},
    },
};
use windows_sys::Win32::{
    Foundation::{GlobalFree, HGLOBAL},
    System::{
        DataExchange::*,
        Memory::*,
        Ole::{CF_BITMAP, CF_DIB, CF_DIBV5, CF_HDROP},
    },
    UI::Shell::{CFSTR_PREFERREDDROPEFFECT, DROPFILES, DragQueryFileW},
};

pub(in crate::desk) enum Clipboard {
    Files {
        paths: Vec<PathBuf>,
        cut: bool,
        sequence: u32,
        owned: bool,
    },
    Image(Vec<u8>),
    Empty,
}

struct Open;
impl Open {
    fn acquire(owner: HWND) -> Result<Self> {
        ensure!(unsafe { OpenClipboard(owner) } != 0, "剪贴板正忙，请稍后再试");
        Ok(Self)
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
        }
    }
}

struct Global(HGLOBAL);
impl Drop for Global {
    fn drop(&mut self) {
        unsafe {
            GlobalFree(self.0);
        }
    }
}

struct Lock(HGLOBAL);
impl Drop for Lock {
    fn drop(&mut self) {
        unsafe {
            GlobalUnlock(self.0);
        }
    }
}

fn supply(data: &IDataObject, format: u32, bytes: &[u8]) -> Result<()> {
    ensure!(format != 0 && format <= u16::MAX.into(), "未能注册剪贴板格式");
    let block = Global(unsafe { GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes.len()) });
    ensure!(!block.0.is_null(), "无法分配剪贴板空间");
    unsafe {
        let ptr = GlobalLock(block.0);
        ensure!(!ptr.is_null(), "无法写入剪贴板数据");
        let lock = Lock(block.0);
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr.cast::<u8>(), bytes.len());
        drop(lock);
        let fmt = FORMATETC {
            cfFormat: format as u16,
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
            ..Default::default()
        };
        let medium = STGMEDIUM {
            tymed: fmt.tymed,
            u: STGMEDIUM_0 {
                hGlobal: GlobalHandle(block.0),
            },
            ..Default::default()
        };
        data.SetData(&fmt, &medium, true).context("无法生成文件列表")?;
        // SetData(fRelease=true) owns the HGLOBAL only after success.
        std::mem::forget(block);
    }
    Ok(())
}

fn drop_bytes(paths: &[PathBuf]) -> Result<Vec<u8>> {
    selection(paths, false)?;
    let header = size_of::<DROPFILES>();
    let mut bytes = vec![0; header];
    bytes[..4].copy_from_slice(&(header as u32).to_le_bytes());
    bytes[header - 4..].copy_from_slice(&1u32.to_le_bytes());
    for path in paths {
        let path = wide(path);
        ensure!(
            path.len() <= 32768 && bytes.len() + 2 * path.len() <= 4 * 1024 * 1024,
            "文件列表过长"
        );
        bytes.extend(path.into_iter().flat_map(u16::to_le_bytes));
    }
    bytes.extend([0, 0]);
    Ok(bytes)
}

fn drop_object(paths: &[PathBuf]) -> Result<IDataObject> {
    let bytes = drop_bytes(paths)?;
    let data: IDataObject =
        unsafe { shell::SHCreateDataObject(None, None, None) }.context("无法创建文件拖放对象")?;
    supply(&data, CF_HDROP.into(), &bytes)?;
    Ok(data)
}

pub(super) fn data_object(paths: &[PathBuf]) -> Result<IDataObject> {
    // Shell ID arrays are flat only when every item belongs to the same
    // folder. A selection spanning the public and personal desktops uses HDROP.
    if paths.iter().all(|p| p.parent() == paths[0].parent())
        && let Ok(items) = items(paths)
        && let Ok(data) = unsafe { items.BindToHandler(None, &shell::BHID_DataObject) }
    {
        return Ok(data);
    }
    drop_object(paths)
}

fn preferred() -> u32 {
    unsafe { RegisterClipboardFormatW(CFSTR_PREFERREDDROPEFFECT) }
}

// The OLE clipboard can be replaced while OleFlushClipboard is rendering
// data. A sequence number sampled after that call is not proof of ownership.
// Retain only a random tag and a fingerprint of the exact ordered file list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Claim {
    tag: [u8; 16],
    files: [u8; 32],
    cut: bool,
}

impl Claim {
    fn new(tag: [u8; 16], paths: &[PathBuf], cut: bool) -> Self {
        let mut hash = Sha256::new();
        for path in paths {
            hash.update(path.as_os_str().as_encoded_bytes());
            hash.update([0]);
        }
        Self {
            tag,
            files: hash.finalize().into(),
            cut,
        }
    }
}

#[derive(Clone, Copy)]
struct Receipt {
    sequence: u32,
    claim: Claim,
}
impl Receipt {
    fn matches(self, sequence: u32, claim: Option<Claim>) -> bool {
        sequence != 0 && sequence == self.sequence && claim == Some(self.claim)
    }
}

thread_local! {
    static LAST_COPY:Cell<Option<Receipt>>=const{Cell::new(None)};
}

fn tag_format() -> Result<u32> {
    let format = unsafe { RegisterClipboardFormatW(wide("LitePet.Desktop.Files.1").as_ptr()) };
    ensure!(format != 0, "无法标记剪贴板中的文件");
    Ok(format)
}

struct FileList {
    paths: Vec<PathBuf>,
    cut: bool,
    sequence: u32,
    claim: Option<Claim>,
}

impl Open {
    fn files(&self) -> Result<FileList> {
        let paths = drop_list(unsafe { GetClipboardData(CF_HDROP.into()) })?;
        let cut = is_cut();
        let format = tag_format()?;
        let claim = if unsafe { IsClipboardFormatAvailable(format) } != 0 {
            let data = read_block(format, 128).context("剪贴板文件标记无效")?;
            let tag = data.get(..16).context("剪贴板文件标记不完整")?.try_into()?;
            Some(Claim::new(tag, &paths, cut))
        } else {
            None
        };
        Ok(FileList {
            paths,
            cut,
            sequence: clipboard_sequence(),
            claim,
        })
    }
}

pub(in crate::desk) fn copy_files(owner: HWND, paths: &[PathBuf], cut: bool) -> Result<u32> {
    let _sta = Apartment::enter()?;
    let data = drop_object(paths)?;
    let effect = if cut { DROPEFFECT_MOVE } else { DROPEFFECT_COPY };
    let claim = Claim::new(*Uuid::new_v4().as_bytes(), paths, cut);
    supply(&data, preferred(), &effect.0.to_le_bytes())?;
    supply(&data, tag_format()?, &claim.tag)?;
    unsafe {
        OleSetClipboard(&data).context("剪贴板正忙，请稍后再试")?;
        LAST_COPY.set(None);
        OleFlushClipboard().context("无法保存剪贴板中的文件列表")?;
    }
    let guard = Open::acquire(owner)?;
    let current = guard.files()?;
    ensure!(
        current.sequence != 0 && current.claim == Some(claim),
        "剪贴板已变化，请重新复制或剪切"
    );
    LAST_COPY.set(Some(Receipt {
        sequence: current.sequence,
        claim,
    }));
    Ok(current.sequence)
}

fn with_block<T>(handle: HGLOBAL, limit: usize, f: impl FnOnce(&[u8]) -> T) -> Option<T> {
    unsafe {
        if handle.is_null() {
            return None;
        }
        let size = GlobalSize(handle);
        if size == 0 || size > limit {
            return None;
        }
        let ptr = GlobalLock(handle);
        if ptr.is_null() {
            return None;
        }
        let _lock = Lock(handle);
        Some(f(std::slice::from_raw_parts(ptr.cast::<u8>(), size)))
    }
}

fn read_block(format: u32, limit: usize) -> Option<Vec<u8>> {
    if format == 0 {
        return None;
    }
    with_block(unsafe { GetClipboardData(format) }, limit, <[u8]>::to_vec)
}

// DragQueryFileW handles legacy ANSI lists too. Check the offset, alignment
// and final double NUL before handing the buffer to the Shell parser.
fn valid_drop_buffer(bytes: &[u8]) -> bool {
    let header = size_of::<DROPFILES>();
    if bytes.len() < header {
        return false;
    }
    let offset = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
    if offset < header || offset >= bytes.len() {
        return false;
    }
    let data = &bytes[offset..];
    if bytes[header - 4..header] == [0; 4] {
        return data[0] != 0 && data.windows(2).any(|w| w == [0, 0]);
    }
    offset.is_multiple_of(2)
        && data.len() >= 6
        && data[..2] != [0, 0]
        && data.windows(4).step_by(2).any(|w| w == [0; 4])
}

fn drop_list(handle: HGLOBAL) -> Result<Vec<PathBuf>> {
    ensure!(
        with_block(handle, 4 * 1024 * 1024 + 4096, valid_drop_buffer) == Some(true),
        "剪贴板文件列表无效"
    );
    let n = unsafe { DragQueryFileW(handle, u32::MAX, null_mut(), 0) };
    ensure!(
        (1..=MAX_ITEMS as u32).contains(&n),
        "一次最多粘贴 {MAX_ITEMS} 个文件"
    );
    let mut list = Vec::with_capacity(n as usize);
    for i in 0..n {
        let size = unsafe { DragQueryFileW(handle, i, null_mut(), 0) };
        ensure!((1..=32767).contains(&size), "剪贴板文件路径无效");
        let mut path = vec![0u16; size as usize + 1];
        let copied = unsafe { DragQueryFileW(handle, i, path.as_mut_ptr(), size + 1) };
        ensure!(copied == size, "剪贴板文件列表不完整");
        list.push(PathBuf::from(OsString::from_wide(&path[..size as usize])));
    }
    selection(&list, false)?;
    Ok(list)
}

fn is_cut() -> bool {
    read_block(preferred(), 128)
        .is_some_and(|b| b.get(..4) == Some(DROPEFFECT_MOVE.0.to_le_bytes().as_slice()))
}

pub(in crate::desk) fn clipboard_sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

pub(in crate::desk) fn finish_cut(owner: HWND, sequence: u32) -> bool {
    let Some(own) = LAST_COPY
        .get()
        .filter(|r| r.claim.cut && r.sequence == sequence && sequence != 0)
    else {
        return false;
    };
    let Ok(guard) = Open::acquire(owner) else {
        return false;
    };
    if clipboard_sequence() != sequence {
        return false;
    }
    let Ok(current) = guard.files() else { return false };
    // Reading a delayed format can advance the sequence. Keep the clipboard
    // locked through this second comparison and the actual clear.
    if !own.matches(current.sequence, current.claim) || unsafe { EmptyClipboard() } == 0 {
        return false;
    }
    LAST_COPY.set(None);
    true
}

// CF_DIB/CF_DIBV5 are packed DIBs without a file header. Accept uncompressed
// true-colour rows and standard Windows colour masks. Other formats can be
// converted by Windows to CF_BITMAP while the clipboard is still locked.
fn dib_pixels(bytes: &[u8]) -> Option<image::RgbaImage> {
    let long = |n| Some(u32::from_le_bytes(bytes.get(n..n + 4)?.try_into().ok()?));
    let header = long(0)? as usize;
    if !matches!(header, 40 | 52 | 56 | 108 | 124) || bytes.len() < header {
        return None;
    }
    let w = long(4)?;
    let raw_h = long(8)? as i32;
    let h = raw_h.unsigned_abs();
    if !(1..=8192).contains(&w) || !(1..=8192).contains(&h) || w * h > 16_777_216 {
        return None;
    }
    if bytes[12..14] != [1, 0] || bytes[15] != 0 || !matches!(bytes[14], 24 | 32) {
        return None;
    }
    let channels = usize::from(bytes[14] / 8);
    let compression = long(16)?;
    if !matches!(compression, 0 | 3) {
        return None;
    }
    if compression == 3
        && (channels != 4 || long(40)? != 0xff0000 || long(44)? != 0xff00 || long(48)? != 0xff)
    {
        return None;
    }
    if header == 124 && long(116)? != 0 {
        return None;
    }
    let masks = if compression == 3 && header == 40 { 12 } else { 0 };
    let offset = header + masks + long(32)? as usize * 4;
    let stride = (w as usize * channels + 3) & !3;
    let rows = bytes.get(offset..offset + stride * h as usize)?;
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h as usize {
        let index = if raw_h < 0 { y } else { h as usize - y - 1 };
        let start = index * stride;
        for px in rows[start..start + w as usize * channels].chunks_exact(channels) {
            pixels.extend([px[0], px[1], px[2], px.get(3).copied().unwrap_or(255)]);
        }
    }
    let alpha = if header >= 56 && channels == 4 && long(52)? == 0xff000000 {
        icons::Alpha::Straight
    } else {
        icons::Alpha::Legacy
    };
    icons::from_bgra(w, h, pixels, alpha).ok()
}

pub(in crate::desk) fn clipboard(owner: HWND) -> Result<Clipboard> {
    let lock = Open::acquire(owner)?;
    if unsafe { IsClipboardFormatAvailable(CF_HDROP.into()) } != 0 {
        let list = lock.files()?;
        if list.claim.is_some() {
            ensure!(
                LAST_COPY
                    .get()
                    .is_some_and(|r| r.matches(list.sequence, list.claim)),
                "此文件列表已过期，请重新复制或剪切"
            );
        }
        return Ok(Clipboard::Files {
            paths: list.paths,
            cut: list.cut,
            sequence: list.sequence,
            owned: list.claim.is_some(),
        });
    }
    let png_format = unsafe { RegisterClipboardFormatW(wide("PNG").as_ptr()) };
    let png = read_block(png_format, art::MAX_FILE);
    let pixels = if let Some(image) = png
        .filter(|p| p.starts_with(b"\x89PNG\r\n\x1a\n"))
        .and_then(|b| art::decode(&b).ok())
    {
        image
    } else if let Some(image) = [CF_DIBV5, CF_DIB]
        .into_iter()
        .find_map(|format| read_block(format.into(), 65 * 1024 * 1024).and_then(|b| dib_pixels(&b)))
    {
        image
    } else {
        let bitmap = unsafe { GetClipboardData(CF_BITMAP.into()) };
        if bitmap.is_null() {
            return Ok(Clipboard::Empty);
        }
        icons::bitmap_pixels(bitmap, false)?
    };
    drop(lock);
    let bytes = art::png(&pixels)?;
    Ok(Clipboard::Image(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_requires_the_original_sequence_tag_paths_and_effect() {
        let folder = tempfile::tempdir().unwrap();
        let a = folder.path().join("甲.txt");
        let b = folder.path().join("乙.txt");
        let paths = [a.clone(), b.clone()];
        let claim = Claim::new([7; 16], &paths, true);
        let cut = Receipt { sequence: 45, claim };
        assert!(cut.matches(45, Some(claim)));
        assert!(!cut.matches(0, Some(claim)));
        assert!(!cut.matches(46, Some(claim)));
        assert!(!cut.matches(45, None));
        assert!(!cut.matches(45, Some(Claim::new([9; 16], &paths, true))));
        assert!(!cut.matches(45, Some(Claim::new([7; 16], &paths, false))));
        assert!(!cut.matches(45, Some(Claim::new([7; 16], &[b, a], true))));
    }

    fn hdrop(data: &IDataObject) -> Vec<PathBuf> {
        let format = FORMATETC {
            cfFormat: CF_HDROP,
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
            ..Default::default()
        };
        let mut value = unsafe { data.GetData(&format) }.unwrap();
        let decoded = drop_list(unsafe { value.u.hGlobal.0 });
        unsafe {
            windows::Win32::System::Ole::ReleaseStgMedium(&mut value);
        }
        decoded.unwrap()
    }

    #[test]
    fn file_data_roundtrips_through_ole_without_using_the_clipboard() {
        let _apartment = Apartment::enter().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let paths = [dir.path().join("一 个.txt"), dir.path().join("阿禾 2.txt")];
        for path in &paths {
            std::fs::write(path, b"demo").unwrap();
        }
        assert_eq!(hdrop(&drop_object(&paths).unwrap()), paths);
        assert_eq!(hdrop(&data_object(&paths).unwrap()), paths);
    }

    #[test]
    fn truncated_or_misaligned_drop_buffers_are_not_parsed() {
        let mut bytes = drop_bytes(&[PathBuf::from(r"C:\样本.txt")]).unwrap();
        assert!(valid_drop_buffer(&bytes));
        bytes.pop();
        assert!(!valid_drop_buffer(&bytes));
        bytes.push(0);
        bytes[0] += 1;
        assert!(!valid_drop_buffer(&bytes));
        bytes[..4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(!valid_drop_buffer(&bytes));
        assert!(!valid_drop_buffer(&[]));
    }

    #[test]
    fn explicit_dib_alpha_preserves_fully_transparent_images() {
        let mut fixture = vec![0; 124];
        fixture[0] = 124;
        fixture[4] = 1;
        fixture[8] = 1;
        fixture[12] = 1;
        fixture[14] = 32;
        fixture[16] = 3;
        for (offset, mask) in [(40, 0xff0000u32), (44, 0xff00), (48, 0xff), (52, 0xff000000)] {
            fixture[offset..offset + 4].copy_from_slice(&mask.to_le_bytes());
        }
        fixture.extend([5, 15, 25, 0]);
        assert_eq!(dib_pixels(&fixture).unwrap().get_pixel(0, 0).0, [0; 4]);
        fixture[127] = 127;
        assert_eq!(dib_pixels(&fixture).unwrap().get_pixel(0, 0).0, [25, 15, 5, 127]);
    }

    #[test]
    fn clipboard_rows_respect_orientation_padding_and_reject_truncation() {
        let mut fixture = vec![0u8; 40];
        fixture[0] = 40;
        fixture[4] = 1;
        fixture[8] = 2;
        fixture[12] = 1;
        fixture[14] = 24;
        fixture.extend([255, 0, 0, 0, 0, 0, 255, 0]);
        let image = dib_pixels(&fixture).unwrap();
        assert_eq!(image.get_pixel(0, 0).0, [255, 0, 0, 255]);
        fixture[8..12].copy_from_slice(&(-2i32).to_le_bytes());
        assert_eq!(dib_pixels(&fixture).unwrap().get_pixel(0, 0).0, [0, 0, 255, 255]);
        fixture.pop();
        assert!(dib_pixels(&fixture).is_none());
        fixture[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(dib_pixels(&fixture).is_none());
    }
}
