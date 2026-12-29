//! A single, pinned inventory shared by rc.exe and the native worker.
use sha2::{Digest, Sha256};

pub struct Model {
    pub name: &'static str,
    pub resource: u16,
    pub bytes: usize,
    pub sha256: &'static str,
}
impl Model {
    pub fn verify(&self, data: &[u8]) -> bool {
        data.len() == self.bytes
            && Sha256::digest(data)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
                == self.sha256
    }
}

pub const MODELS: &[Model] = &[Model {
    name: "rl",
    resource: 3107,
    bytes: 27057529,
    sha256: "e13b74bc561ffda81f1495ee98d0aa1daaff5d6685ac7904b9d1e3e329c18b42",
}];
