//! Files and folders show the full Windows menu, so archivers and other
//! installed tools work as they do in Explorer. Delete, rename and the clipboard
//! verbs still return to the desktop, which owns their checks. System icons keep
//! a small closed menu: "empty bin" and similar verbs are never forwarded.
use super::*;
use std::cell::RefCell;
use windows::Win32::Foundation::{LPARAM, LRESULT, POINT as Point, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::HMENU as ShellMenu;
use windows_core::{Interface, PCSTR, PSTR};
use windows_sys::Win32::{Foundation::POINT, UI::WindowsAndMessaging::*};

#[derive(Debug, PartialEq, Eq)]
pub(in crate::desk) enum MenuAction {
    None,
    Rename,
    Delete,
    Paste,
    Verb(&'static str),
}

struct Popup(HMENU);
impl Popup {
    fn new() -> Result<Self> {
        let menu = unsafe { CreatePopupMenu() };
        ensure!(!menu.is_null(), "无法创建文件菜单");
        Ok(Self(menu))
    }
    fn append(&self, id: usize, label: &str) -> Result<()> {
        let style = if id == 0 { MF_SEPARATOR } else { MF_STRING };
        ensure!(
            unsafe { AppendMenuW(self.0, style, id, wide(label).as_ptr()) } != 0,
            "无法添加菜单项"
        );
        Ok(())
    }
}
impl Drop for Popup {
    fn drop(&mut self) {
        unsafe {
            DestroyMenu(self.0);
        }
    }
}

// A wallpaper is usually a non-activating child of WorkerW. A transient
// top-level menu owner lets Windows dismiss the menu on an outside click.
struct Host(HWND);
impl Host {
    fn new() -> Result<Self> {
        let host = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                wide("STATIC").as_ptr(),
                null(),
                WS_POPUP,
                -32000,
                -32000,
                1,
                1,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            )
        };
        ensure!(!host.is_null(), "无法打开文件菜单");
        Ok(Self(host))
    }

    fn track(&self, popup: &Popup, point: POINT) -> usize {
        unsafe {
            SetForegroundWindow(self.0);
            TrackPopupMenuEx(
                popup.0,
                TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
                point.x,
                point.y,
                self.0,
                null(),
            ) as usize
        }
    }
}
impl Drop for Host {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}

const OPEN: usize = 1;
const CUT: usize = 2;
const COPY: usize = 3;
const RENAME: usize = 4;
const RECYCLE: usize = 5;
const PROPERTIES: usize = 6;
const PASTE: usize = 7;

thread_local! {
    static OPENED: RefCell<Option<shell::IContextMenu>> = const { RefCell::new(None) };
}

// "Open with", "Send to" and owner-drawn items are filled in only when their
// menu asks for them, so those messages have to reach the shell.
unsafe extern "system" fn relay(host: HWND, message: u32, w: usize, l: isize) -> isize {
    if matches!(
        message,
        WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR
    ) && let Some(menu) = OPENED.with_borrow(Clone::clone)
    {
        if let Ok(menu) = menu.cast::<shell::IContextMenu3>() {
            let mut result = LRESULT(0);
            if unsafe { menu.HandleMenuMsg2(message, WPARAM(w), LPARAM(l), Some(&mut result)) }.is_ok() {
                return result.0;
            }
        } else if let Ok(menu) = menu.cast::<shell::IContextMenu2>()
            && message != WM_MENUCHAR
            && unsafe { menu.HandleMenuMsg(message, WPARAM(w), LPARAM(l)) }.is_ok()
        {
            return 0;
        }
    }
    unsafe { DefWindowProcW(host, message, w, l) }
}

/// The menu Explorer would show for the same files, with its handlers loaded.
struct Full {
    context: shell::IContextMenu,
    popup: Popup,
}
impl Full {
    fn load(paths: &[PathBuf], flags: u32) -> Result<Self> {
        let selection = items(paths)?;
        let context: shell::IContextMenu =
            unsafe { selection.BindToHandler(None, &shell::BHID_SFUIObject) }?;
        let popup = Popup::new()?;
        unsafe {
            context
                .QueryContextMenu(ShellMenu(popup.0), 0, 1, 0x7fff, shell::CMF_CANRENAME | flags)
                .ok()?;
        }
        ensure!(
            unsafe { GetMenuItemCount(popup.0) } > 0,
            "没有可用的文件菜单"
        );
        Ok(Self { context, popup })
    }

    fn verb(&self, id: usize) -> Option<String> {
        let mut command = [0u16; 96];
        unsafe {
            self.context.GetCommandString(
                id.checked_sub(1)?,
                shell::GCS_VERBW,
                None,
                PSTR(command.as_mut_ptr().cast()),
                command.len() as u32,
            )
        }
        .ok()?;
        let end = command.iter().position(|v| *v == 0).unwrap_or(command.len());
        Some(String::from_utf16_lossy(&command[..end]).to_ascii_lowercase())
    }

