//! Native shell bridge. The desktop owns item identity, destination allowlists
//! and the user gesture. This module never accepts a command line or a PIDL
//! supplied by a page.
mod clipboard;
mod files;
mod icons;
mod menu;

pub(super) use clipboard::{Clipboard, clipboard, clipboard_sequence, copy_files, finish_cut};
pub(super) use files::{recycle, transfer};
pub(super) use icons::icon;
pub(super) use menu::{MenuAction, menu};

use std::{
    ffi::{OsStr, OsString},
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Component, Path, PathBuf, Prefix},
    ptr::{null, null_mut},
};

use anyhow::{Context, Result, bail, ensure};
use windows::Win32::{
    Foundation::HWND as Window,
    System::{
        Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
            CoUninitialize, IDataObject,
        },
        Ole::{DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE},
    },
    UI::Shell::{
        self as shell,
        Common::{COMDLG_FILTERSPEC, ITEMIDLIST},
        IFileDialog, IShellItem, IShellItemArray,
    },
};
use windows_core::PCWSTR;
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{
        Shell::{
            SEE_MASK_INVOKEIDLIST, SEE_MASK_NOASYNC, SEE_MASK_UNICODE, SHELLEXECUTEINFOW, ShellExecuteExW,
        },
        WindowsAndMessaging::SW_SHOWNORMAL,
    },
};

const MAX_ITEMS: usize = 512;
fn namespace(path: &Path) -> bool {
    path.to_str()
        .and_then(|name| name.strip_prefix("::"))
        .is_some_and(|s| {
            super::locations::ICONS
                .iter()
                .any(|(id, _)| s.eq_ignore_ascii_case(id))
        })
}

fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}

// This is a lexical check only. The desktop verifies redirected UNC entries
// against the current snapshot before any I/O, including clipboard pastes.
fn filesystem_path(path: &Path) -> Result<()> {
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        bail!("请选择文件或文件夹")
    };
    let valid = match prefix.kind() {
        Prefix::Disk(_) | Prefix::VerbatimDisk(_) => true,
        Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => {
            [server, share].iter().all(|component| {
                let name = component.to_string_lossy();
                !name.is_empty()
                    && !name.ends_with(['.', ' '])
                    && !name.contains(['\0', ':', '?', '*', '"', '<', '>', '|'])
            })
        }
        _ => false,
    };
    ensure!(
        valid && path.is_absolute() && path.file_name().is_some(),
        "请选择文件或文件夹"
    );
    for part in parts {
        match part {
            Component::RootDir => {}
            Component::Normal(name) => {
                let name = name.to_string_lossy();
                ensure!(
                    !name.contains(['\0', ':', '?', '*', '"', '<', '>', '|']) && !name.ends_with(['.', ' ']),
                    "文件名无效"
                );
            }
            _ => bail!("文件路径无效"),
        }
    }
    Ok(())
}

fn selection(paths: &[PathBuf], virtual_ok: bool) -> Result<()> {
    ensure!(
        (1..=MAX_ITEMS).contains(&paths.len()),
        "请选择 1 至 {MAX_ITEMS} 个项目"
    );
    for path in paths {
        if !virtual_ok || !namespace(path) {
            filesystem_path(path)?;
        }
    }
    Ok(())
}

/// A worker can be a fresh thread. Re-entering the UI's OLE STA returns
/// S_FALSE and still requires the matching CoUninitialize.
struct Apartment(std::marker::PhantomData<std::rc::Rc<()>>);
impl Apartment {
    fn enter() -> Result<Self> {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok() }.context("无法初始化 Windows 外壳")?;
        Ok(Self(std::marker::PhantomData))
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

struct Pidl(*mut ITEMIDLIST);
impl Pidl {
    fn parse(path: &Path) -> Result<Self> {
        let mut pidl = null_mut();
        unsafe { shell::SHParseDisplayName(PCWSTR(wide(path).as_ptr()), None, &mut pidl, 0, None) }
            .context("找不到这个项目")?;
        ensure!(!pidl.is_null(), "无法读取这个项目");
        Ok(Self(pidl))
    }
}
impl Drop for Pidl {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0.cast())) }
    }
}

fn item(path: &Path) -> Result<IShellItem> {
    unsafe { shell::SHCreateItemFromParsingName(PCWSTR(wide(path).as_ptr()), None) }
        .context("无法读取文件或文件夹")
}

