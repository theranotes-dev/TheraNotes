//! 自動備份的設定，以及判斷現在是否該備份。存放的位置見 [`crate::device_settings`]。
//!
//! 設定頁只能改 [`BackupChoices`] 的項目；上次備份的時間與失敗紀錄由程式自己記，
//! 不接受前端傳來的值，免得畫面開著的期間被舊的內容蓋掉。

use std::path::Path;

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
    /// 目前的資料庫是另一個檔案的複本時，那個檔案的位置。兩者的識別碼相同，備份分辨不出
    /// 屬於哪一個，所以另一個檔案還在時不清理舊備份，見 [`BackupSettings::may_prune`]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_of: Option<String>,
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
            copy_of: None,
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
        Ok(())
    }

    /// 同樣的選擇，但還沒有備份過。用於另一個資料庫
    pub fn without_records(&self) -> Self {
        Self {
            last_backup_time: None,
            last_manual_backup_time: None,
            last_failure: None,
            copy_of: None,
            ..self.clone()
        }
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

    /// 使用者選的備份資料夾。沒有選過時是 `None`，備份放在預設的位置
    pub fn chosen_folder(&self) -> Option<&Path> {
        self.backup_dir
            .as_deref()
            .filter(|dir| !dir.trim().is_empty())
            .map(Path::new)
    }
}
