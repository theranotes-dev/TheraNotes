//! 從備份檔還原資料庫。
//!
//! 順序：檢查備份檔 → 把內容準備到資料庫旁的暫存檔並比對 → 備份目前的資料 →
//! 關閉連線、換上準備好的檔案。最後一步之前失敗，目前的資料庫都不會被動到。

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use chrono::NaiveDateTime;
use rusqlite::{Connection, ErrorCode};

use crate::backups;
use crate::tndb::convert;
use crate::tndb::header::HEADER_SIZE;
use crate::tndb::recovery;
use crate::tndb::vfs;

/// SQLCipher 4 預設的頁大小，資料庫的長度一定是它的倍數
const PAGE_SIZE: u64 = 4096;

/// 未加密的 SQLite 檔案開頭
const PLAIN_SQLITE: &[u8] = b"SQLite format 3\0";

#[derive(Debug)]
pub enum RestoreError {
    /// 找不到所選的檔案
    NotFound,
    /// 不是 TheraNotes 的資料庫，或檔案不完整
    NotABackup,
    /// 選到的就是目前使用中的資料庫
    IsCurrent,
    /// 資料庫所在的資料夾不在，也不能改放在預設的位置
    FolderMissing,
    Io(io::Error),
}

impl RestoreError {
    /// 給前端對應文字用的代碼
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotFound => "BACKUP_NOT_FOUND",
            Self::NotABackup => "NOT_A_BACKUP",
            Self::IsCurrent => "BACKUP_IS_CURRENT",
            Self::FolderMissing => "DATABASE_FOLDER_MISSING",
            Self::Io(_) => "RESTORE_FAILED",
        }
    }
}

impl fmt::Display for RestoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => write!(f, "找不到備份檔"),
            Self::NotABackup => write!(f, "不是 TheraNotes 的資料庫檔案，或檔案不完整"),
            Self::IsCurrent => write!(f, "所選檔案是目前使用中的資料庫"),
            Self::FolderMissing => write!(f, "找不到資料庫所在的資料夾"),
            Self::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for RestoreError {}

impl From<io::Error> for RestoreError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// 還原後的資料庫要放在哪裡，一律是 `.tndb`。
///
/// 通常就是目前的位置。所在的資料夾不在（例如外接硬碟損壞）而且還沒登入時，改放在預設的
/// 資料夾；那裡已有資料庫就不擅自取代，請使用者先指定位置。登入中資料夾才不見的話，
/// 目前的資料還沒有備份，也不改放別處。
pub fn destination(
    current: &Path,
    signed_in: bool,
    default_dir: &Path,
) -> Result<PathBuf, RestoreError> {
    if current.parent().is_some_and(Path::is_dir) {
        return Ok(current.with_extension("tndb"));
    }
    if signed_in || convert::locate(default_dir).exists() {
        return Err(RestoreError::FolderMissing);
    }
    Ok(default_dir.join(convert::FILE_NAME))
}

/// 不需要密碼就能做的檢查：檔案存在、是資料庫、長度完整，而且不是目前的資料庫。
pub fn check(backup: &Path, current: &Path) -> Result<(), RestoreError> {
    let metadata = match fs::metadata(backup) {
        Ok(metadata) => metadata,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(RestoreError::NotFound),
        Err(e) => return Err(e.into()),
    };
    if !metadata.is_file() {
        return Err(RestoreError::NotABackup);
    }
    if let (Ok(a), Ok(b)) = (fs::canonicalize(backup), fs::canonicalize(current)) {
        if a == b {
            return Err(RestoreError::IsCurrent);
        }
    }
    let body = if convert::is_tndb_file(backup)? {
        recovery::read_header_file(backup).map_err(|_| RestoreError::NotABackup)?;
        metadata.len().saturating_sub(HEADER_SIZE as u64)
    } else {
        if starts_with(backup, PLAIN_SQLITE)? {
            return Err(RestoreError::NotABackup);
        }
        metadata.len()
    };
    // 複製到一半或下載不完整的檔案，長度通常不是整頁
    if body == 0 || body % PAGE_SIZE != 0 {
        return Err(RestoreError::NotABackup);
    }
    Ok(())
}

fn starts_with(path: &Path, prefix: &[u8]) -> io::Result<bool> {
    use std::io::Read;
    let mut start = Vec::with_capacity(prefix.len());
    fs::File::open(path)?
        .take(prefix.len() as u64)
        .read_to_end(&mut start)?;
    Ok(start == prefix)
}

/// 備份檔的時間：依檔名；檔名不是備份的格式時用檔案的修改時間。
pub fn created_at(backup: &Path) -> Option<NaiveDateTime> {
    let from_name = backup
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(backups::time_in_name);
    from_name.or_else(|| {
        let modified = fs::metadata(backup).ok()?.modified().ok()?;
        Some(chrono::DateTime::<chrono::Local>::from(modified).naive_local())
    })
}

