//! .tndb 檔頭（固定 4096 位元組）。
//!
//! ```text
//! 0..8     識別字串 "TNDB\r\n\x1a\n"
//! 8..10    格式版本 (u16 LE)
//! 12..16   檔頭大小 (u32 LE) = 4096
//! 256..    還原資料槽 0（1920 位元組）
//! 2176..   還原資料槽 1（1920 位元組）
//! ```
//! 每個槽：長度 (u16 LE) + 內容 + SHA-256 前 16 位元組；槽的最後 16 位元組是選用的
//! 驗證標記（全為 0 表示沒有）。兩個槽讓更新還原資料時不必覆寫仍有效的那一份：
//! 寫壞的槽檢查碼不符，視為空槽。
//!
//! 驗證標記由持有資料庫金鑰的一方寫入（見 `recovery`），登入後用來確認槽裡的內容
//! 屬於目前的金鑰、沒有被改過。檢查碼只能發現損壞，標記才能發現過期或被替換的內容。
use sha2::{Digest, Sha256};

pub const HEADER_SIZE: usize = 4096;
pub const MAGIC: &[u8; 8] = b"TNDB\r\n\x1a\n";
pub const FORMAT_VERSION: u16 = 1;
const SLOT_OFFSETS: [usize; 2] = [256, 2176];
const SLOT_SIZE: usize = 1920;
pub const TAG_SIZE: usize = 16;
pub const MAX_PAYLOAD: usize = SLOT_SIZE - 2 - 16 - TAG_SIZE;
const TAG_OFFSET: usize = SLOT_SIZE - TAG_SIZE;

/// 槽的驗證標記。
pub type SlotTag = [u8; TAG_SIZE];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    pub version: u16,
    pub slots: [Option<Vec<u8>>; 2],
    /// 各槽的驗證標記；槽是空的時候不寫入。
    pub tags: [Option<SlotTag>; 2],
    /// 讀取時發現槽裡有內容但檢查碼不符（損壞）。只在讀取時設定，寫入時不使用。
    pub damaged: [bool; 2],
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
            tags: [None, None],
            damaged: [false, false],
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
                if let Some(tag) = &self.tags[i] {
                    b[o + TAG_OFFSET..o + SLOT_SIZE].copy_from_slice(tag);
                }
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
        let mut tags = [None, None];
        let mut damaged = [false, false];
        for (i, o) in SLOT_OFFSETS.iter().copied().enumerate() {
            let len = u16::from_le_bytes([b[o], b[o + 1]]) as usize;
            if len == 0 {
                continue;
            }
            if len > MAX_PAYLOAD {
                damaged[i] = true;
                continue;
            }
            let sum = Sha256::digest(&b[o..o + 2 + len]);
            if sum[..16] == b[o + 2 + len..o + 2 + len + 16] {
                slots[i] = Some(b[o + 2..o + 2 + len].to_vec());
                let tag = &b[o + TAG_OFFSET..o + SLOT_SIZE];
                if tag.iter().any(|&byte| byte != 0) {
                    tags[i] = SlotTag::try_from(tag).ok();
                }
            } else {
                damaged[i] = true;
            }
        }
        Ok(Header {
            version,
            slots,
            tags,
            damaged,
        })
    }
}
