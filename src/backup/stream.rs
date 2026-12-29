//! An ordered stream of bounded records, no paths or compression. SHA-256
//! detects accidental corruption. It does not authenticate the sender.
use super::MAX_BACKUP;
use anyhow::{Context, Result, ensure};
use serde::{Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};

const PREFIX: &[u8] = b"LitePet\0Private\x01";
const CHECKSUM: usize = 32;
pub(super) const META_LIMIT: usize = 8 * 1024 * 1024;
pub(super) const LOG_LIMIT: usize = 48 * 1024;

pub(super) struct Writer(Vec<u8>);

impl Writer {
    pub fn new() -> Self {
        Self(PREFIX.to_vec())
    }
    pub fn bytes(&mut self, body: &[u8], limit: usize) -> Result<()> {
        ensure!(
            !body.is_empty() && body.len() <= limit,
            "单项备份数据大小超出限制"
        );
        ensure!(
            self.0.len() + 4 + body.len() + CHECKSUM <= MAX_BACKUP,
            "个人备份不能超过 256 MB"
        );
        self.0
            .extend_from_slice(&u32::try_from(body.len())?.to_le_bytes());
        self.0.extend_from_slice(body);
        Ok(())
    }
    pub fn json(&mut self, item: &impl Serialize, limit: usize) -> Result<()> {
        self.bytes(&serde_json::to_vec(item)?, limit)
    }
    pub fn finish(mut self) -> Vec<u8> {
        let hash = Sha256::digest(&self.0);
        self.0.extend_from_slice(&hash);
        self.0
    }
}

pub(super) struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Result<Self> {
        ensure!(
            (PREFIX.len() + CHECKSUM..=MAX_BACKUP).contains(&bytes.len()) && bytes.starts_with(PREFIX),
            "请选择有效的 LitePet 个人备份"
        );
        let (payload, hash) = bytes.split_at(bytes.len() - CHECKSUM);
        ensure!(
            &Sha256::digest(payload)[..] == hash,
            "备份校验失败，文件可能已经损坏"
        );
        Ok(Self(&payload[PREFIX.len()..]))
    }
    pub fn bytes(&mut self, limit: usize) -> Result<&'a [u8]> {
        let (length, body) = self.0.split_first_chunk::<4>().context("备份数据不完整")?;
        let len = u32::from_le_bytes(*length) as usize;
        ensure!((1..=limit).contains(&len), "备份数据大小无效");
        let (data, rest) = body.split_at_checked(len).context("备份数据不完整")?;
        self.0 = rest;
        Ok(data)
    }
    pub fn json<T: DeserializeOwned>(&mut self, limit: usize) -> Result<T> {
        serde_json::from_slice(self.bytes(limit)?).context("个人备份记录格式无效")
    }
    pub fn finish(&self) -> Result<()> {
        ensure!(self.0.is_empty(), "备份含有未声明的数据");
        Ok(())
    }
}
