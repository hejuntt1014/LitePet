//! File names are display data. Commands resolve only opaque IDs, then
//! re-open the root and object without following redirection points.
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    ffi::OsStr,
    fs::{self, File, OpenOptions},
    io,
    mem::{offset_of, size_of},
    os::windows::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Component, Path, PathBuf, Prefix},
    ptr,
    time::{SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{Foundation::FILETIME, Storage::FileSystem::*};

fn opaque(parts: &[&[u8]]) -> String {
    let mut digest = Sha256::new();
    for part in parts {
        digest.update((part.len() as u64).to_le_bytes());
        digest.update(part);
    }
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&digest.finalize()[..16]);
    uuid::Uuid::from_bytes(bytes).simple().to_string()
}

pub(super) fn path_token(p: &OsStr) -> String {
    opaque(&[p.as_encoded_bytes()])
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Info {
    key: String,
    attrs: u32,
    size: u64,
    written: u64,
}

fn timestamp(t: FILETIME) -> u64 {
    u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime)
}

fn inspect(path: &Path, access: u32, share_delete: bool) -> Result<(File, Info)> {
    let mut share = FILE_SHARE_READ | FILE_SHARE_WRITE;
    if share_delete {
        share |= FILE_SHARE_DELETE;
    }
    let file = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES | access)
        .share_mode(share)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .context("无法访问桌面项目")?;
    let handle = file.as_raw_handle();
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(handle, &mut info) } == 0 {
        return Err(io::Error::last_os_error()).context("无法核实项目身份");
    }
    let attrs = info.dwFileAttributes;
    if attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        // Cloud Files placeholders are not name-surrogate links. Keep
        // redirected OneDrive desktops usable without hydrating contents.
        let mut tag = FILE_ATTRIBUTE_TAG_INFO::default();
        let ok = unsafe {
            GetFileInformationByHandleEx(
                handle,
                FileAttributeTagInfo,
                (&mut tag as *mut FILE_ATTRIBUTE_TAG_INFO).cast(),
                size_of::<FILE_ATTRIBUTE_TAG_INFO>() as u32,
            )
        };
        ensure!(
            ok != 0 && (tag.ReparseTag & !0x0000f000) == 0x9000001a,
            "无法操作符号链接或目录联接"
        );
    }
    let mut id = FILE_ID_INFO::default();
    let extended = unsafe {
        GetFileInformationByHandleEx(
            handle,
            FileIdInfo,
            (&mut id as *mut FILE_ID_INFO).cast(),
            size_of::<FILE_ID_INFO>() as u32,
        )
    };
    let born = timestamp(info.ftCreationTime).to_le_bytes();
    let key = if extended != 0 && id.FileId.Identifier != [0; 16] {
        opaque(&[&id.VolumeSerialNumber.to_le_bytes(), &id.FileId.Identifier, &born])
    } else {
        ensure!(
            info.nFileIndexHigh != 0 || info.nFileIndexLow != 0,
            "文件系统无法核实项目身份"
        );
        opaque(&[
            &info.dwVolumeSerialNumber.to_le_bytes(),
            &info.nFileIndexHigh.to_le_bytes(),
            &info.nFileIndexLow.to_le_bytes(),
            &born,
        ])
    };
    let size = u64::from(info.nFileSizeHigh) << 32 | u64::from(info.nFileSizeLow);
    Ok((
        file,
        Info {
            key,
            attrs,
            size,
            written: timestamp(info.ftLastWriteTime),
        },
    ))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Root {
    pub path: PathBuf,
    key: String,
}

