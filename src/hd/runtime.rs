//! Shared offline ONNX Runtime for desktop artwork and game inference.
//! Verify both the embedded payload and existing installations before loading.
use super::cache;
use anyhow::{Result, anyhow, ensure};
use miniz_oxide::inflate::decompress_to_vec_with_limit;
use ort::{
    environment::Environment,
    session::{Session, builder::GraphOptimizationLevel},
};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::Read,
    os::windows::fs::OpenOptionsExt,
    path::Path,
    sync::{Mutex, OnceLock},
};
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ};

const RUNTIME: &[u8] = include_bytes!("../../assets/hd/onnxruntime-1.31.1-x64.dll.deflate");
const MODEL: &[u8] = include_bytes!("../../assets/hd/realesr-animevideov3.onnx");
const DLL_NAME: &str = "onnxruntime-1.31.1-x64.dll";
const DLL_SIZE: usize = 17_253_728;
const DLL_HASH: &str = "cb2fa518b18356617f6f9f460c012501da2819ec7e5c1d80bd8f5de20492db0c";

fn verify(bytes: &[u8]) -> Result<()> {
    let digest = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    ensure!(digest == DLL_HASH, "高清运行库校验失败");
    Ok(())
}

fn verified_read(path: &Path) -> Result<File> {
    // Keep this handle open until LoadLibrary returns. Deny changes and
    // renames during verification, and do not follow a file-level symlink.
    let mut file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let metadata = file.metadata()?;
    ensure!(
        metadata.is_file() && metadata.len() == DLL_SIZE as u64,
        "高清运行库文件异常"
    );
    let mut bytes = Vec::with_capacity(DLL_SIZE);
    file.read_to_end(&mut bytes)?;
    verify(&bytes)?;
    Ok(file)
}

fn install(path: &Path) -> Result<File> {
    if let Ok(file) = verified_read(path) {
        return Ok(file);
    }
    let dll = decompress_to_vec_with_limit(RUNTIME, DLL_SIZE).map_err(|_| anyhow!("高清运行库解压失败"))?;
    verify(&dll)?;
    let saved = cache::write_atomically(path, &dll);
    // Another instance may have installed and locked the correct DLL first.
    match verified_read(path) {
        Ok(file) => Ok(file),
        Err(error) => {
            saved?;
            Err(error)
        }
    }
}

pub(crate) fn environment(dir: &Path) -> Result<&'static Environment> {
    static ENV: OnceLock<Environment> = OnceLock::new();
    if let Some(env) = ENV.get() {
        return Ok(env);
    }
    // HD and game workers may be the first two callers concurrently.
    // A failed extraction must remain retryable after disk space is freed.
    static START: Mutex<()> = Mutex::new(());
    let _start = START.lock().unwrap_or_else(|error| error.into_inner());
    if let Some(env) = ENV.get() {
        return Ok(env);
    }
    fs::create_dir_all(dir)?;
    let path = dir.canonicalize()?.join(DLL_NAME);
    let _guard = install(&path)?;
    let env = ort::init_from(&path)?
        .with_name("litepet")
        .with_telemetry(false)
        .build()?;
    Ok(ENV.get_or_init(|| env))
}

pub(super) fn session(dir: &Path) -> Result<Session> {
    Session::builder(environment(dir)?)
        .and_then(|builder| {
            Ok(builder
                .with_optimization_level(GraphOptimizationLevel::Level3)?
                .with_intra_op_spinning(false)?
                .with_intra_threads(2)?)
        })
        .and_then(|mut builder| builder.commit_from_memory(MODEL))
        .map_err(|error| anyhow!("{error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_tampered_runtime_before_loading() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(DLL_NAME);
        File::create(&path).unwrap().set_len(DLL_SIZE as u64).unwrap();
        assert!(verified_read(&path).is_err());
        let lock = install(&path).unwrap();
        assert!(OpenOptions::new().write(true).open(&path).is_err());
        drop(lock);
        verified_read(&path).unwrap();
    }
}
