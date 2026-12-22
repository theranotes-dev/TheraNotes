//! 自動備份的設定檔（`system/backup_settings.json`），以及判斷現在是否該備份。
//!
//! 設定頁只能改 [`BackupChoices`] 的項目；上次備份的時間與失敗紀錄由程式自己記，
//! 不接受前端傳來的值，免得畫面開著的期間被舊的內容蓋掉。
//!
//! 同一個資料夾可以有好幾個資料庫，共用這個設定檔：選擇是共用的，時間與失敗紀錄則依
//! 資料庫的識別碼（`convert::database_id`）分開記，否則其中一個備份過，另一個就會被略過。

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::{DateTime, TimeZone};
use serde::{Deserialize, Serialize};

use crate::backups::{clamp_keep_count, DEFAULT_KEEP_COUNT};

pub const FILE_NAME: &str = "backup_settings.json";

/// 可以選的備份頻率
pub const FREQUENCIES: [&str; 4] = ["on_startup", "on_exit", "daily", "weekly"];

/// 最近一次沒有完成的自動備份
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct BackupFailure {
    /// RFC 3339 的時間
    pub at: String,
    pub detail: String,
}

/// 一個資料庫的備份紀錄
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct BackupRecord {
    #[serde(default)]
    pub last_backup_time: Option<String>,
    #[serde(default)]
    pub last_manual_backup_time: Option<String>,
    #[serde(default)]
    pub last_failure: Option<BackupFailure>,
    /// 見 [`BackupSettings::copy_of`]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_of: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct BackupSettings {
    pub enabled: bool,
    pub backup_dir: Option<String>,
    /// [`FREQUENCIES`] 之一
    pub frequency: String,
    /// v1.6.x 的「保留天數」，2.0 起不再使用，只為了讀得懂舊設定檔而保留
    #[serde(default = "default_keep_days")]
    pub keep_days: u32,
    /// 自動備份保留的份數。舊設定檔沒有這一項，讀入時套用預設值
    #[serde(default = "default_keep_count")]
    pub keep_count: u32,
    /// 上次自動備份的時間（RFC 3339），用來判斷下一次何時該備份
    pub last_backup_time: Option<String>,
    /// 上次手動備份的時間。與自動備份分開記，手動備份到別的地方時不會延後自動備份
    #[serde(default)]
    pub last_manual_backup_time: Option<String>,
    /// 自動備份沒有完成時記在這裡，下一次成功後清掉
    #[serde(default)]
    pub last_failure: Option<BackupFailure>,
    /// 目前的資料庫是另一個檔案的複本時，那個檔案的位置。兩者的識別碼相同，備份分辨不出
    /// 屬於哪一個，所以另一個檔案還在時不清理舊備份，見 [`BackupSettings::may_prune`]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_of: Option<String>,
    /// 各資料庫的紀錄，只存在檔案裡；讀出時已經把目前資料庫的紀錄放到上面三項
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub databases: BTreeMap<String, BackupRecord>,
}

fn default_keep_days() -> u32 {
    7
}

fn default_keep_count() -> u32 {
    DEFAULT_KEEP_COUNT
}

impl Default for BackupSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            backup_dir: None,
            frequency: "weekly".to_string(),
            keep_days: default_keep_days(),
            keep_count: default_keep_count(),
            last_backup_time: None,
            last_manual_backup_time: None,
            last_failure: None,
            copy_of: None,
            databases: BTreeMap::new(),
        }
    }
}

/// 使用者在設定頁可以改的項目
#[derive(Deserialize, Clone, Debug)]
pub struct BackupChoices {
    pub enabled: bool,
    pub backup_dir: Option<String>,
    pub frequency: String,
    pub keep_count: u32,
}

/// 讀設定檔；不存在或讀不懂時用預設值（未啟用）。時間與失敗紀錄是 `database` 的。
pub fn load(system_dir: &Path, database: Option<&str>) -> BackupSettings {
    let mut settings = load_file(system_dir);
    let mut databases = std::mem::take(&mut settings.databases);
    // 還沒分開記的設定檔（2.0 以前）只有一個資料庫，直接沿用
    if let (Some(id), false) = (database, databases.is_empty()) {
        let record = databases.remove(id).unwrap_or_default();
        settings.last_backup_time = record.last_backup_time;
        settings.last_manual_backup_time = record.last_manual_backup_time;
        settings.last_failure = record.last_failure;
        settings.copy_of = record.copy_of;
    }
    settings
}

fn load_file(system_dir: &Path) -> BackupSettings {
    fs::read_to_string(system_dir.join(FILE_NAME))
        .ok()
        .and_then(|content| serde_json::from_str(&content).ok())
        .unwrap_or_default()
}

