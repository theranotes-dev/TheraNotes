//! 升級安全網：動到既有資料庫的結構之前先留一份完整備份，失敗時資料庫維持升級前的樣子。
//!
//! - v1.6.x 的 `.db` 升級時，原檔原封不動留在原處，本身就是備份（見 `tndb::convert`）。
//! - 已經是 `.tndb` 的資料庫要升級結構時，先在備份的資料夾複製一份
//!   `<檔名>.before-upgrade-v<舊版本>.tndb`，複製後逐位元組比對，確定無誤才開始。
//! - 遷移本身在單一交易內進行（見 `migrations`），任何一步失敗都整體退回。
//! - `.db` 的轉換與遷移都在另一個檔名（`TheraNotes.upgrading.tndb`）進行，全部完成才改名成
//!   `TheraNotes.tndb`（見 [`upgrade_legacy`]）。無論在哪一步失敗、斷電或被強制關閉，下次開啟時
//!   看到的都還是原本的 `.db`，使用者可以繼續用舊版，之後再升級時也會從最新的內容開始。
use crate::migrations::{self, MigrationError, CURRENT_SCHEMA_VERSION};
use crate::restore;
use crate::tndb::{convert, maintenance};
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::{fmt, fs, io};

/// 這個資料庫是否已有資料且結構比程式舊。回傳目前的版本；不需要升級時回傳 `None`。
///
/// 全新、還沒有任何資料表的資料庫不算（建立結構不會動到任何既有資料）。
pub fn pending_upgrade(conn: &Connection) -> Result<Option<u32>, MigrationError> {
    let version = migrations::get_db_version(conn)?;
    if version >= CURRENT_SCHEMA_VERSION {
        return Ok(None);
    }
    let has_data: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'cases'",
        [],
        |row| row.get(0),
    )?;
    Ok((has_data > 0).then_some(version))
}

/// 升級前的備份，檔名裡都有這一段（後面接版本號）
pub const BACKUP_MARK: &str = ".before-upgrade-v";

/// 升級前備份可用的檔名，依序嘗試：`TheraNotes.before-upgrade-v8.tndb`，已經有同名的檔案時
/// 加上 `-2`、`-3`…
fn backup_names(db: &Path, from_version: u32) -> impl Iterator<Item = String> {
    let stem = db.file_stem().unwrap_or_default().to_string_lossy();
    let extension = db
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_else(|| "tndb".to_string());
    let name = format!("{stem}{BACKUP_MARK}{from_version}");
    std::iter::once(format!("{name}.{extension}"))
        .chain((2u32..).map(move |n| format!("{name}-{n}.{extension}")))
}

/// 在 `folder` 留一份升級前的備份。先前保留的資料不會被蓋掉；內容相同的已經有了
/// （上次升級沒有完成）就不再複製一次。
fn keep_copy(db: &Path, folder: &Path, from_version: u32) -> io::Result<PathBuf> {
    for name in backup_names(db, from_version) {
        let path = folder.join(name);
        if !path.exists() {
            convert::copy_verified(db, &path)?;
            return Ok(path);
        }
        if path.is_file() && convert::is_identical(db, &path)? {
            return Ok(path);
        }
    }
    unreachable!("序號不會用完")
}

/// 在第一個放得進去的資料夾留一份升級前的備份，都不行時回傳最後的錯誤
fn keep_copy_in(db: &Path, folders: &[PathBuf], from_version: u32) -> io::Result<PathBuf> {
    let mut last = io::Error::from(io::ErrorKind::NotFound);
    for folder in folders {
        match keep_copy(db, folder, from_version) {
            Ok(path) => return Ok(path),
            Err(error) => {
                eprintln!("無法將升級前的備份放在 {}: {error}", folder.display());
                last = error;
            }
        }
    }
    Err(last)
}

/// 升級沒有完成的原因。任何一種情況下，資料庫的內容都與升級前相同。
#[derive(Debug)]
pub enum UpgradeFailure {
    /// 資料庫是由較新版本的程式建立的。
    NewerThanApp,
    /// 無法建立升級前的備份，所以沒有開始升級。
    Backup(io::Error),
    /// 升級途中失敗，已整體退回。`backup` 是升級前備份的位置（有做的話）。
    Migration {
        error: MigrationError,
        backup: Option<PathBuf>,
    },
    /// v1.6.x 的 `.db` 沒有轉換成功。`original` 沒有更動。
    Conversion {
        error: convert::UpgradeError,
        original: PathBuf,
    },
}