impl Root {
    pub fn inspect(path: PathBuf) -> Result<Self> {
        ensure!(path.is_absolute(), "桌面目录无效");
        let (_, info) = inspect(&path, 0, true)?;
        ensure!(info.attrs & FILE_ATTRIBUTE_DIRECTORY != 0, "桌面目录无效");
        Ok(Self { path, key: info.key })
    }
    pub fn same(&self, other: &Self) -> bool {
        self.key == other.key
    }
    pub fn pin(&self) -> Result<File> {
        let (file, info) = inspect(&self.path, 0, false)?;
        ensure!(
            info.key == self.key && info.attrs & FILE_ATTRIBUTE_DIRECTORY != 0,
            "桌面目录已变化，请刷新"
        );
        Ok(file)
    }
    pub fn scan(&self, items: &mut Vec<Entry>) -> Result<()> {
        let _pin = self.pin()?;
        let first = items.len();
        for child in fs::read_dir(&self.path).context("无法读取桌面目录")? {
            let Ok(child) = child else { continue };
            let name = child.file_name();
            if name.to_string_lossy().starts_with("~$") {
                continue;
            }
            if child
                .metadata()
                .is_ok_and(|m| m.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0)
            {
                continue;
            }
            if let Ok(entry) = self.entry(child.path()) {
                items.push(entry);
            }
        }
        items[first..].sort_unstable_by(|a, b| a.path.cmp(&b.path));
        Ok(())
    }
    pub fn entry(&self, path: PathBuf) -> Result<Entry> {
        ensure!(
            path.parent() == Some(self.path.as_path()),
            "只允许访问桌面顶层项目"
        );
        let raw = path.file_name().context("桌面项目无效")?;
        let (_, info) = inspect(&path, 0, true)?;
        ensure!(
            info.attrs & FILE_ATTRIBUTE_HIDDEN == 0 && !raw.to_string_lossy().starts_with("~$"),
            "桌面项目不可见"
        );
        let dir = info.attrs & FILE_ATTRIBUTE_DIRECTORY != 0;
        let slot = opaque(&[self.key.as_bytes(), raw.as_encoded_bytes()]);
        let id = opaque(&[slot.as_bytes(), info.key.as_bytes()]);
        let stamp = Hint {
            slot,
            object: info.key,
        };
        let ext = if dir {
            String::new()
        } else {
            path.extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase()
        };
        Ok(Entry {
            id,
            name: display(&path, dir),
            path,
            root: Some(self.clone()),
            stamp,
            ext,
            dir,
            bin: false,
            written: info.written,
            size: if dir { 0 } else { info.size },
            offline: info.attrs
                & (FILE_ATTRIBUTE_OFFLINE
                    | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS
                    | FILE_ATTRIBUTE_RECALL_ON_OPEN)
                != 0,
        })
    }
}