fn items(paths: &[PathBuf]) -> Result<IShellItemArray> {
    let ids = paths
        .iter()
        .map(|path| Pidl::parse(path))
        .collect::<Result<Vec<_>>>()?;
    let ptrs = ids.iter().map(|p| p.0.cast_const()).collect::<Vec<_>>();
    unsafe { shell::SHCreateShellItemArrayFromIDLists(&ptrs) }.context("无法读取选中的项目")
}

/// Returns None when the picker is canceled.
pub(super) fn layout_path(save: bool) -> Result<Option<PathBuf>> {
    let _sta = Apartment::enter()?;
    let class = if save {
        shell::FileSaveDialog
    } else {
        shell::FileOpenDialog
    };
    unsafe {
        let dialog: IFileDialog =
            CoCreateInstance(&class, None, CLSCTX_INPROC_SERVER).context("无法打开文件选择框")?;
        let (label, pattern) = (wide("桌面布局 (*.json)"), wide("*.json"));
        dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
            pszName: PCWSTR(label.as_ptr()),
            pszSpec: PCWSTR(pattern.as_ptr()),
        }])?;
        dialog.SetDefaultExtension(PCWSTR(wide("json").as_ptr()))?;
        dialog.SetTitle(PCWSTR(
            wide(if save {
                "导出桌面布局"
            } else {
                "导入桌面布局"
            })
            .as_ptr(),
        ))?;
        if save {
            dialog.SetFileName(PCWSTR(wide("LitePet 桌面布局").as_ptr()))?;
        }
        if let Err(e) = dialog.Show(None) {
            // HRESULT_FROM_WIN32(ERROR_CANCELLED)
            return if e.code().0 as u32 == 0x8007_04c7 {
                Ok(None)
            } else {
                Err(e).context("无法打开文件选择框")
            };
        }
        let raw = dialog
            .GetResult()?
            .GetDisplayName(shell::SIGDN_FILESYSPATH)
            .context("请选择本机文件")?;
        let path = PathBuf::from(OsString::from_wide(raw.as_wide()));
        CoTaskMemFree(Some(raw.0.cast()));
        Ok(Some(path))
    }
}

fn execute(owner: HWND, path: &Path, properties: bool) -> Result<()> {
    let pidl = if properties || namespace(path) {
        Some(Pidl::parse(path)?)
    } else {
        None
    };
    let file = wide(path);
    let directory = path.parent().filter(|p| !p.as_os_str().is_empty()).map(wide);
    let verb = wide("properties");
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        hwnd: owner,
        nShow: SW_SHOWNORMAL,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_UNICODE | if pidl.is_some() { SEE_MASK_INVOKEIDLIST } else { 0 },
        lpVerb: if properties { verb.as_ptr() } else { null() },
        lpFile: if pidl.is_some() { null() } else { file.as_ptr() },
        lpIDList: pidl.as_ref().map_or(null_mut(), |p| p.0.cast()),
        lpDirectory: directory.as_ref().map_or(null(), |p| p.as_ptr()),
        ..Default::default()
    };
    ensure!(
        unsafe { ShellExecuteExW(&mut info) } != 0,
        "无法打开该项目，请检查文件关联和访问权限"
    );
    Ok(())
}

pub(super) fn settings(owner: HWND, page: &str) -> Result<()> {
    let target = match page {
        "display" => "ms-settings:display",
        "personalization-background" => "ms-settings:personalization-background",
        _ => bail!("不支持的设置页面"),
    };
    let _sta = Apartment::enter()?;
    execute(owner, Path::new(target), false)
}

pub(super) fn verb(owner: HWND, paths: &[PathBuf], verb: &str) -> Result<()> {
    selection(paths, matches!(verb, "open" | "properties"))?;
    let _sta = Apartment::enter()?;
    match verb {
        "open" => {
            ensure!(paths.len() <= 12, "一次最多打开 12 个项目");
            for path in paths {
                execute(owner, path, false)?;
            }
            Ok(())
        }
        "properties" if paths.len() == 1 => execute(owner, &paths[0], true),
        "properties" => {
            let data = clipboard::data_object(paths)?;
            unsafe { shell::SHMultiFileProperties(&data, 0) }.context("无法显示所选项目的属性")
        }
        _ => bail!("不支持的文件操作"),
    }
}

pub(super) fn drag(owner: HWND, paths: &[PathBuf]) -> Result<()> {
    selection(paths, false)?;
    let _sta = Apartment::enter()?;
    let data = clipboard::data_object(paths)?;
    unsafe {
        shell::SHDoDragDrop(
            Some(Window(owner)),
            &data,
            None,
            DROPEFFECT_COPY | DROPEFFECT_LINK | DROPEFFECT_MOVE,
        )
    }
    .context("无法拖出所选的文件")?;
    Ok(())
}