/// 備份內的個案數與紀錄數。
///
/// 備份是資料庫檔案的複本，密碼沒有改過的話金鑰也相同，所以用已登入的連線就能讀。
/// v1.6.x 的 `.db` 升級時內容原樣保留，所以升級前的備份也讀得到。
/// 讀不到（密碼改過，或是另一個資料庫）時回傳 `None`；金鑰正確但內容損毀時是
/// [`RestoreError::NotABackup`]。只讀取，不改動備份檔。
pub fn counts(conn: &Connection, backup: &Path) -> Result<Option<(i64, i64)>, RestoreError> {
    let vfs = if convert::is_tndb_file(backup)? {
        Some(vfs::VFS_NAME.to_string())
    } else {
        vfs::default_name()
    };
    let (Some(vfs), Some(path)) = (vfs, backup.to_str()) else {
        return Ok(None);
    };
    let uri = read_only_uri(path, &vfs);
    // 沒有指定 KEY 時，SQLCipher 以主資料庫的金鑰開啟附加的資料庫
    let result = conn
        .execute("ATTACH DATABASE ?1 AS picked_backup", [uri])
        .and_then(|_| {
            conn.query_row(
                "SELECT (SELECT COUNT(*) FROM picked_backup.cases),
                        (SELECT COUNT(*) FROM picked_backup.sessions)",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
        });
    // 附加失敗時沒有東西可以卸除，忽略即可
    let _ = conn.execute("DETACH DATABASE picked_backup", []);
    match result {
        Ok(counts) => Ok(Some(counts)),
        // 金鑰不同時是 NotADatabase；解得開卻讀不完整才是損毀
        Err(e) if e.sqlite_error_code() == Some(ErrorCode::DatabaseCorrupt) => {
            Err(RestoreError::NotABackup)
        }
        Err(_) => Ok(None),
    }
}

/// SQLite 的檔案網址，指定讀寫層並以唯讀開啟。
/// 路徑裡在網址中有意義的字元要跳脫；Windows 的 `C:\資料夾` 要寫成 `/C:/資料夾`。
fn read_only_uri(path: &str, vfs: &str) -> String {
    let path = if cfg!(windows) {
        let path = path.replace('\\', "/");
        if path.starts_with('/') {
            path
        } else {
            format!("/{path}")
        }
    } else {
        path.to_string()
    };
    let path = path
        .replace('%', "%25")
        .replace('?', "%3f")
        .replace('#', "%23");
    // 網路資料夾（//主機/…）前面要有空的主機名稱，SQLite 才不會把主機當成網址的一部分
    format!("file://{path}?mode=ro&vfs={vfs}")
}

/// 把備份的內容準備到資料庫旁的暫存檔，並與備份檔比對。v1.6.x 的 `.db` 會加上檔頭。
/// 此時還沒有動到目前的資料庫。
pub fn stage(backup: &Path, target: &Path) -> io::Result<PathBuf> {
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(".restoring");
    let staged = target.with_file_name(name);
    if convert::is_tndb_file(backup)? {
        convert::copy_verified(backup, &staged)?;
    } else {
        convert::db_to_tndb(backup, &staged)?;
    }
    Ok(staged)
}

/// 換上準備好的檔案。呼叫前要先關閉資料庫連線，並已備份目前的資料。
pub fn commit(staged: &Path, target: &Path) -> io::Result<()> {
    // 目前的資料庫若留有未完成寫入的日誌檔（已隨備份保留），換上新檔案前要移開，
    // 否則下次開啟時會把舊的內容寫進還原後的資料庫。換不上時要放回去，
    // 目前的資料庫還需要它才能回復成一致的內容
    let mut moved = Vec::new();
    let result = move_sidecars_away(target, &mut moved).and_then(|()| replace(staged, target));
    for (original, aside) in moved {
        let _ = match result {
            Ok(()) => fs::remove_file(&aside),
            Err(_) => fs::rename(&aside, &original),
        };
    }
    result
}

/// 把日誌檔改名移開，並記下（原本的位置，移到的位置）。
fn move_sidecars_away(target: &Path, moved: &mut Vec<(PathBuf, PathBuf)>) -> io::Result<()> {
    for sidecar in convert::sidecars(target) {
        let mut name = sidecar.file_name().unwrap_or_default().to_os_string();
        name.push(".replaced");
        let aside = sidecar.with_file_name(name);
        match fs::rename(&sidecar, &aside) {
            Ok(()) => moved.push((sidecar, aside)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// 以準備好的檔案取代 `target`
pub(crate) fn replace(staged: &Path, target: &Path) -> io::Result<()> {
    // Windows 上防毒軟體或索引服務可能短暫佔用檔案，稍等再試
    let mut attempt = 0;
    loop {
        match fs::rename(staged, target) {
            Ok(()) => return Ok(()),
            Err(e) if attempt >= 4 => return Err(e),
            Err(_) => {
                attempt += 1;
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
        }
    }
}
