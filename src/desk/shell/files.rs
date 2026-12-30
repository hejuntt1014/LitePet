//! The transfer and recycle paths deliberately use different interfaces.
//! Recycle has no permanent-delete fallback, including for unavailable bins.
mod receipt;
use super::*;
use crate::desk::files::{self as desktop, Entry, Root};
use std::{collections::BTreeSet, fs};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows_sys::Win32::{
    Storage::FileSystem::{GetDriveTypeW, GetVolumePathNameW},
    UI::WindowsAndMessaging::{
        IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO, MessageBoxW,
    },
};

fn canonical(path: &Path) -> Result<PathBuf> {
    fs::canonicalize(path).context("无法确认文件或文件夹的位置")
}

fn checked_sources(paths: &[PathBuf], dest: &Path, moving: bool) -> Result<Vec<PathBuf>> {
    selection(paths, false)?;
    let destination = canonical(dest)?;
    let mut sources = Vec::with_capacity(paths.len());
    let mut seen = BTreeSet::new();
    for path in paths {
        let folder = desktop::external(path)?;
        let source = canonical(path)?;
        ensure!(
            !folder || !destination.starts_with(&source),
            "不能把文件夹放入自身或其子目录"
        );
        if moving && source.parent() == Some(destination.as_path()) {
            continue;
        }
        ensure!(seen.insert(source), "请勿重复选择同一项目");
        sources.push(path.clone());
    }
    ensure!(!sources.is_empty(), "所选项目已在目标文件夹中");
    for path in &seen {
        ensure!(
            !path.ancestors().skip(1).any(|ancestor| seen.contains(ancestor)),
            "请勿同时选择文件夹及其内容"
        );
    }
    Ok(sources)
}

pub(in crate::desk) fn transfer(
    owner: HWND,
    paths: &[PathBuf],
    dest: &Path,
    moving: bool,
) -> Result<Vec<String>> {
    let _sta = Apartment::enter()?;
    let root = Root::inspect(dest.to_owned())?;
    let _pin = root.pin()?;
    let sources = checked_sources(paths, dest, moving)?;
    let target = item(dest)?;
    let mut receipts = Vec::with_capacity(sources.len());
    unsafe {
        let op: shell::IFileOperation = CoCreateInstance(&shell::FileOperation, None, CLSCTX_INPROC_SERVER)
            .context("无法启动 Windows 文件操作")?;
        let interaction = if owner.is_null() {
            shell::FOF_SILENT
        } else {
            op.SetOwnerWindow(Window(owner))?;
            shell::FOFX_ADDUNDORECORD
        };
        op.SetOperationFlags(
            shell::FOF_RENAMEONCOLLISION
                | shell::FOFX_PRESERVEFILEEXTENSIONS
                | shell::FOF_NO_CONNECTED_ELEMENTS
                | shell::FOF_NORECURSEREPARSE
                | shell::FOF_NOERRORUI
                | shell::FOFX_EARLYFAILURE
                | interaction,
        )?;
        for path in sources {
            let src = item(&path)?;
            let (sink, result) = receipt::watch();
            if moving {
                op.MoveItem(&src, &target, PCWSTR::null(), &sink)?;
            } else {
                op.CopyItem(&src, &target, PCWSTR::null(), &sink)?;
            }
            receipts.push(result);
        }
        op.PerformOperations()
            .context("文件操作未完成，请检查目标文件夹")?;
        ensure!(
            !op.GetAnyOperationsAborted()?.as_bool(),
            "文件操作已中止，请检查已完成的项目"
        );
    }
    let mut names = Vec::with_capacity(receipts.len());
    for receipt in receipts {
        let path = receipt.path().context("部分项目未完成，请检查目标文件夹")?;
        let parent = path.parent().context("无法确认文件的目标位置")?;
        ensure!(
            root.same(&Root::inspect(parent.to_owned())?),
            "项目未保存到指定目录"
        );
        names.push(
            path.file_name()
                .context("无法读取新文件名")?
                .to_string_lossy()
                .into_owned(),
        );
    }
    Ok(names)
}

