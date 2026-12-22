//! 使用者可以調整、跟著資料庫走的設定，存在 `app_meta` 資料表。
//!
//! 晤談的時間（`SchedulePreferences`）：
//! - 待補紀錄的範圍：今天與過去幾天內已結束、沒有紀錄的晤談算「待補」。
//! - 每次晤談預設的長度（分鐘）：新排定的晤談用這個長度，固定時段的晤談也以它判斷何時結束。
//!
//! 設定頁「一般」（`GeneralPreferences`）：
//! - 開啟程式後先顯示哪一頁。
//! - 今日頁的待補紀錄是否有「隱藏」按鈕，按下後隱藏幾小時或永久隱藏。

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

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
    read_text(conn, key).and_then(|value| value.trim().parse().ok())
}

fn write_number(conn: &Connection, key: &str, value: u32) -> rusqlite::Result<()> {
    write_text(conn, key, &value.to_string())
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

pub const START_PAGE_KEY: &str = "start.page";
pub const HIDE_BUTTON_KEY: &str = "today.hide_button";
pub const HIDE_HOURS_KEY: &str = "today.hide_hours";
pub const HIDE_FOREVER_KEY: &str = "today.hide_forever";

pub const DEFAULT_HIDE_HOURS: u32 = 12;
pub const MIN_HIDE_HOURS: u32 = 1;
/// 最多一週
pub const MAX_HIDE_HOURS: u32 = 168;

/// 開啟程式（登入）後先顯示的頁面
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StartPage {
    #[default]
    Today,
    Cases,
    /// 上次離開時的畫面
    Last,
}

impl StartPage {
    fn as_str(self) -> &'static str {
        match self {
            StartPage::Today => "today",
            StartPage::Cases => "cases",
            StartPage::Last => "last",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        match text.trim() {
            "today" => Some(StartPage::Today),
            "cases" => Some(StartPage::Cases),
            "last" => Some(StartPage::Last),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneralPreferences {
    pub start_page: StartPage,
    /// 今日頁的待補紀錄是否顯示「隱藏」按鈕
    pub show_hide_button: bool,
    /// 按下「隱藏」後幾小時再提醒（`hide_forever` 時不使用，但保留使用者填的值）
    pub hide_hours: u32,
    /// 按下「隱藏」後永久不再提醒
    pub hide_forever: bool,
}

impl Default for GeneralPreferences {
    fn default() -> Self {
        Self {
            start_page: StartPage::Today,
            show_hide_button: true,
            hide_hours: DEFAULT_HIDE_HOURS,
            hide_forever: false,
        }
    }
}

impl GeneralPreferences {
    /// 超出範圍的值收回範圍內
    pub fn clamped(self) -> Self {
        Self {
            hide_hours: self.hide_hours.clamp(MIN_HIDE_HOURS, MAX_HIDE_HOURS),
            ..self
        }
    }
}

fn read_text(conn: &Connection, key: &str) -> Option<String> {
    conn.query_row(
        "SELECT value FROM app_meta WHERE key = ?1",
        params![key],
        |row| row.get::<_, Option<String>>(0),
    )
    .optional()
    .ok()
    .flatten()
    .flatten()
}

fn write_text(conn: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO app_meta (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value,
             updated_at = datetime('now', 'localtime')",
        params![key, value],
    )?;
    Ok(())
}

/// 布林值存成 "1" 或 "0"
fn read_bool(conn: &Connection, key: &str) -> Option<bool> {
    match read_text(conn, key)?.trim() {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

fn write_bool(conn: &Connection, key: &str, value: bool) -> rusqlite::Result<()> {
    write_text(conn, key, if value { "1" } else { "0" })
}

/// 讀取「一般」的設定。沒有設定過或內容無法辨識的項目用預設值。
pub fn load_general(conn: &Connection) -> GeneralPreferences {
    let defaults = GeneralPreferences::default();
    GeneralPreferences {
        start_page: read_text(conn, START_PAGE_KEY)
            .and_then(|text| StartPage::parse(&text))
            .unwrap_or(defaults.start_page),
        show_hide_button: read_bool(conn, HIDE_BUTTON_KEY).unwrap_or(defaults.show_hide_button),
        hide_hours: read_number(conn, HIDE_HOURS_KEY).unwrap_or(defaults.hide_hours),
        hide_forever: read_bool(conn, HIDE_FOREVER_KEY).unwrap_or(defaults.hide_forever),
    }
    .clamped()
}

/// 儲存「一般」的設定並回傳實際存入的值。四項在同一個交易裡寫入。
pub fn save_general(
    conn: &Connection,
    preferences: GeneralPreferences,
) -> rusqlite::Result<GeneralPreferences> {
    let preferences = preferences.clamped();
    let tx = conn.unchecked_transaction()?;
    write_text(&tx, START_PAGE_KEY, preferences.start_page.as_str())?;
    write_bool(&tx, HIDE_BUTTON_KEY, preferences.show_hide_button)?;
    write_number(&tx, HIDE_HOURS_KEY, preferences.hide_hours)?;
    write_bool(&tx, HIDE_FOREVER_KEY, preferences.hide_forever)?;
    tx.commit()?;
    Ok(preferences)
}

// --- 設定頁「外觀與語言」中跟著資料庫走的項目 ---

pub const DATE_FORMAT_KEY: &str = "format.date";
pub const WEEK_START_KEY: &str = "format.week_start";

/// 畫面上的日期寫法
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DateFormat {
    /// 2026-12-19（1.x 一直以來的寫法）
    #[default]
    Iso,
    /// 2026/12/19
    Slash,
    /// 民國年：115/12/19
    Roc,
}

impl DateFormat {
    fn as_str(self) -> &'static str {
        match self {
            DateFormat::Iso => "iso",
            DateFormat::Slash => "slash",
            DateFormat::Roc => "roc",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        match text.trim() {
            "iso" => Some(DateFormat::Iso),
            "slash" => Some(DateFormat::Slash),
            "roc" => Some(DateFormat::Roc),
            _ => None,
        }
    }
}

/// 每週從哪一天開始：行事曆、今日頁的本週與日期欄位的月曆都照這個排
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WeekStart {
    /// 週一（1.x 一直以來的算法）
    #[default]
    Monday,
    Sunday,
}

impl WeekStart {
    fn as_str(self) -> &'static str {
        match self {
            WeekStart::Monday => "monday",
            WeekStart::Sunday => "sunday",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        match text.trim() {
            "monday" => Some(WeekStart::Monday),
            "sunday" => Some(WeekStart::Sunday),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatPreferences {
    pub date_format: DateFormat,
    pub week_start: WeekStart,
}

/// 讀取日期格式與每週起始日。沒有設定過或內容無法辨識時用預設值。
pub fn load_format(conn: &Connection) -> FormatPreferences {
    let defaults = FormatPreferences::default();
    FormatPreferences {
        date_format: read_text(conn, DATE_FORMAT_KEY)
            .and_then(|text| DateFormat::parse(&text))
            .unwrap_or(defaults.date_format),
        week_start: read_text(conn, WEEK_START_KEY)
            .and_then(|text| WeekStart::parse(&text))
            .unwrap_or(defaults.week_start),
    }
}

/// 儲存日期格式與每週起始日並回傳存入的值
pub fn save_format(
    conn: &Connection,
    preferences: FormatPreferences,
) -> rusqlite::Result<FormatPreferences> {
    let tx = conn.unchecked_transaction()?;
    write_text(&tx, DATE_FORMAT_KEY, preferences.date_format.as_str())?;
    write_text(&tx, WEEK_START_KEY, preferences.week_start.as_str())?;
    tx.commit()?;
    Ok(preferences)
}