/// 先寫到旁邊的暫存檔再換過去：寫到一半失敗時，原本的設定還在
fn save(system_dir: &Path, settings: &BackupSettings) -> io::Result<()> {
    let path = system_dir.join(FILE_NAME);
    let tmp = system_dir.join(format!("{FILE_NAME}.tmp"));
    let content = serde_json::to_string_pretty(settings)?;
    let result = fs::write(&tmp, content).and_then(|_| fs::rename(&tmp, &path));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// 讀出 `database` 的設定、修改再寫回。自動備份在背景執行，所以整段用同一把鎖，不會互相蓋掉。
pub fn update(
    system_dir: &Path,
    database: Option<&str>,
    change: impl FnOnce(&mut BackupSettings),
) -> io::Result<BackupSettings> {
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut databases = load_file(system_dir).databases;
    let mut settings = load(system_dir, database);
    change(&mut settings);
    if let Some(id) = database {
        let record = BackupRecord {
            last_backup_time: settings.last_backup_time.clone(),
            last_manual_backup_time: settings.last_manual_backup_time.clone(),
            last_failure: settings.last_failure.clone(),
            copy_of: settings.copy_of.clone(),
        };
        databases.insert(id.to_owned(), record);
    }
    settings.databases = databases;
    save(system_dir, &settings)?;
    settings.databases = BTreeMap::new();
    Ok(settings)
}

/// 設定檔還沒有分開記時，把現有的紀錄記為 `database` 的。改用另一個資料庫之前呼叫，
/// 另一個資料庫才不會被當成已經備份過。
pub fn claim_records(system_dir: &Path, database: &str) -> io::Result<()> {
    if system_dir.join(FILE_NAME).exists() && load_file(system_dir).databases.is_empty() {
        update(system_dir, Some(database), |_| {})?;
    }
    Ok(())
}

/// 改用了 `original` 的複本（兩個檔案都還在）：記下來，並視為還沒有備份過。
/// 沒有設定檔時不建立，那時自動備份本來就沒有開。
pub fn mark_copy(system_dir: &Path, database: &str, original: &Path) -> io::Result<()> {
    if system_dir.join(FILE_NAME).exists() {
        update(system_dir, Some(database), |settings| {
            settings.copy_of = Some(original.to_string_lossy().into_owned());
            settings.last_backup_time = None;
        })?;
    }
    Ok(())
}

/// 存入設定頁的選擇，時間等紀錄維持原樣。頻率不在清單內時不存，回傳錯誤。
pub fn apply_choices(
    system_dir: &Path,
    database: Option<&str>,
    choices: BackupChoices,
) -> io::Result<BackupSettings> {
    if !FREQUENCIES.contains(&choices.frequency.as_str()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("未知的備份頻率：{}", choices.frequency),
        ));
    }
    update(system_dir, database, |settings| {
        // 換了資料夾或停用後，先前的失敗已不相關
        if !choices.enabled || choices.backup_dir != settings.backup_dir {
            settings.last_failure = None;
        }
        settings.enabled = choices.enabled;
        settings.backup_dir = choices.backup_dir;
        settings.frequency = choices.frequency;
        settings.keep_count = clamp_keep_count(choices.keep_count);
    })
}

impl BackupSettings {
    /// 啟動時是否該自動備份。
    ///
    /// 每天、每週以日期計算：昨天傍晚備份過，今天早上開啟就會再備份，不必等滿 24 小時。
    /// 上次的時間在未來（例如電腦時鐘曾經不準）時照樣備份，不會一直等到那一天。
    pub fn due_on_startup<Tz: TimeZone>(&self, now: DateTime<Tz>) -> bool {
        if !self.enabled {
            return false;
        }
        let last = self
            .last_backup_time
            .as_deref()
            .and_then(|text| DateTime::parse_from_rfc3339(text).ok());
        // 還沒有自動備份過（或時間讀不懂）：不論頻率都先備份一次
        let Some(last) = last else {
            return true;
        };
        let last_day = last.with_timezone(&now.timezone()).date_naive();
        let days = now.date_naive().signed_duration_since(last_day).num_days();
        match self.frequency.as_str() {
            "on_startup" => true,
            "daily" => days != 0,
            "weekly" => !(0..7).contains(&days),
            _ => false,
        }
    }

    /// 能不能清理舊備份。另一個內容相近的檔案還在（或所在的硬碟沒接，無法確定）時不清理，
    /// 否則開啟一份舊的複本，就會把原本那一個的備份逐一清掉。
    pub fn may_prune(&self) -> bool {
        let Some(original) = self.copy_of.as_deref().map(Path::new) else {
            return true;
        };
        !original.exists() && original.parent().is_some_and(Path::is_dir)
    }

    /// 關閉視窗時是否該自動備份
    pub fn due_on_exit(&self) -> bool {
        self.enabled && self.frequency == "on_exit"
    }

    /// 備份放的資料夾：有設定就用設定的，否則是資料庫所在的資料夾
    pub fn folder_or(&self, database_dir: &Path) -> PathBuf {
        match self.backup_dir.as_deref() {
            Some(dir) if !dir.trim().is_empty() => PathBuf::from(dir),
            _ => database_dir.to_path_buf(),
        }
    }
}
