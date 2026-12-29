//! Manual launches, explicit page shortcuts and Windows sign-in use the same
//! instance, but a sign-in launch must never bring a running panel forward.
use anyhow::{Context, Result, bail, ensure};
use std::{
    ffi::OsString,
    fs,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
};
use windows::Win32::{
    System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IPersistFile, STGM_READ},
    UI::Shell::{
        FOLDERID_Startup, IShellLinkW, KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath, SLGP_RAWPATH, ShellLink,
    },
};
use windows_core::{HSTRING, Interface};

pub const PAGES: &[&str] = &["home", "chat", "settings", "studio", "themes", "wallpaper"];
const SIGN_IN: &str = "--autostart";
const OWNER: &str = "LitePet · 桌面宠物";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Manual,
    Page(&'static str),
    Autostart,
}

impl Mode {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Self {
        let mut launch = Self::Manual;
        for arg in args {
            if arg == SIGN_IN {
                launch = Self::Autostart;
            } else if let Some(name) = arg.strip_prefix("--")
                && let Some(&page) = PAGES.iter().find(|&&p| p == name)
            {
                return Self::Page(page);
            }
        }
        launch
    }
    pub fn first_page(self) -> Option<&'static str> {
        match self {
            Self::Manual => Some("home"),
            Self::Page(page) => Some(page),
            Self::Autostart => None,
        }
    }
}

// Login belongs to this Windows account, never to a pet or its backup.
pub struct Shortcut {
    file: PathBuf,
    executable: PathBuf,
}

impl Shortcut {
    pub fn current_user() -> Result<Self> {
        let folder = unsafe {
            let raw = SHGetKnownFolderPath(&FOLDERID_Startup, KF_FLAG_DONT_VERIFY, None)
                .context("无法定位 Windows 启动文件夹")?;
            let path = PathBuf::from(OsString::from_wide(raw.as_wide()));
            CoTaskMemFree(Some(raw.0.cast()));
            path
        };
        ensure!(folder.is_absolute(), "启动文件夹无效");
        Self::in_folder(&folder)
    }
    pub fn in_folder(folder: &Path) -> Result<Self> {
        Ok(Self {
            file: folder.join("LitePet.lnk"),
            executable: std::env::current_exe()?,
        })
    }
    fn link() -> Result<IShellLinkW> {
        unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }
            .context("无法使用 Windows 快捷方式")
    }
    fn target(&self) -> Result<Option<PathBuf>> {
        match fs::symlink_metadata(&self.file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e).context("无法读取启动项"),
            Ok(m) if !m.file_type().is_file() => bail!("启动文件夹中已有同名项目"),
            _ => {}
        }
        let link = Self::link()?;
        let mut label = [0u16; 128];
        let mut args = [0u16; 128];
        let mut path = vec![0u16; 32768];
        unsafe {
            link.cast::<IPersistFile>()?
                .Load(&HSTRING::from(self.file.as_path()), STGM_READ)
                .context("无法读取启动快捷方式")?;
            link.GetDescription(&mut label)?;
            link.GetArguments(&mut args)?;
            ensure!(
                text(&label) == OWNER && text(&args) == SIGN_IN,
                "启动文件夹中已有其他同名快捷方式"
            );
            link.GetPath(&mut path, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
        }
        Ok(Some(PathBuf::from(text(&path))))
    }
    pub fn status(&self) -> Result<(bool, bool)> {
        let target = self.target()?;
        Ok((
            target.is_some(),
            target.as_ref().is_some_and(|p| *p != self.executable),
        ))
    }
    pub fn set(&self, enabled: bool) -> Result<()> {
        let (present, moved) = self.status()?;
        if !enabled {
            if present {
                fs::remove_file(&self.file).context("无法移除 LitePet 启动项")?;
            }
            return Ok(());
        }
        if present && !moved {
            return Ok(());
        }
        let parent = self.file.parent().context("启动目录无效")?;
        fs::create_dir_all(parent).context("无法访问 Windows 启动文件夹")?;
        let link = Self::link()?;
        unsafe {
            link.SetPath(&HSTRING::from(self.executable.as_path()))?;
            link.SetArguments(&HSTRING::from(SIGN_IN))?;
            link.SetDescription(&HSTRING::from(OWNER))?;
            link.cast::<IPersistFile>()?
                .Save(&HSTRING::from(self.file.as_path()), true)
                .context("无法保存 LitePet 启动项")?;
        }
        Ok(())
    }
}
fn text(units: &[u16]) -> OsString {
    OsString::from_wide(units.split(|&u| u == 0).next().unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
    #[test]
    fn only_sign_in_runs_without_a_panel() {
        let mode = |args: &[&str]| Mode::parse(args.iter().map(|s| s.to_string()));
        assert_eq!(mode(&[]), Mode::Manual);
        assert_eq!(mode(&[]).first_page(), Some("home"));
        assert_eq!(mode(&["--autostart"]).first_page(), None);
        for &id in PAGES {
            let arg = format!("--{id}");
            assert_eq!(mode(&[&arg]), Mode::Page(id));
            assert_eq!(mode(&["--autostart", &arg]).first_page(), Some(id));
        }
    }

    #[test]
    fn login_shortcut_is_opt_in_and_only_manages_its_own_entry() -> Result<()> {
        struct Sta;
        impl Drop for Sta {
            fn drop(&mut self) {
                unsafe { CoUninitialize() }
            }
        }
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
        let _apt = Sta;
        let dir = tempfile::tempdir()?;
        let mut s = Shortcut::in_folder(&dir.path().join("测试 启动目录"))?;
        assert_eq!(s.status()?, (false, false));
        s.set(false)?;
        assert!(!s.file.exists());
        s.set(true)?;
        assert_eq!(s.status()?, (true, false));
        s.set(true)?;
        s.executable = dir.path().join("移动 路径.exe");
        fs::write(&s.executable, b"placeholder")?;
        assert_eq!(s.status()?, (true, true));
        s.set(true)?;
        assert_eq!(s.target()?.unwrap(), s.executable);
        s.set(false)?;
        assert_eq!(s.target()?, None);
        fs::write(&s.file, b"unrelated")?;
        assert!(s.set(true).is_err() && s.set(false).is_err());
        assert_eq!(fs::read(s.file)?, b"unrelated");
        Ok(())
    }
}
