//! Per-item callbacks report the actual names Explorer chose on collision.
//! Never infer them by diffing directory contents while other writers run.
use std::{
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    sync::{Arc, Mutex},
};
use windows::Win32::{
    Foundation::E_ABORT,
    System::Com::CoTaskMemFree,
    UI::Shell::{
        IFileOperationProgressSink, IFileOperationProgressSink_Impl, IShellItem, SIGDN_FILESYSPATH,
        TSF_OVERWRITE_EXIST,
    },
};
use windows_core::{HRESULT, PCWSTR, Ref, Result, implement};

#[derive(Default, Clone)]
pub(super) struct Receipt(Arc<Mutex<Option<PathBuf>>>);

impl Receipt {
    pub(super) fn path(self) -> Option<PathBuf> {
        self.0.lock().ok()?.take()
    }
    fn record(&self, status: HRESULT, target: Ref<IShellItem>) -> Result<()> {
        status.ok()?;
        let name = unsafe { target.ok()?.GetDisplayName(SIGDN_FILESYSPATH) }?;
        if name.is_null() {
            return Err(E_ABORT.into());
        }
        let path = PathBuf::from(unsafe { OsString::from_wide(name.as_wide()) });
        unsafe { CoTaskMemFree(Some(name.0.cast())) };
        let mut out = self.0.lock().map_err(|_| windows_core::Error::from(E_ABORT))?;
        // A per-item sink also receives every child when a folder is copied.
        // Keep the outermost result regardless of callback order. The caller
        // then checks its actual parent against the pinned destination.
        if out
            .as_ref()
            .is_none_or(|previous| path.components().count() < previous.components().count())
        {
            *out = Some(path);
        }
        Ok(())
    }
}

#[implement(IFileOperationProgressSink)]
struct Watch(Receipt);

pub(super) fn watch() -> (IFileOperationProgressSink, Receipt) {
    let receipt = Receipt::default();
    (Watch(receipt.clone()).into(), receipt)
}

fn forbid_overwrite(flags: u32) -> Result<()> {
    if flags & TSF_OVERWRITE_EXIST.0 as u32 != 0 {
        Err(E_ABORT.into())
    } else {
        Ok(())
    }
}

#[allow(non_snake_case)]
impl IFileOperationProgressSink_Impl for Watch_Impl {
    fn PreMoveItem(&self, flags: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        forbid_overwrite(flags)
    }
    fn PreCopyItem(&self, flags: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        forbid_overwrite(flags)
    }
    fn PostMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        status: HRESULT,
        new: Ref<IShellItem>,
    ) -> Result<()> {
        self.0.record(status, new)
    }
    fn PostCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        status: HRESULT,
        new: Ref<IShellItem>,
    ) -> Result<()> {
        self.0.record(status, new)
    }
    fn PreDeleteItem(&self, _: u32, _: Ref<IShellItem>) -> Result<()> {
        Err(E_ABORT.into())
    }
    fn PostDeleteItem(&self, _: u32, _: Ref<IShellItem>, _: HRESULT, _: Ref<IShellItem>) -> Result<()> {
        Err(E_ABORT.into())
    }
    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, status: HRESULT) -> Result<()> {
        status.ok()
    }
    fn PreRenameItem(&self, flags: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        forbid_overwrite(flags)
    }
    fn PostRenameItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        status: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        status.ok()
    }
    fn PreNewItem(&self, flags: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        forbid_overwrite(flags)
    }
    fn PostNewItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        status: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        status.ok()
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desk::shell::{Apartment, item};
    use windows::Win32::{Foundation::S_OK, UI::Shell::TSF_RENAME_EXIST};

    #[test]
    fn collision_uses_shell_result_and_never_allows_replace() {
        let _sta = Apartment::enter().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("原件.txt");
        let renamed = dir.path().join("原件 (2).txt");
        std::fs::write(&old, b"a").unwrap();
        std::fs::write(&renamed, b"b").unwrap();
        let file = item(&old).unwrap();
        let copy = item(&renamed).unwrap();
        let folder = item(dir.path()).unwrap();
        let (sink, receipt) = watch();
        unsafe {
            assert!(
                sink.PreCopyItem(TSF_OVERWRITE_EXIST.0 as u32, &file, &folder, PCWSTR::null())
                    .is_err()
            );
            assert!(sink.PreDeleteItem(0, &file).is_err());
            sink.PreCopyItem(TSF_RENAME_EXIST.0 as u32, &file, &folder, PCWSTR::null())
                .unwrap();
            sink.PostCopyItem(0, &file, &folder, PCWSTR::null(), S_OK, &copy)
                .unwrap();
        }
        assert_eq!(receipt.path().unwrap().file_name(), renamed.file_name());
        assert_eq!(std::fs::read(old).unwrap(), b"a");
    }
}
