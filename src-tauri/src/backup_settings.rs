//! 自動備份的設定，以及判斷現在是否該備份。存放的位置見 [`crate::device_settings`]。
//!
//! 設定頁只能改 [`BackupChoices`] 的項目；上次備份的時間與失敗紀錄由程式自己記，
//! 不接受前端傳來的值，免得畫面開著的期間被舊的內容蓋掉。

use std::path::{Path, PathBuf};

use chrono::{DateTime, TimeZone};
use serde::{Deserialize, Serialize};

use crate::backups::{clamp_keep_count, DEFAULT_KEEP_COUNT};

/// 可以選的備份頻率
pub const FREQUENCIES: [&str; 4] = ["on_startup", "on_exit", "daily", "weekly"];

/// 最近一次沒有完成的自動備份
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct BackupFailure {
    /// RFC 3339 的時間
    pub at: String,
    pub detail: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct BackupSettings {
    pub enabled: bool,
    /// 使用者選的資料夾；`None` 表示預設的位置
    pub backup_dir: Option<String>,
    /// [`FREQUENCIES`] 之一
    pub frequency: String,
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
    /// 使用者是否在這台電腦上決定過要不要自動備份。沒有的話，資料庫在另一台電腦啟用過時要提醒，
    /// 見 [`BackupSettings::undecided`]
    #[serde(default)]
    pub chosen: bool,
    /// 目前的資料庫是另一個檔案的複本時，那個檔案的位置，
    /// 見 [`crate::device_settings::DeviceSettings::has_copy`]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_of: Option<String>,
    /// 由這個檔案建立的備份，新的在後，最多 [`MAX_CREATED`] 個。有複本時只清理這裡列出的
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub created: Vec<PathBuf>,
}

/// 記住幾個建立過的備份。比可以保留的份數多，手動備份到別處的也算在內
const MAX_CREATED: usize = 2 * crate::backups::MAX_KEEP_COUNT as usize;

/// 自動備份的頻率與份數。也存一份在資料庫裡（`preferences`），換一台電腦時才知道
/// 原本有啟用；備份的位置不適用於其他電腦，不放進去
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct BackupSchedule {
    pub frequency: String,
    pub keep_count: u32,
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
            keep_count: default_keep_count(),
            last_backup_time: None,
            last_manual_backup_time: None,
            last_failure: None,
            chosen: false,
            copy_of: None,
            created: Vec::new(),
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

/// 頻率不在清單內
#[derive(Debug, PartialEq, Eq)]
pub struct UnknownFrequency(pub String);

impl std::fmt::Display for UnknownFrequency {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "未知的備份頻率：{}", self.0)
    }
}

impl std::error::Error for UnknownFrequency {}

impl BackupSettings {
    /// 套用設定頁的選擇，時間等紀錄維持原樣。頻率不在清單內時不變更，回傳錯誤。
    pub fn apply(&mut self, choices: BackupChoices) -> Result<(), UnknownFrequency> {
        if !FREQUENCIES.contains(&choices.frequency.as_str()) {
            return Err(UnknownFrequency(choices.frequency));
        }
        // 換了資料夾或停用後，先前的失敗已不相關
        if !choices.enabled || choices.backup_dir != self.backup_dir {
            self.last_failure = None;
        }
        self.enabled = choices.enabled;
        self.backup_dir = choices.backup_dir;
        self.frequency = choices.frequency;
        self.keep_count = clamp_keep_count(choices.keep_count);
        self.chosen = true;
        Ok(())
    }

    /// 同樣的選擇，但還沒有備份過。用於另一個資料庫
    pub fn without_records(&self) -> Self {
        Self {
            last_backup_time: None,
            last_manual_backup_time: None,
            last_failure: None,
            chosen: false,
            copy_of: None,
            created: Vec::new(),
            ..self.clone()
        }
    }

    /// 記下剛建立的備份
    pub fn add_created(&mut self, path: PathBuf) {
        self.created.push(path);
        let extra = self.created.len().saturating_sub(MAX_CREATED);
        self.created.drain(..extra);
    }

    /// 啟用時的頻率與份數
    pub fn schedule(&self) -> Option<BackupSchedule> {
        self.enabled.then(|| BackupSchedule {
            frequency: self.frequency.clone(),
            keep_count: self.keep_count,
        })
    }

    /// 自動備份沒有啟用，而且不是使用者在這台電腦上決定的
    pub fn undecided(&self) -> bool {
        !self.enabled && !self.chosen
    }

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

    /// 關閉視窗時是否該自動備份
    pub fn due_on_exit(&self) -> bool {
        self.enabled && self.frequency == "on_exit"
    }

    /// 使用者選的備份資料夾。沒有選過時是 `None`，備份放在預設的位置
    pub fn chosen_folder(&self) -> Option<&Path> {
        self.backup_dir
            .as_deref()
            .filter(|dir| !dir.trim().is_empty())
            .map(Path::new)
    }
}
