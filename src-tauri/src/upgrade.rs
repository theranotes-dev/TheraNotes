//! 升級安全網：動到既有資料庫的結構之前先留一份完整備份，失敗時資料庫維持升級前的樣子。
//!
//! - v1.6.x 的 `.db` 升級時，原檔原封不動留在原處，本身就是備份（見 `tndb::convert`）。
//! - 已經是 `.tndb` 的資料庫要升級結構時，先在同一個資料夾複製一份
//!   `<檔名>.before-upgrade-v<舊版本>.tndb`，複製後逐位元組比對，確定無誤才開始。
//! - 遷移本身在單一交易內進行（見 `migrations`），任何一步失敗都整體退回。
use crate::migrations::{self, MigrationError, CURRENT_SCHEMA_VERSION};
use crate::tndb::convert;
use rusqlite::Connection;
use std::fmt;
use std::path::{Path, PathBuf};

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

/// 升級前備份的路徑：與資料庫同資料夾，`TheraNotes.before-upgrade-v8.tndb` 這樣的檔名。
pub fn backup_path(db: &Path, from_version: u32) -> PathBuf {
    let stem = db.file_stem().unwrap_or_default().to_string_lossy();
    let extension = db
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_else(|| "tndb".to_string());
    db.with_file_name(format!("{stem}.before-upgrade-v{from_version}.{extension}"))
}

/// 升級沒有完成的原因。任何一種情況下，資料庫的內容都與升級前相同。
#[derive(Debug)]
pub enum UpgradeFailure {
    /// 資料庫是由較新版本的程式建立的。
    NewerThanApp,
    /// 無法建立升級前的備份，所以沒有開始升級。
    Backup(std::io::Error),
    /// 升級途中失敗，已整體退回。`backup` 是升級前備份的位置（有做的話）。
    Migration {
        error: MigrationError,
        backup: Option<PathBuf>,
    },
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
        }
    }
}

impl std::error::Error for UpgradeFailure {}

/// 把資料庫升級到最新結構。回傳升級前備份的路徑；沒有做備份（不需要升級，或
/// `make_backup` 為 `false`）時回傳 `None`。
///
/// `make_backup` 為 `false` 用於剛由 `.db` 轉換出來的 `.tndb`：原本的 `.db` 就是備份。
/// `fail_after` 只供測試模擬失敗，正式流程傳 `None`。
pub fn migrate_with_backup(
    conn: &Connection,
    db_path: &Path,
    make_backup: bool,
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
    if make_backup {
        if let Some(from_version) = pending_upgrade(conn).map_err(as_migration)? {
            let path = backup_path(db_path, from_version);
            convert::copy_verified(db_path, &path).map_err(UpgradeFailure::Backup)?;
            backup = Some(path);
        }
    }

    match migrations::run_migrations_until(conn, fail_after) {
        Ok(()) => Ok(backup),
        Err(error) => Err(UpgradeFailure::Migration { error, backup }),
    }
}
