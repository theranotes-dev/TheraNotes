//! 備份檔：格式、命名、列出與依份數清理。
//!
//! 備份就是資料庫檔案本身的完整複本（`.tndb`；尚未升級的 v1.6.x 資料庫則是 `.db`），
//! 附件存在資料庫裡，所以備份一定包含附件。備份以備份當時的密碼加密。
//!
//! 檔名：`TheraNotes_backup_YYYYMMDD_HHMMSS.tndb`。同一秒內有第二份時加上 `_2`、`_3`…。
//! 備份放在使用者選擇的資料夾底下的 `backups/` 子資料夾。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use chrono::NaiveDateTime;

use crate::tndb::convert;

/// 備份檔名的開頭
pub const PREFIX: &str = "TheraNotes_backup_";

/// 備份放在所選資料夾底下的這個子資料夾
pub const SUBDIR: &str = "backups";

/// 預設保留份數
pub const DEFAULT_KEEP_COUNT: u32 = 7;

/// 保留份數的範圍
pub const MIN_KEEP_COUNT: u32 = 1;
pub const MAX_KEEP_COUNT: u32 = 100;

const TIMESTAMP_FORMAT: &str = "%Y%m%d_%H%M%S";

/// 一份備份檔
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupFile {
    pub path: PathBuf,
    pub created: NaiveDateTime,
    /// 同一秒內的第幾份（1 起算）
    pub sequence: u32,
    pub size: u64,
}

/// 備份資料夾的概況
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Summary {
    pub count: usize,
    pub total_bytes: u64,
}

/// 把使用者設定的份數限制在允許範圍內
pub fn clamp_keep_count(keep: u32) -> u32 {
    keep.clamp(MIN_KEEP_COUNT, MAX_KEEP_COUNT)
}

/// 解析備份檔名，回傳建立時間與序號；不是備份檔時回傳 `None`
pub fn parse_name(file_name: &str) -> Option<(NaiveDateTime, u32)> {
    let rest = file_name.strip_prefix(PREFIX)?;
    let stem = rest
        .strip_suffix(".tndb")
        .or_else(|| rest.strip_suffix(".db"))?;
    // YYYYMMDD_HHMMSS 共 15 個字元，之後可能接 _序號
    if stem.len() < 15 || !stem.is_char_boundary(15) {
        return None;
    }
    let (timestamp, suffix) = stem.split_at(15);
    let created = NaiveDateTime::parse_from_str(timestamp, TIMESTAMP_FORMAT).ok()?;
    let sequence = if suffix.is_empty() {
        1
    } else {
        let digits = suffix.strip_prefix('_')?;
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        digits.parse().ok().filter(|n| *n >= 2)?
    };
    Some((created, sequence))
}

/// 列出資料夾內的備份檔，新的在前
pub fn list(backups_dir: &Path) -> io::Result<Vec<BackupFile>> {
    let entries = match fs::read_dir(backups_dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut backups = Vec::new();
    for entry in entries {
        let entry = entry?;
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let Some((created, sequence)) = parse_name(&name) else {
            continue;
        };
        let metadata = entry.metadata()?;
        if !metadata.is_file() {
            continue;
        }
        backups.push(BackupFile {
            path: entry.path(),
            created,
            sequence,
            size: metadata.len(),
        });
    }
    backups.sort_by(|a, b| (b.created, b.sequence, &b.path).cmp(&(a.created, a.sequence, &a.path)));
    Ok(backups)
}

/// 備份份數與總大小
pub fn summary(backups_dir: &Path) -> io::Result<Summary> {
    let backups = list(backups_dir)?;
    Ok(Summary {
        count: backups.len(),
        total_bytes: backups.iter().map(|b| b.size).sum(),
    })
}

/// 只留最新的 `keep` 份，其餘刪除，回傳刪掉的檔案。`keep` 至少視為 1。
pub fn prune(backups_dir: &Path, keep: u32) -> io::Result<Vec<PathBuf>> {
    let keep = clamp_keep_count(keep) as usize;
    let mut removed = Vec::new();
    for backup in list(backups_dir)?.into_iter().skip(keep) {
        fs::remove_file(&backup.path)?;
        removed.push(backup.path);
    }
    Ok(removed)
}

/// 為 `db` 建一份備份，放進 `backups_dir`（不存在時建立），回傳備份檔的位置。
///
/// 以寫暫存檔、落盤、逐位元組比對、改名的方式完成，途中失敗不會留下不完整的備份。
/// 呼叫端要確保複製期間沒有寫入資料庫（例如持有資料庫連線的鎖）。
pub fn create(db: &Path, backups_dir: &Path, now: NaiveDateTime) -> io::Result<PathBuf> {
    fs::create_dir_all(backups_dir)?;
    let extension = if convert::has_tndb_extension(db) {
        "tndb"
    } else {
        "db"
    };
    let timestamp = now.format(TIMESTAMP_FORMAT).to_string();
    let mut sequence = 1;
    let path = loop {
        let name = if sequence == 1 {
            format!("{PREFIX}{timestamp}.{extension}")
        } else {
            format!("{PREFIX}{timestamp}_{sequence}.{extension}")
        };
        let candidate = backups_dir.join(name);
        if !candidate.exists() {
            break candidate;
        }
        sequence += 1;
    };
    convert::copy_verified(db, &path)?;
    Ok(path)
}
