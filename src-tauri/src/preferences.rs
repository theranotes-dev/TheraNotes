//! 使用者可以調整、跟著資料庫走的設定，存在 `app_meta` 資料表。
//!
//! 目前有兩項，都與晤談的時間有關：
//! - 待補紀錄的範圍：今天與過去幾天內已結束、沒有紀錄的晤談算「待補」。
//! - 每次晤談預設的長度（分鐘）：新排定的晤談用這個長度，固定時段的晤談也以它判斷何時結束。

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

pub const PENDING_DAYS_KEY: &str = "today.pending_days";
pub const SESSION_MINUTES_KEY: &str = "schedule.session_minutes";

pub const DEFAULT_PENDING_DAYS: u32 = 14;
/// 0 表示只看今天
pub const MIN_PENDING_DAYS: u32 = 0;
pub const MAX_PENDING_DAYS: u32 = 90;

pub const DEFAULT_SESSION_MINUTES: u32 = 50;
pub const MIN_SESSION_MINUTES: u32 = 10;
pub const MAX_SESSION_MINUTES: u32 = 240;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SchedulePreferences {
    pub pending_days: u32,
    pub session_minutes: u32,
}

impl Default for SchedulePreferences {
    fn default() -> Self {
        Self {
            pending_days: DEFAULT_PENDING_DAYS,
            session_minutes: DEFAULT_SESSION_MINUTES,
        }
    }
}

impl SchedulePreferences {
    /// 超出範圍的值收回範圍內
    pub fn clamped(self) -> Self {
        Self {
            pending_days: self.pending_days.clamp(MIN_PENDING_DAYS, MAX_PENDING_DAYS),
            session_minutes: self
                .session_minutes
                .clamp(MIN_SESSION_MINUTES, MAX_SESSION_MINUTES),
        }
    }
}

fn read_number(conn: &Connection, key: &str) -> Option<u32> {
    conn.query_row(
        "SELECT value FROM app_meta WHERE key = ?1",
        params![key],
        |row| row.get::<_, Option<String>>(0),
    )
    .optional()
    .ok()
    .flatten()
    .flatten()
    .and_then(|value| value.trim().parse().ok())
}

fn write_number(conn: &Connection, key: &str, value: u32) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO app_meta (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value,
             updated_at = datetime('now', 'localtime')",
        params![key, value.to_string()],
    )?;
    Ok(())
}

/// 讀取設定。沒有設定過或內容無法辨識的項目用預設值。
pub fn load(conn: &Connection) -> SchedulePreferences {
    let defaults = SchedulePreferences::default();
    SchedulePreferences {
        pending_days: read_number(conn, PENDING_DAYS_KEY).unwrap_or(defaults.pending_days),
        session_minutes: read_number(conn, SESSION_MINUTES_KEY).unwrap_or(defaults.session_minutes),
    }
    .clamped()
}

/// 儲存設定並回傳實際存入的值（超出範圍的會先收回範圍內）。
pub fn save(
    conn: &Connection,
    preferences: SchedulePreferences,
) -> rusqlite::Result<SchedulePreferences> {
    let preferences = preferences.clamped();
    write_number(conn, PENDING_DAYS_KEY, preferences.pending_days)?;
    write_number(conn, SESSION_MINUTES_KEY, preferences.session_minutes)?;
    Ok(preferences)
}
