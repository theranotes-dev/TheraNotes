//! 2.0.0-beta.2 以前放在資料庫旁邊 `system` 資料夾裡的設定檔，登入後移到新的位置再清掉。
//!
//! - `field_visibility.json`（表單欄位）移入資料庫（[`preferences::save_form_fields`]）。
//! - `backup_settings.json`（自動備份）移到這台電腦的程式資料夾（[`crate::device_settings`]）。
//! - `ui_state.json` 是舊版畫面的狀態，已經沒有用途。

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::Deserialize;
use serde_json::Value;

use crate::backup_settings::{BackupFailure, BackupSettings};
use crate::device_settings::{Database, DeviceSettings};
use crate::tndb::convert;
use crate::{open_file, preferences, upgrade};

const FOLDER: &str = "system";
const BACKUP_FILE: &str = "backup_settings.json";
const FIELDS_FILE: &str = "field_visibility.json";
const UI_STATE_FILE: &str = "ui_state.json";

/// 一個資料庫的備份紀錄
#[derive(Deserialize, Default)]
struct Record {
    #[serde(default)]
    last_backup_time: Option<String>,
    #[serde(default)]
    last_manual_backup_time: Option<String>,
    #[serde(default)]
    last_failure: Option<BackupFailure>,
    #[serde(default)]
    copy_of: Option<String>,
}

#[derive(Deserialize)]
struct BackupFile {
    #[serde(flatten)]
    settings: BackupSettings,
    /// 依識別碼分開的紀錄，2.0.0-beta 才有
    #[serde(default)]
    databases: BTreeMap<String, Record>,
}

/// 資料庫旁邊的舊設定檔
pub struct Legacy {
    /// 資料庫所在的資料夾
    folder: PathBuf,
}

impl Legacy {
    pub fn beside(database: &Path) -> Option<Self> {
        Some(Self {
            folder: database.parent()?.to_path_buf(),
        })
    }

    fn system(&self) -> PathBuf {
        self.folder.join(FOLDER)
    }

    fn backup_file(&self) -> Option<BackupFile> {
        // v1.6.0 以前直接放在資料庫旁邊
        [self.system(), self.folder.clone()]
            .iter()
            .find_map(|folder| {
                let content = fs::read_to_string(folder.join(BACKUP_FILE)).ok()?;
                serde_json::from_str(&content).ok()
            })
    }

    /// `id` 的備份設定與紀錄。沒有設定檔時是 `None`
    pub fn backup(&self, id: Option<&str>) -> Option<BackupSettings> {
        let BackupFile {
            mut settings,
            mut databases,
        } = self.backup_file()?;
        // 還沒分開記的設定檔（2.0 以前）只有一個資料庫，直接沿用
        if let (Some(id), false) = (id, databases.is_empty()) {
            let record = databases.remove(id).unwrap_or_default();
            settings.last_backup_time = record.last_backup_time;
            settings.last_manual_backup_time = record.last_manual_backup_time;
            settings.last_failure = record.last_failure;
            settings.copy_of = record.copy_of;
        }
        // 沒有選過位置時，舊版記的是資料庫所在的資料夾，改用新的預設位置
        if settings.chosen_folder() == Some(self.folder.as_path()) {
            settings.backup_dir = None;
        }
        Some(settings)
    }

    pub(crate) fn has_separate_records(&self) -> bool {
        self.backup_file()
            .is_some_and(|file| !file.databases.is_empty())
    }

    pub(crate) fn form_fields(&self) -> Option<Value> {
        read_fields(&self.system().join(FIELDS_FILE))
    }

    /// 刪除舊的設定檔；資料夾裡沒有別的東西時一併刪除。只刪程式自己建立的檔案
    fn remove(&self) -> io::Result<()> {
        let system = self.system();
        for name in [BACKUP_FILE, FIELDS_FILE, UI_STATE_FILE] {
            for name in [name.to_owned(), format!("{name}.tmp")] {
                ignore_missing(fs::remove_file(system.join(name)))?;
            }
        }
        // 用 Finder 打開過的資料夾會多出這個檔案，只剩它時視為空的
        let left: Vec<_> = fs::read_dir(&system)?
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect::<io::Result<_>>()?;
        if left.iter().any(|name| name != ".DS_Store") {
            return Ok(());
        }
        for name in left {
            ignore_missing(fs::remove_file(system.join(name)))?;
        }
        fs::remove_dir(&system)
    }
}

fn ignore_missing(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn read_fields(path: &Path) -> Option<Value> {
    let content = fs::read_to_string(path).ok()?;
    serde_json::from_str::<Value>(&content)
        .ok()
        .filter(Value::is_object)
}

/// 資料夾裡的其他資料庫
struct Neighbours {
    databases: Vec<Database>,
    /// 還有會用到舊設定檔的：v1.6.x 的 `.db`，或讀不到識別碼的檔案
    need_legacy: bool,
}

fn neighbours(database: &Database) -> io::Result<Neighbours> {
    let mut found = Neighbours {
        databases: Vec::new(),
        need_legacy: false,
    };
    let Some(folder) = database.path.parent() else {
        return Ok(found);
    };
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        let is_legacy_db = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("db"));
        if is_legacy_db {
            found.need_legacy = true;
        }
        if !convert::has_tndb_extension(&path)
            || !path.is_file()
            || upgrade::is_staging_file(&path)
            || open_file::is_backup(&path)
            || open_file::is_same(&path, &database.path)
        {
            continue;
        }
        let other = Database::at(&path);
        if other.id.is_some() {
            found.databases.push(other);
        } else {
            found.need_legacy = true;
        }
    }
    Ok(found)
}

/// 登入後把舊的設定移到新的位置，確認寫入後清掉舊的設定檔。沒有舊的設定檔時什麼都不做。
///
/// 任何一步失敗時舊的設定檔都還在，下次登入再試。v1.6.x 的 `.db` 還留在旁邊時也不清掉：
/// 使用者可能還會用舊版開啟它，少了設定檔，舊版的自動備份會不知不覺停用。
///
/// `older_fields` 是 v1.6.0 以前存放表單欄位設定的檔案。
pub fn settle(
    device: &DeviceSettings,
    conn: &Connection,
    database: &Database,
    older_fields: &Path,
) -> io::Result<()> {
    let Some(legacy) = Legacy::beside(&database.path) else {
        return Ok(());
    };
    let has_folder = legacy.system().is_dir();
    let others = if has_folder {
        neighbours(database)?
    } else {
        Neighbours {
            databases: Vec::new(),
            need_legacy: false,
        }
    };
    let fields = device.take_over(database, &legacy, &others.databases)?;
    if preferences::load_form_fields(conn).is_none() {
        if let Some(fields) = fields.or_else(|| read_fields(older_fields)) {
            preferences::save_form_fields(conn, &fields).map_err(io::Error::other)?;
            if preferences::load_form_fields(conn).as_ref() != Some(&fields) {
                return Err(io::Error::other("表單欄位設定沒有存入資料庫"));
            }
        }
    }
    if has_folder && !others.need_legacy {
        legacy.remove()?;
    }
    Ok(())
}