/// 密碼不正確
pub const WRONG_PASSWORD: &str = "WRONG_PASSWORD";
/// 資料庫是由較新版本的程式建立的
pub const NEWER_THAN_APP: &str = "DB_NEWER_THAN_APP";
/// 磁碟空間不足，沒有升級
pub const UPGRADE_DISK_FULL: &str = "UPGRADE_DISK_FULL";
/// 其他原因沒有升級
pub const UPGRADE_FAILED: &str = "UPGRADE_FAILED";

/// 升級時讀寫檔案失敗的代碼
fn io_failure_code(error: &io::Error) -> &'static str {
    match error.kind() {
        io::ErrorKind::StorageFull => UPGRADE_DISK_FULL,
        _ => UPGRADE_FAILED,
    }
}

impl UpgradeFailure {
    /// 給前端對應文字用的代碼
    pub fn code(&self) -> &'static str {
        match self {
            Self::NewerThanApp => NEWER_THAN_APP,
            Self::Backup(error) => io_failure_code(error),
            Self::Migration {
                error: MigrationError::DatabaseError(rusqlite::Error::SqliteFailure(failure, _)),
                ..
            } if failure.code == rusqlite::ErrorCode::DiskFull => UPGRADE_DISK_FULL,
            Self::Conversion {
                error: convert::UpgradeError::WrongPasswordOrCorrupt,
                ..
            } => WRONG_PASSWORD,
            Self::Conversion {
                error: convert::UpgradeError::Io(error),
                ..
            } => io_failure_code(error),
            Self::Migration { .. } | Self::Conversion { .. } => UPGRADE_FAILED,
        }
    }

    /// 升級前的資料保留在哪裡（有另外保留的話）
    pub fn kept(&self) -> Option<&Path> {
        match self {
            Self::Migration { backup, .. } => backup.as_deref(),
            Self::Conversion { original, .. } => Some(original),
            Self::NewerThanApp | Self::Backup(_) => None,
        }
    }

    /// 系統回報的原因，供回報問題時使用
    pub fn detail(&self) -> Option<String> {
        match self {
            Self::NewerThanApp => None,
            Self::Backup(error) => Some(error.to_string()),
            Self::Migration { error, .. } => Some(error.to_string()),
            Self::Conversion { error, .. } => error.detail(),
        }
    }
}

impl fmt::Display for UpgradeFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NewerThanApp => write!(
                f,
                "此資料庫由較新版本的 TheraNotes 建立，請將 TheraNotes 更新至最新版本後再開啟。"
            ),
            Self::Backup(e) => write!(
                f,
                "無法建立升級前的備份，因此尚未升級，資料沒有任何變動。\
                 請確認磁碟空間足夠後再試一次。（詳細資訊：{e}）"
            ),
            Self::Migration { error, backup } => {
                write!(
                    f,
                    "升級資料庫時發生問題，資料已回到升級前的狀態，內容沒有任何變動。\
                     請重新啟動 TheraNotes 後再試一次。"
                )?;
                if let Some(path) = backup {
                    write!(f, "升級前的備份位於 {}。", path.display())?;
                }
                write!(f, "（詳細資訊：{error}）")
            }
            Self::Conversion { error, .. } => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for UpgradeFailure {}

/// 把資料庫升級到最新結構。回傳升級前備份的路徑；沒有做備份（不需要升級，或
/// `backup_folders` 為 `None`）時回傳 `None`。
///
/// 需要升級時才呼叫 `backup_folders`，取得可以放備份的資料夾，依序嘗試；都放不進去就不升級。
/// `None` 用於剛由 `.db` 轉換出來的 `.tndb`：原本的 `.db` 就是備份。
/// `fail_after` 只供測試模擬失敗，正式流程傳 `None`。
pub fn migrate_with_backup(
    conn: &Connection,
    db_path: &Path,
    backup_folders: Option<&dyn Fn() -> Vec<PathBuf>>,
    fail_after: Option<u32>,
) -> Result<Option<PathBuf>, UpgradeFailure> {
    let as_migration = |error| UpgradeFailure::Migration {
        error,
        backup: None,
    };
    let version = migrations::get_db_version(conn).map_err(as_migration)?;
    if version > CURRENT_SCHEMA_VERSION {
        return Err(UpgradeFailure::NewerThanApp);
    }

    let mut backup = None;
    if let Some(backup_folders) = backup_folders {
        if let Some(from_version) = pending_upgrade(conn).map_err(as_migration)? {
            let path = keep_copy_in(db_path, &backup_folders(), from_version)
                .map_err(UpgradeFailure::Backup)?;
            backup = Some(path);
        }
    }

    match migrations::run_migrations_until(conn, fail_after) {
        Ok(()) => Ok(backup),
        Err(error) => Err(UpgradeFailure::Migration { error, backup }),
    }
}