    fn track(&self, host: &Host, point: POINT) -> usize {
        OPENED.set(Some(self.context.clone()));
        unsafe { SetWindowLongPtrW(host.0, GWLP_WNDPROC, relay as *const () as isize) };
        let selected = host.track(&self.popup, point);
        OPENED.set(None);
        selected
    }

    fn invoke(&self, owner: HWND, id: usize, paths: &[PathBuf], point: POINT) -> Result<()> {
        let folder = paths[0].parent().context("无法确定文件的目录")?;
        let (folder, narrow) = (wide(folder), id - 1);
        let info = shell::CMINVOKECOMMANDINFOEX {
            cbSize: size_of::<shell::CMINVOKECOMMANDINFOEX>() as u32,
            fMask: SEE_MASK_UNICODE | shell::CMIC_MASK_PTINVOKE,
            hwnd: Window(owner.cast()),
            // MAKEINTRESOURCE: a menu offset in place of a string.
            lpVerb: PCSTR(narrow as *const u8),
            lpVerbW: PCWSTR(narrow as *const u16),
            lpDirectoryW: PCWSTR(folder.as_ptr()),
            nShow: SW_SHOWNORMAL,
            ptInvoke: Point {
                x: point.x,
                y: point.y,
            },
            ..Default::default()
        };
        match unsafe { self.context.InvokeCommand((&raw const info).cast()) } {
            // HRESULT_FROM_WIN32(ERROR_CANCELLED)
            Err(e) if e.code().0 as u32 != 0x8007_04c7 => Err(e).context("这个菜单命令没有执行成功"),
            _ => Ok(()),
        }
    }
}

fn known(verb: &str) -> Option<usize> {
    match verb {
        "open" => Some(OPEN),
        "cut" => Some(CUT),
        "copy" => Some(COPY),
        "paste" => Some(PASTE),
        "rename" => Some(RENAME),
        "properties" => Some(PROPERTIES),
        _ => None,
    }
}

// Preserve Explorer's localized labels when available. The menu holds
// application IDs only; a shell extension cannot install an executable item.
fn labels(paths: &[PathBuf]) -> Result<Vec<(usize, String)>> {
    let selection = items(paths)?;
    let context: shell::IContextMenu = unsafe { selection.BindToHandler(None, &shell::BHID_SFUIObject) }?;
    let native = Popup::new()?;
    unsafe {
        context
            .QueryContextMenu(ShellMenu(native.0), 0, 1, 0x7fff, shell::CMF_CANRENAME)
            .ok()?;
    }
    let mut labels = Vec::new();
    let count = unsafe { GetMenuItemCount(native.0) };
    for pos in 0..count.clamp(0, 256) {
        let id = unsafe { GetMenuItemID(native.0, pos) };
        if !(1..=0x7fff).contains(&id) {
            continue;
        }
        let mut command = [0u16; 96];
        if unsafe {
            context.GetCommandString(
                (id - 1) as usize,
                shell::GCS_VERBW,
                None,
                PSTR(command.as_mut_ptr().cast()),
                command.len() as u32,
            )
        }
        .is_err()
        {
            continue;
        }
        let end = command.iter().position(|v| *v == 0).unwrap_or(command.len());
        let Some(key) = known(&String::from_utf16_lossy(&command[..end]).to_ascii_lowercase()) else {
            continue;
        };
        let mut text = [0u16; 128];
        let n = unsafe {
            GetMenuStringW(
                native.0,
                pos as u32,
                text.as_mut_ptr(),
                text.len() as i32,
                MF_BYPOSITION,
            )
        };
        if n > 0 {
            labels.push((key, String::from_utf16_lossy(&text[..n as usize])))
        }
    }
    Ok(labels)
}

fn choices(paths: &[PathBuf], localized: &[(usize, String)]) -> Result<Popup> {
    let native = Popup::new()?;
    let has_virtual = paths.iter().any(|p| namespace(p));
    let add = |id, default: &str| {
        let label = localized
            .iter()
            .find(|(key, _)| *key == id)
            .map_or(default, |(_, text)| text.as_str());
        native.append(id, label)
    };
    if paths.len() <= 12 {
        add(OPEN, "打开(&O)")?;
        native.append(0, "")?;
    }
    if !has_virtual {
        add(CUT, "剪切(&T)")?;
        add(COPY, "复制(&C)")?;
        if let [path] = paths
            && crate::desk::files::external(path).unwrap_or(false)
        {
            add(PASTE, "粘贴(&P)")?;
        }
        native.append(0, "")?;
        if paths.len() == 1 {
            add(RENAME, "重命名(&M)")?;
        }
        native.append(RECYCLE, "移到回收站(&D)")?;
        native.append(0, "")?;
    }
    add(PROPERTIES, "属性(&R)")?;
    Ok(native)
}