// The containing folder performs the transfer. A plain file also hands out a
// handler of its own, but its RecycleItem returns E_NOTIMPL.
fn recycle_source(source: &IShellItem) -> Result<shell::ITransferSource> {
    unsafe {
        source
            .GetParent()
            .and_then(|folder| folder.BindToHandler(None, &shell::BHID_Transfer))
            .context("此位置不支持移到回收站")
    }
}

fn recyclable(path: &Path) -> Result<Entry> {
    ensure!(
        matches!(path.components().next(), Some(Component::Prefix(prefix))
        if matches!(prefix.kind(), Prefix::Disk(_)|Prefix::VerbatimDisk(_))),
        "网络位置不能移到本机回收站"
    );
    let parent = path.parent().context("无法确定文件的目录")?;
    let entry = Root::inspect(parent.to_owned())?.entry(path.to_owned())?;
    let mut volume = vec![0u16; 32768];
    // Windows DRIVE_FIXED. Network shares, removable storage and virtual
    // shell locations do not provide a reliable local recovery contract.
    const FIXED: u32 = 3;
    ensure!(
        unsafe { GetVolumePathNameW(wide(path).as_ptr(), volume.as_mut_ptr(), volume.len() as u32) } != 0
            && unsafe { GetDriveTypeW(volume.as_ptr()) } == FIXED,
        "此位置不支持安全回收"
    );
    Ok(entry)
}

