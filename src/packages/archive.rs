//! Narrow in-memory ZIP profile shared by LitePet and Hermes. No entry name
//! becomes a filesystem path, even temporarily.
use super::MAX_PACKAGE;
use anyhow::{Context, Result, ensure};
use litepet_core::art::MAX_FILE;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Cursor, Read, Write},
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

const MAX_ENTRIES: usize = super::MAX_CLIPS + 2;
pub(super) const MAX_JSON: usize = 256 * 1024;

pub(super) struct Writer {
    inner: ZipWriter<Cursor<Vec<u8>>>,
    bytes: usize,
}

impl Writer {
    pub fn new() -> Self {
        Self {
            inner: ZipWriter::new(Cursor::new(Vec::new())),
            bytes: 0,
        }
    }

    pub fn push(&mut self, name: &str, bytes: &[u8]) -> Result<()> {
        ensure!(bytes.len() <= limit(name), "单个宠物资源过大");
        self.bytes += bytes.len();
        ensure!(self.bytes <= MAX_PACKAGE, "宠物包不能超过 64 MB");
        // PNG and WebP are already compressed.
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        self.inner.start_file(name, opts)?;
        self.inner.write_all(bytes)?;
        Ok(())
    }

    pub fn finish(self) -> Result<Vec<u8>> {
        let bytes = self.inner.finish()?.into_inner();
        ensure!(bytes.len() <= MAX_PACKAGE, "宠物包不能超过 64 MB");
        Ok(bytes)
    }
}

fn limit(name: &str) -> usize {
    if name.ends_with(".json") {
        MAX_JSON
    } else {
        MAX_FILE
    }
}

fn safe_stem(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().to_ascii_lowercase();
    !matches!(stem.as_str(), "aux" | "con" | "prn" | "nul")
        && !(stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit()
            && (stem.starts_with("com") || stem.starts_with("lpt")))
}

fn safe_part(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && !name.starts_with('.')
        && !name.ends_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        && safe_stem(name)
}

// Check the ordinary single-disk end record before asking zip to allocate
// its central directory. Our bounded packages need neither ZIP64 nor comments.
fn file_count(bytes: &[u8]) -> Result<usize> {
    ensure!((22..=MAX_PACKAGE).contains(&bytes.len()), "宠物包大小无效");
    let end = bytes.len() - 22;
    let footer = &bytes[end..];
    ensure!(
        footer.starts_with(b"PK\x05\x06\0\0\0\0") && footer[20..] == [0, 0],
        "请选择完整的单卷 ZIP 宠物包"
    );
    let count = usize::from(u16::from_le_bytes([footer[10], footer[11]]));
    ensure!(
        (1..=MAX_ENTRIES).contains(&count) && footer[8..10] == footer[10..12],
        "压缩包内文件数量无效"
    );
    let size = u32::from_le_bytes(footer[12..16].try_into()?) as usize;
    let offset = u32::from_le_bytes(footer[16..20].try_into()?) as usize;
    ensure!(
        size <= MAX_JSON && offset.checked_add(size) == Some(end),
        "压缩包目录无效"
    );
    Ok(count)
}

pub(super) struct Archive<'a> {
    inner: ZipArchive<Cursor<&'a [u8]>>,
    files: BTreeMap<String, usize>,
    directory: Option<String>,
}

impl<'a> Archive<'a> {
    pub fn open(bytes: &'a [u8]) -> Result<Self> {
        let count = file_count(bytes)?;
        let mut inner = ZipArchive::new(Cursor::new(bytes)).context("无法读取压缩包目录")?;
        ensure!(
            inner.len() == count && inner.offset() == 0,
            "压缩包目录与文件不匹配"
        );
        inner
            .validate_header_consistency()
            .context("压缩包有重复、重叠或不匹配的文件")?;
        let mut files = BTreeMap::new();
        let mut directory = None;
        let mut seen = BTreeSet::new();
        let mut total = 0u64;
        for i in 0..count {
            let f = inner.by_index_data(i)?;
            let name = f.name()?.into_owned();
            let plain = name.strip_suffix('/').unwrap_or(&name);
            ensure!(
                plain.split('/').count() <= 2
                    && plain.split('/').all(safe_part)
                    && seen.insert(plain.to_ascii_lowercase()),
                "压缩包内含无效或重复路径"
            );
            ensure!(
                !f.is_symlink()
                    && !f.encrypted()
                    && matches!(
                        f.compression(),
                        CompressionMethod::Stored | CompressionMethod::Deflated
                    ),
                "宠物包不支持链接、加密或此压缩方式"
            );
            let mode = f.unix_mode().unwrap_or_default() & 0o170000;
            if f.is_dir() {
                ensure!(
                    matches!(mode, 0 | 0o040000)
                        && !plain.contains('/')
                        && f.size() == 0
                        && directory.is_none(),
                    "压缩包目录结构无效"
                );
                directory = Some(plain.to_owned());
                continue;
            }
            ensure!(
                matches!(mode, 0 | 0o100000)
                    && (name.ends_with(".json") || name.ends_with(".png") || name.ends_with(".webp")),
                "宠物包只接受 JSON、PNG 和 WebP 文件"
            );
            ensure!(f.size() <= limit(&name) as u64, "单个宠物资源过大");
            total += f.size();
            ensure!(total <= MAX_PACKAGE as u64, "解压后不能超过 64 MB");
            files.insert(name, i);
        }
        Ok(Self {
            inner,
            files,
            directory,
        })
    }

    pub fn contains(&self, name: &str) -> bool {
        self.files.contains_key(name)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }

    pub fn read(&mut self, name: &str) -> Result<Vec<u8>> {
        let i = self.files.remove(name).context("宠物包缺少必要的资源")?;
        let f = self.inner.by_index(i).context("无法打开宠物资源")?;
        let size = f.size();
        let mut bytes = Vec::new();
        f.take(size + 1)
            .read_to_end(&mut bytes)
            .context("宠物资源已损坏")?;
        ensure!(bytes.len() as u64 == size, "宠物资源大小不符");
        Ok(bytes)
    }

    pub fn finish(self, allowed_dir: &str) -> Result<()> {
        ensure!(
            self.files.is_empty() && self.directory.as_deref().is_none_or(|name| name == allowed_dir),
            "宠物包中含有未声明的资源"
        );
        Ok(())
    }
}