/// `verify` runs after the choice: files can change while the menu is open.
pub(in crate::desk) fn menu(
    owner: HWND,
    paths: &[PathBuf],
    verify: impl FnOnce() -> Result<()>,
) -> Result<MenuAction> {
    selection(paths, true)?;
    let _sta = Apartment::enter()?;
    let mut point = POINT::default();
    ensure!(unsafe { GetCursorPos(&mut point) } != 0, "无法读取菜单位置");
    let shift = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyState(0x10) } < 0;
    let flags = if shift { shell::CMF_EXTENDEDVERBS } else { 0 };
    if !paths.iter().any(|p| namespace(p))
        && let Ok(full) = Full::load(paths, flags)
    {
        let id = full.track(&Host::new()?, point);
        if id == 0 {
            return Ok(MenuAction::None);
        }
        let verb = full.verb(id).unwrap_or_default();
        if verb == "delete" {
            return Ok(MenuAction::Delete);
        }
        if let Some(own) = known(&verb) {
            return Ok(selected_action(own, paths));
        }
        verify()?;
        full.invoke(owner, id, paths, point)?;
        return Ok(MenuAction::None);
    }
    let selected = {
        let localized = if paths.len() == 1 {
            labels(paths).unwrap_or_default()
        } else {
            Vec::new()
        };
        let popup = choices(paths, &localized)?;
        Host::new()?.track(&popup, point)
    };
    Ok(selected_action(selected, paths))
}

fn selected_action(selected: usize, paths: &[PathBuf]) -> MenuAction {
    let files_only = !paths.iter().any(|p| namespace(p));
    match selected {
        OPEN if paths.len() <= 12 => MenuAction::Verb("open"),
        COPY if files_only => MenuAction::Verb("copy"),
        CUT if files_only => MenuAction::Verb("cut"),
        PROPERTIES => MenuAction::Verb("properties"),
        PASTE if files_only && paths.len() == 1 => MenuAction::Paste,
        RENAME if paths.len() == 1 && files_only => MenuAction::Rename,
        RECYCLE if files_only => MenuAction::Delete,
        _ => MenuAction::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_destructive_or_extension_verbs_are_forwarded() {
        for name in [
            "delete",
            "empty",
            "deletepermanently",
            "runas",
            "powershell",
            "unknown",
        ] {
            assert_eq!(known(name), None);
        }
        assert_eq!(known("rename"), Some(RENAME));
        let file = [PathBuf::from(r"C:\样本.txt")];
        let virtual_item = [PathBuf::from("::{645FF040-5081-101B-9F08-00AA002F954E}")];
        assert_eq!(selected_action(OPEN, &file), MenuAction::Verb("open"));
        assert_eq!(selected_action(RENAME, &file), MenuAction::Rename);
        assert_eq!(selected_action(RECYCLE, &file), MenuAction::Delete);
        for id in [CUT, COPY, PASTE, RENAME, RECYCLE, usize::MAX] {
            assert_eq!(selected_action(id, &virtual_item), MenuAction::None);
        }
    }

    #[test]
    fn the_full_menu_runs_shell_commands_and_reports_our_own_verbs() {
        let _sta = Apartment::enter().unwrap();
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("菜单.txt");
        std::fs::write(&file, b"fixture").unwrap();
        let paths = [file];
        let full = Full::load(&paths, 0).unwrap();
        let count = unsafe { GetMenuItemCount(full.popup.0) };
        let find = |verb: &str| {
            (0..count)
                .map(|i| unsafe { GetMenuItemID(full.popup.0, i) } as usize)
                .find(|&id| (1..=0x7fff).contains(&id) && full.verb(id).as_deref() == Some(verb))
        };
        for verb in ["copy", "delete", "rename", "properties"] {
            assert!(find(verb).is_some(), "{verb}");
        }
        // "Open with" and "Send to" stay empty until the relay passes the request on.
        OPENED.set(Some(full.context.clone()));
        let filled = (0..count).any(|i| unsafe {
            let sub = GetSubMenu(full.popup.0, i);
            if sub.is_null() {
                return false;
            }
            let before = GetMenuItemCount(sub);
            relay(null_mut(), WM_INITMENUPOPUP, sub as usize, i as isize);
            GetMenuItemCount(sub) > before
        });
        OPENED.set(None);
        assert!(filled);
        let link = find("link").unwrap();
        full.invoke(null_mut(), link, &paths, POINT::default()).unwrap();
        assert!(
            std::fs::read_dir(root.path())
                .unwrap()
                .any(|e| e.unwrap().path().extension().is_some_and(|x| x == "lnk"))
        );
    }

    #[test]
    fn only_one_real_directory_can_offer_paste() {
        let _sta = Apartment::enter().unwrap();
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("单个.txt");
        std::fs::write(&file, b"fixture").unwrap();
        let folder = root.path().to_owned();
        let can_paste = |paths: &[PathBuf]| {
            let menu = choices(paths, &[]).unwrap();
            let count = unsafe { GetMenuItemCount(menu.0) };
            (0..count).any(|i| unsafe { GetMenuItemID(menu.0, i) } == PASTE as u32)
        };
        assert!(can_paste(std::slice::from_ref(&folder)));
        assert!(!can_paste(std::slice::from_ref(&file)));
        assert!(!can_paste(&[file, folder]));
    }
}
