//! 從檔案總管或 Finder 開啟的 `.tndb`：由啟動參數找出檔案，並判斷能不能直接當成資料庫使用。
//!
//! 開啟後，資料庫位置會改成這個檔案，之後的紀錄都寫在裡面。所以不適合長期使用的檔案
//! （備份、暫存資料夾裡的檔案、不能寫入的位置）不直接開啟，由介面說明。

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use crate::backups;
use crate::tndb::{convert, header::HEADER_SIZE};
use crate::upgrade;

/// 不能直接開啟的原因
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// 檔案不在，可能已移動或刪除
    NotFound,
    /// 不是 `.tndb` 資料庫，或內容損毀
    NotADatabase,
    /// 備份檔。直接使用會把新的紀錄寫進備份，應改用還原
    Backup,
    /// 升級沒有完成時留下的檔案，下次升級會被移除
    UnfinishedUpgrade,
    /// 在暫存資料夾裡，例如直接從壓縮檔或郵件附件開啟，之後會被系統清除
    Temporary,
    /// 讀不到內容，例如雲端硬碟的檔案還沒下載、網路中斷或沒有權限
    Unreadable,
    /// 檔案或所在的資料夾不能寫入
    NotWritable,
}

impl Refusal {
    /// 給介面的代碼
    pub fn code(self) -> &'static str {
        match self {
            Self::NotFound => "NOT_FOUND",
            Self::NotADatabase => "NOT_A_DATABASE",
            Self::Backup => "BACKUP",
            Self::UnfinishedUpgrade => "UNFINISHED_UPGRADE",
            Self::Temporary => "TEMPORARY",
            Self::Unreadable => "UNREADABLE",
            Self::NotWritable => "NOT_WRITABLE",
        }
    }
}

/// 啟動參數裡的第一個 `.tndb` 檔案（第一個參數是程式本身，略過）。
/// 相對路徑以 `cwd` 為準。只認得 `.tndb`，舊版的 `.db` 是很多程式共用的副檔名。
pub fn from_args<S: Into<OsString>>(
    args: impl IntoIterator<Item = S>,
    cwd: &Path,
) -> Option<PathBuf> {
    args.into_iter()
        .skip(1)
        .map(|arg| PathBuf::from(arg.into()))
        .find(|path| convert::has_tndb_extension(path))
        .map(|path| cwd.join(path))
}

/// 檢查檔案能不能直接當成資料庫使用。不需要密碼，也不會改動檔案。
/// `temp_dir` 是系統的暫存資料夾。
pub fn check(path: &Path, temp_dir: &Path) -> Result<(), Refusal> {
    let metadata = fs::metadata(path).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => Refusal::NotFound,
        _ => Refusal::Unreadable,
    })?;
    if !metadata.is_file() || !convert::has_tndb_extension(path) {
        return Err(Refusal::NotADatabase);
    }
    if upgrade::is_staging_file(path) {
        return Err(Refusal::UnfinishedUpgrade);
    }
    if is_backup(path) {
        return Err(Refusal::Backup);
    }
    if metadata.len() <= HEADER_SIZE as u64 {
        return Err(Refusal::NotADatabase);
    }
    match convert::is_tndb_file(path) {
        Ok(true) => {}
        Ok(false) => return Err(Refusal::NotADatabase),
        Err(_) => return Err(Refusal::Unreadable),
    }
    if is_temporary(path, temp_dir) {
        return Err(Refusal::Temporary);
    }
    if !is_writable(path) {
        return Err(Refusal::NotWritable);
    }
    Ok(())
}

/// 兩個路徑是不是同一個檔案。有些網路或雲端磁碟查不到實際位置，這時只比對路徑。
pub fn is_same(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b && a.exists(),
    }
}

/// 檔名是不是 TheraNotes 建立的備份：一般備份、還原前與升級前保留的資料。
/// 只看開頭，複製時加上「(1)」或「複本」的也認得。
pub fn is_backup(path: &Path) -> bool {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    [backups::PREFIX, backups::BEFORE_RESTORE_PREFIX]
        .iter()
        .any(|prefix| name.starts_with(&prefix.to_lowercase()))
        || name.contains(upgrade::BACKUP_MARK)
}

/// 郵件程式與瀏覽器放附件的暫存位置，不在系統的暫存資料夾底下
const TEMPORARY_FOLDERS: [&str; 3] = ["inetcache", "temporary internet files", "mail downloads"];

fn is_temporary(path: &Path, temp_dir: &Path) -> bool {
    let real = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let temp = fs::canonicalize(temp_dir).unwrap_or_else(|_| temp_dir.to_path_buf());
    real.starts_with(temp)
        || real.components().any(|part| {
            let name = part.as_os_str().to_string_lossy().to_lowercase();
            TEMPORARY_FOLDERS.contains(&name.as_str())
        })
}

/// 檔案與所在的資料夾都要能寫入：使用時會在旁邊建立暫存檔
fn is_writable(path: &Path) -> bool {
    if OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .is_err()
    {
        return false;
    }
    let Some(folder) = path.parent() else {
        return false;
    };
    let probe = folder.join(format!(".theranotes-write-test-{}", std::process::id()));
    let created = OpenOptions::new().write(true).create_new(true).open(&probe);
    let _ = fs::remove_file(&probe);
    created.is_ok()
}