pub(super) fn display(path: &Path, dir: bool) -> String {
    let link = !dir
        && path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk") || e.eq_ignore_ascii_case("url"));
    let name = if link { path.file_stem() } else { path.file_name() };
    name.unwrap_or_default().to_string_lossy().into_owned()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Hint {
    pub slot: String,
    pub object: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Entry {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub root: Option<Root>,
    pub stamp: Hint,
    pub dir: bool,
    pub bin: bool,
    pub offline: bool,
    ext: String,
    written: u64,
    size: u64,
}

impl Entry {
    pub fn system(clsid: &str, name: &str, bin: bool) -> Self {
        let id = opaque(&[b"shell", clsid.as_bytes()]);
        Self {
            stamp: Hint {
                slot: id.clone(),
                object: id.clone(),
            },
            id,
            path: format!("::{clsid}").into(),
            name: name.to_owned(),
            root: None,
            dir: false,
            bin,
            offline: false,
            ext: String::new(),
            size: 0,
            written: if bin {
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs()
                    / 60
            } else {
                0
            },
        }
    }
    pub fn json(&self, personal: Option<&Root>) -> Value {
        let source = match &self.root {
            None => "system",
            Some(root) if personal.is_some_and(|mine| mine.same(root)) => "personal",
            Some(_) => "public",
        };
        let at = if self.root.is_some() {
            (self.written / 10_000_000).saturating_sub(11_644_473_600)
        } else {
            0
        };
        json!({"path":self.id,"name":self.name,"dir":self.dir,"sys":self.root.is_none(),
            "at":at,"size":self.size,"ext":self.ext,"bin":self.bin,"source":source})
    }
    pub fn revision(&self) -> (u64, u64) {
        (self.written, self.size)
    }
    fn reopen(&self, access: u32, share_delete: bool) -> Result<File> {
        let root = self.root.as_ref().context("系统图标不支持此操作")?;
        ensure!(
            self.path.parent() == Some(root.path.as_path()),
            "项目不在桌面目录中"
        );
        let (file, info) = inspect(&self.path, access, share_delete)?;
        ensure!(
            info.key == self.stamp.object
                && info.attrs & FILE_ATTRIBUTE_HIDDEN == 0
                && (info.attrs & FILE_ATTRIBUTE_DIRECTORY != 0) == self.dir,
            "项目已变化，请刷新后重试"
        );
        Ok(file)
    }
    pub fn verify(&self) -> Result<()> {
        if let Some(root) = &self.root {
            let _pin = root.pin()?;
            self.reopen(0, true)?;
        }
        Ok(())
    }
    pub fn destination(&self) -> Result<Root> {
        ensure!(self.dir, "目标不是文件夹");
        self.verify()?;
        Ok(Root {
            path: self.path.clone(),
            key: self.stamp.object.clone(),
        })
    }
    pub fn rename(&self, requested: &str) -> Result<Entry> {
        let root = self.root.as_ref().context("系统图标不能改名")?;
        let _pin = root.pin()?;
        let file = self.reopen(DELETE, false)?;
        let mut name = requested.to_owned();
        if matches!(self.ext.as_str(), "lnk" | "url") {
            let ext = self
                .path
                .extension()
                .and_then(OsStr::to_str)
                .context("快捷方式名称无效")?;
            if !Path::new(&name)
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case(ext))
            {
                name.push('.');
                name.push_str(ext);
            }
        }
        validate_name(&name)?;
        let target = root.path.join(name);
        if self.path != target {
            rename_handle(&file, &target)?;
        }
        drop(file);
        let new = root.entry(target)?;
        ensure!(new.stamp.object == self.stamp.object, "项目已变化，请刷新");
        Ok(new)
    }
}

fn validate_name(name: &str) -> Result<()> {
    ensure!(
        !name.trim().is_empty()
            && !name.ends_with(['.', ' '])
            && !name.starts_with("~$")
            && name.encode_utf16().count() <= 255
            && !name.chars().any(|c| c.is_control() || r#"\/:*?"<>|"#.contains(c)),
        "请输入有效的文件名，末尾不能有空格或句点"
    );
    let base = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    let device = base
        .strip_prefix("COM")
        .or_else(|| base.strip_prefix("LPT"))
        .is_some_and(|tail| {
            tail.chars().count() == 1 && tail.chars().all(|c| c.is_ascii_digit() || "¹²³".contains(c))
        });
    ensure!(
        !device
            && !matches!(
                base.as_str(),
                "AUX" | "CON" | "PRN" | "NUL" | "CONIN$" | "CONOUT$"
            ),
        "这是系统保留名称"
    );
    Ok(())
}

// Renaming by handle binds the operation to the verified file, including
// case-only changes. The zeroed ReplaceIfExists flag forbids overwriting.
fn rename_handle(file: &File, to: &Path) -> Result<()> {
    let wide: Vec<u16> = to.as_os_str().encode_wide().collect();
    let bytes = wide.len() * 2;
    let count = (offset_of!(FILE_RENAME_INFO, FileName) + bytes + 2).max(size_of::<FILE_RENAME_INFO>());
    let mut storage = vec![0usize; count.div_ceil(size_of::<usize>())];
    let info = storage.as_mut_ptr().cast::<FILE_RENAME_INFO>();
    let ok = unsafe {
        (*info).FileNameLength = u32::try_from(bytes)?;
        ptr::copy_nonoverlapping(
            wide.as_ptr(),
            ptr::addr_of_mut!((*info).FileName).cast(),
            wide.len(),
        );
        SetFileInformationByHandle(file.as_raw_handle(), FileRenameInfo, info.cast(), count as u32)
    };
    if ok == 0 {
        let e = io::Error::last_os_error();
        if e.kind() == io::ErrorKind::AlreadyExists {
            bail!("已经有同名项目")
        }
        return Err(e).context("无法重命名该项目");
    }
    Ok(())
}

// Clipboard and drop payloads are external. Reject namespace and network
// paths before opening anything, and inspect each ancestor without following
// intermediary junctions. A configured desktop is verified separately.
pub(super) fn local_external(path: &Path) -> Result<()> {
    ensure!(
        matches!(path.components().next(),Some(Component::Prefix(p))
        if matches!(p.kind(),Prefix::Disk(_)|Prefix::VerbatimDisk(_)))
            && path.is_absolute()
            && path.file_name().is_some(),
        "请使用本机文件或文件夹"
    );
    let mut ancestor = PathBuf::new();
    for part in path.components() {
        match part {
            Component::RootDir | Component::Prefix(_) => ancestor.push(part),
            Component::Normal(name) => {
                validate_name(name.to_str().context("来源文件名无效")?)?;
                ancestor.push(part);
                let (_, info) = inspect(&ancestor, 0, true)?;
                ensure!(
                    ancestor == path || info.attrs & FILE_ATTRIBUTE_DIRECTORY != 0,
                    "来源目录无效"
                );
            }
            _ => bail!("来源路径无效"),
        }
    }
    Ok(())
}

pub(super) fn external(path: &Path) -> Result<bool> {
    ensure!(
        path.is_absolute() && path.file_name().is_some(),
        "请拖入文件或文件夹"
    );
    for part in path.components() {
        match part {
            Component::Prefix(p) => ensure!(
                matches!(
                    p.kind(),
                    Prefix::Disk(_) | Prefix::UNC(..) | Prefix::VerbatimDisk(_) | Prefix::VerbatimUNC(..)
                ),
                "来源路径无效"
            ),
            Component::RootDir => {}
            Component::Normal(name) => validate_name(name.to_str().context("来源文件名无效")?)?,
            _ => bail!("来源路径无效"),
        }
    }
    let (_, info) = inspect(path, 0, true)?;
    Ok(info.attrs & FILE_ATTRIBUTE_DIRECTORY != 0)
}