/// `.db` 升級期間使用的檔名。開啟程式時不會使用這個檔案（見 `convert::locate`），留著也沒有影響。
pub fn staging_path(original: &Path) -> PathBuf {
    original.with_extension("upgrading.tndb")
}

/// 是否為 [`staging_path`] 的檔案。下次升級時會被移除，所以不能讓使用者選來當資料庫。
pub fn is_staging_file(path: &Path) -> bool {
    path.file_name().is_some_and(|name| {
        name.to_string_lossy()
            .to_lowercase()
            .ends_with(".upgrading.tndb")
    })
}

/// 移除上一次沒有完成的升級留下的檔案
fn discard_staged(staged: &Path) -> io::Result<()> {
    remove_files(
        [staged.to_path_buf()]
            .into_iter()
            .chain(convert::sidecars(staged)),
    )
}

/// 刪除檔案，不存在的略過
fn remove_files(paths: impl IntoIterator<Item = PathBuf>) -> io::Result<()> {
    for path in paths {
        match fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// 把 v1.6.x 的 `.db` 升級成同資料夾、同檔名的 `.tndb`，包含升級到最新的結構，回傳新檔的路徑。
///
/// 轉換與升級都在 [`staging_path`] 進行，改名成 `.tndb` 是最後一步。`.tndb` 一旦存在，之後就只會
/// 使用它；若讓沒升級完的檔案先佔用這個檔名，使用者回到舊版寫進 `.db` 的紀錄就會被略過。
///
/// `original` 從頭到尾沒有更動。旁邊已經有 `.tndb` 時視為升級過，直接回傳它。
/// `fail_after` 只供測試模擬失敗，正式流程傳 `None`。
pub fn upgrade_legacy(
    original: &Path,
    password: &str,
    fail_after: Option<u32>,
) -> Result<PathBuf, UpgradeFailure> {
    let target = original.with_extension("tndb");
    if target.exists() {
        return Ok(target);
    }
    let staged = staging_path(original);
    let result = build_staged(original, &staged, password, fail_after).and_then(|()| {
        put_in_place(&staged, &target).map_err(|e| UpgradeFailure::Conversion {
            error: convert::UpgradeError::Io(e),
            original: original.to_path_buf(),
        })
    });
    if let Err(failure) = result {
        // 移除不了也沒有關係，下次升級前會再移除一次
        if let Err(e) = discard_staged(&staged) {
            eprintln!("無法移除未完成升級的檔案：{e}");
        }
        return Err(failure);
    }
    convert::sync_parent_dir(&target);
    Ok(target)
}

/// 升級完成的檔案改名成 `target`
fn put_in_place(staged: &Path, target: &Path) -> io::Result<()> {
    // 升級的期間可能有別的 .tndb 出現（例如資料夾與另一台電腦同步），不能蓋掉它
    if target.exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            convert::DATABASE_ALREADY_EXISTS,
        ));
    }
    // 沒有對應資料庫的日誌檔是以前留下的，SQLite 會把它的內容寫進新的檔案
    remove_files(convert::sidecars(target))?;
    restore::replace(staged, target)
}

/// 把 `original` 轉換並升級到 `staged`，完成時檔案已關閉、內容已寫入磁碟。
pub fn build_staged(
    original: &Path,
    staged: &Path,
    password: &str,
    fail_after: Option<u32>,
) -> Result<(), UpgradeFailure> {
    let conversion = |error| UpgradeFailure::Conversion {
        error,
        original: original.to_path_buf(),
    };
    // 舊的日誌檔若留著，SQLite 會把它的內容寫進新的檔案，所以一定要先移除
    discard_staged(staged).map_err(|e| conversion(convert::UpgradeError::Io(e)))?;
    convert::convert_legacy(original, staged, password).map_err(conversion)?;

    let conn = crate::tndb::open_existing(staged, password)
        .map_err(|e| conversion(convert::UpgradeError::Verify(e)))?;
    // 切換為漸進式回收要重寫整個檔案，趁還沒開始使用時做。失敗不影響使用，之後登入時會再試
    if let Err(e) = maintenance::ensure_incremental(&conn) {
        eprintln!("設定漸進式回收失敗（不影響使用）: {e}");
    }
    migrate_with_backup(&conn, staged, None, fail_after).map_err(|failure| match failure {
        UpgradeFailure::Migration { error, .. } => UpgradeFailure::Migration {
            error,
            backup: Some(original.to_path_buf()),
        },
        other => other,
    })?;
    // 要完全關閉、寫入都已完成才能改名
    conn.close()
        .map_err(|(_, e)| conversion(convert::UpgradeError::Database(e)))?;
    convert::ensure_no_pending_writes(staged).map_err(|e| conversion(convert::UpgradeError::Io(e)))
}
