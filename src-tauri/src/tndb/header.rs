//! .tndb 檔頭（固定 4096 位元組）。
//!
//! ```text
//! 0..8     識別字串 "TNDB\r\n\x1a\n"
//! 8..10    格式版本 (u16 LE)
//! 12..16   檔頭大小 (u32 LE) = 4096
//! 256..    還原資料槽 0（1920 位元組）
//! 2176..   還原資料槽 1（1920 位元組）
//! ```
//! 每個槽：長度 (u16 LE) + 內容 + SHA-256 前 16 位元組。兩個槽讓更新還原資料時
//! 不必覆寫仍有效的那一份：寫壞的槽檢查碼不符，視為空槽。
use sha2::{Digest, Sha256};

pub const HEADER_SIZE: usize = 4096;
pub const MAGIC: &[u8; 8] = b"TNDB\r\n\x1a\n";
pub const FORMAT_VERSION: u16 = 1;
const SLOT_OFFSETS: [usize; 2] = [256, 2176];
const SLOT_SIZE: usize = 1920;
pub const MAX_PAYLOAD: usize = SLOT_SIZE - 2 - 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    pub version: u16,
    pub slots: [Option<Vec<u8>>; 2],
}

impl Default for Header {
    fn default() -> Self {
        Self::new()
    }
}

impl Header {
    pub fn new() -> Self {
        Header {
            version: FORMAT_VERSION,
            slots: [None, None],
        }
    }

    pub fn to_bytes(&self) -> [u8; HEADER_SIZE] {
        let mut b = [0u8; HEADER_SIZE];
        b[0..8].copy_from_slice(MAGIC);
        b[8..10].copy_from_slice(&self.version.to_le_bytes());
        b[12..16].copy_from_slice(&(HEADER_SIZE as u32).to_le_bytes());
        for (i, slot) in self.slots.iter().enumerate() {
            if let Some(p) = slot {
                assert!(p.len() <= MAX_PAYLOAD && !p.is_empty());
                let o = SLOT_OFFSETS[i];
                b[o..o + 2].copy_from_slice(&(p.len() as u16).to_le_bytes());
                b[o + 2..o + 2 + p.len()].copy_from_slice(p);
                let sum = Sha256::digest(&b[o..o + 2 + p.len()]);
                b[o + 2 + p.len()..o + 2 + p.len() + 16].copy_from_slice(&sum[..16]);
            }
        }
        b
    }

    pub fn from_bytes(b: &[u8; HEADER_SIZE]) -> Result<Self, String> {
        if &b[0..8] != MAGIC {
            return Err("不是 .tndb 檔（識別字串不符）".into());
        }
        let version = u16::from_le_bytes([b[8], b[9]]);
        if version == 0 || version > FORMAT_VERSION {
            return Err(format!("不支援的 .tndb 格式版本 {version}"));
        }
        let mut slots = [None, None];
        for (i, o) in SLOT_OFFSETS.iter().copied().enumerate() {
            let len = u16::from_le_bytes([b[o], b[o + 1]]) as usize;
            if len == 0 || len > MAX_PAYLOAD {
                continue;
            }
            let sum = Sha256::digest(&b[o..o + 2 + len]);
            if sum[..16] == b[o + 2 + len..o + 2 + len + 16] {
                slots[i] = Some(b[o + 2..o + 2 + len].to_vec());
            }
        }
        Ok(Header { version, slots })
    }
}