fn confirmation(paths: &[PathBuf]) -> String {
    let names = paths
        .iter()
        .take(6)
        .filter_map(|p| p.file_name())
        .map(|s| {
            s.to_string_lossy()
                .chars()
                .filter(|c| !c.is_control())
                .take(90)
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n");
    let tail = if paths.len() > 6 { "\n…" } else { "" };
    format!("将以下 {} 个项目移到回收站？\n\n{names}{tail}", paths.len())
}

pub(in crate::desk) fn recycle(owner: HWND, paths: &[PathBuf]) -> Result<()> {
    selection(paths, false)?;
    let _sta = Apartment::enter()?;
    let entries = paths.iter().map(|p| recyclable(p)).collect::<Result<Vec<_>>>()?;
    let approved = unsafe {
        MessageBoxW(
            owner,
            wide(confirmation(paths)).as_ptr(),
            wide("移到回收站").as_ptr(),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 | MB_SETFOREGROUND | MB_TOPMOST,
        )
    };
    ensure!(approved != 0, "无法打开回收确认窗口");
    if approved != IDYES {
        return Ok(());
    }
    send_to_bin(&entries)
}

fn send_to_bin(entries: &[Entry]) -> Result<()> {
    let bin: IShellItem = unsafe {
        shell::SHGetKnownFolderItem(&shell::FOLDERID_RecycleBinFolder, shell::KF_FLAG_DEFAULT, None)
    }
    .context("无法打开回收站")?;
    let mut jobs = Vec::with_capacity(entries.len());
    for entry in entries {
        let pin = entry.root.as_ref().context("无法验证项目所在的文件夹")?.pin()?;
        entry.verify()?;
        let source = item(&entry.path)?;
        let transfer = recycle_source(&source)?;
        jobs.push((pin, source, transfer));
    }
    for (entry, (_pin, source, transfer)) in entries.iter().zip(jobs) {
        // A file can be replaced even while the confirmation box is open.
        entry.verify()?;
        unsafe { transfer.RecycleItem(&source, &bin, shell::TSF_NORMAL.0 as u32) }
            .context("未能移到回收站，请检查项目和回收站设置")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transfers_cannot_target_the_source_or_an_inner_directory() {
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("样本");
        let child = folder.join("child");
        fs::create_dir_all(&child).unwrap();
        let paths = [folder.clone()];
        assert!(checked_sources(&paths, &folder, false).is_err());
        assert!(checked_sources(&paths, &child, true).is_err());
        assert!(checked_sources(&paths, parent.path(), true).is_err());
        assert_eq!(checked_sources(&paths, parent.path(), false).unwrap(), paths);
        assert!(checked_sources(&[folder, child], parent.path(), false).is_err());
    }

    #[test]
    fn local_copy_and_move_keep_both_names_on_collisions() {
        let temp = tempfile::tempdir().unwrap();
        let target = temp.path().join("接收");
        fs::create_dir(&target).unwrap();
        let a = temp.path().join("样本.txt");
        fs::write(&a, b"incoming").unwrap();
        fs::write(target.join("样本.txt"), b"original").unwrap();
        let inputs = std::slice::from_ref(&a);
        let copy = transfer(null_mut(), inputs, &target, false).unwrap();
        assert_eq!(copy.len(), 1);
        assert_ne!(copy[0], "样本.txt");
        assert_eq!(fs::read(target.join(&copy[0])).unwrap(), b"incoming");
        assert_eq!(fs::read(&a).unwrap(), b"incoming");
        let moved = transfer(null_mut(), inputs, &target, true).unwrap();
        assert_eq!(moved.len(), 1);
        assert_ne!(moved, copy);
        assert!(!a.exists());
        assert_eq!(fs::read(target.join(&moved[0])).unwrap(), b"incoming");
        assert_eq!(fs::read(target.join("样本.txt")).unwrap(), b"original");
    }

    #[test]
    fn a_folder_collision_does_not_merge_or_replace_contents() {
        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join("接收");
        let primary = tmp.path().join("工作资料");
        fs::create_dir_all(dest.join("工作资料")).unwrap();
        fs::create_dir(&primary).unwrap();
        fs::write(primary.join("介绍.txt"), b"new").unwrap();
        fs::write(dest.join("工作资料/介绍.txt"), b"old").unwrap();
        let result = transfer(null_mut(), std::slice::from_ref(&primary), &dest, false).unwrap();
        assert_eq!(result.len(), 1);
        assert_ne!(result[0], "工作资料");
        assert_eq!(fs::read(dest.join(&result[0]).join("介绍.txt")).unwrap(), b"new");
        assert_eq!(fs::read(dest.join("工作资料/介绍.txt")).unwrap(), b"old");
        assert!(primary.is_dir());
        let moved = transfer(null_mut(), std::slice::from_ref(&primary), &dest, true).unwrap();
        assert_eq!(moved.len(), 1);
        assert_ne!(moved, result);
        assert!(!primary.exists());
        assert_eq!(fs::read(dest.join(&moved[0]).join("介绍.txt")).unwrap(), b"new");
        assert_eq!(fs::read(dest.join("工作资料/介绍.txt")).unwrap(), b"old");
    }

    #[test]
    fn transfer_source_is_available_for_local_fixtures() {
        let _sta = Apartment::enter().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("临时验证.txt");
        fs::write(&path, b"demo").unwrap();
        for path in [path.as_path(), dir.path()] {
            let source = item(path).unwrap();
            let _binding = recycle_source(&source).unwrap();
            assert!(path.exists());
        }
    }

    #[test]
    #[ignore = "leaves two items in the recycle bin"]
    fn files_and_folders_reach_the_recycle_bin() {
        let _sta = Apartment::enter().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("LitePet 回收测试.txt");
        let folder = dir.path().join("LitePet 回收测试");
        fs::write(&file, b"demo").unwrap();
        fs::create_dir(&folder).unwrap();
        let entries = [recyclable(&file).unwrap(), recyclable(&folder).unwrap()];
        send_to_bin(&entries).unwrap();
        assert!(!file.exists() && !folder.exists());
    }

    #[test]
    fn virtual_devices_and_relative_paths_never_reach_file_operations() {
        for bad in [
            r"::{645FF040-5081-101B-9F08-00AA002F954E}",
            r"..\a",
            r"C:\",
            r"C:\a\..\b",
            r"C:\a:alternate",
            r"\\.\PhysicalDrive0",
            "ms-settings:display",
        ] {
            assert!(selection(&[PathBuf::from(bad)], false).is_err());
        }
        assert!(namespace(Path::new("::{645FF040-5081-101B-9F08-00AA002F954E}")));
        assert!(!namespace(Path::new("::{unknown}")));
        let unc = Path::new(r"\\example.invalid\share\desktop\file.txt");
        assert!(filesystem_path(unc).is_ok());
        assert!(recyclable(unc).is_err());
    }
}
