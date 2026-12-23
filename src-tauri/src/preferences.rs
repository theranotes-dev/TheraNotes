//! 使用者可以調整、跟著資料庫走的設定，存在 `app_meta` 資料表。
//!
//! 晤談的時間（`SchedulePreferences`）：
//! - 待補紀錄的範圍：今天與過去幾天內已結束、沒有紀錄的晤談算「待補」。
//! - 每次晤談預設的長度（分鐘）：新排定的晤談用這個長度，固定時段的晤談也以它判斷何時結束。
//!
//! 設定頁「一般」（`GeneralPreferences`）：
//! - 開啟程式後先顯示哪一頁。
//! - 今日頁的待補紀錄是否有「隱藏」按鈕，按下後隱藏幾小時或永久隱藏。
//!
//! 設定頁「外觀與語言」（`FormatPreferences`）：日期格式等。
//!
//! 設定頁「表單欄位」（[`load_form_fields`]）：每位個案預設顯示的欄位。
//!
//! 設定頁「側欄」（`SidebarPreferences`）：區塊的順序與顯示、最近開啟的筆數、
//! 個案名稱的顯示方式、是否顯示數字。

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::backup_settings::{BackupSchedule, FREQUENCIES};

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

pub const FORM_FIELDS_KEY: &str = "form.fields";

/// 表單欄位的設定（JSON 物件，欄位名稱與開關）。沒有設定過或內容無法辨識時是 `None`。
pub fn load_form_fields(conn: &Connection) -> Option<serde_json::Value> {
    read_text(conn, FORM_FIELDS_KEY)
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .filter(serde_json::Value::is_object)
}

pub fn save_form_fields(conn: &Connection, fields: &serde_json::Value) -> rusqlite::Result<()> {
    write_text(conn, FORM_FIELDS_KEY, &fields.to_string())
}

pub const BACKUP_SCHEDULE_KEY: &str = "backup.schedule";

/// 這個資料庫啟用過的自動備份，不論是在哪一台電腦
pub fn load_backup_schedule(conn: &Connection) -> Option<BackupSchedule> {
    read_text(conn, BACKUP_SCHEDULE_KEY)
        .and_then(|text| serde_json::from_str::<BackupSchedule>(&text).ok())
        .filter(|schedule| FREQUENCIES.contains(&schedule.frequency.as_str()))
}

/// `None` 表示已停用
pub fn save_backup_schedule(
    conn: &Connection,
    schedule: Option<&BackupSchedule>,
) -> rusqlite::Result<()> {
    if load_backup_schedule(conn).as_ref() == schedule {
        return Ok(());
    }
    let text = schedule.map(|schedule| serde_json::json!(schedule).to_string());
    write_text(conn, BACKUP_SCHEDULE_KEY, &text.unwrap_or_default())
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

    /// 把 `YYYY-MM-DD` 換成這個格式，與畫面上的 `formatYmd()` 相同：民國元年以前寫西元年，
    /// 無法辨識的內容原樣回傳（舊資料可能不是標準寫法）
    pub fn format(self, date: &str) -> String {
        use chrono::Datelike;
        let Ok(day) = chrono::NaiveDate::parse_from_str(date.trim(), "%Y-%m-%d") else {
            return date.to_string();
        };
        match self {
            DateFormat::Iso => day.format("%Y-%m-%d").to_string(),
            DateFormat::Roc if day.year() > 1911 => {
                format!("{}{}", day.year() - 1911, day.format("/%m/%d"))
            }
            DateFormat::Slash | DateFormat::Roc => day.format("%Y/%m/%d").to_string(),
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

// --- 設定頁「側欄」 ---

pub const SIDEBAR_ORDER_KEY: &str = "sidebar.order";
pub const SIDEBAR_HIDDEN_KEY: &str = "sidebar.hidden";
pub const SIDEBAR_RECENT_COUNT_KEY: &str = "sidebar.recent_count";
pub const SIDEBAR_NAMES_KEY: &str = "sidebar.names";
pub const SIDEBAR_COUNTS_KEY: &str = "sidebar.show_counts";

pub const DEFAULT_RECENT_COUNT: u32 = 5;
pub const MIN_RECENT_COUNT: u32 = 1;
/// 與 sidebar.rs 記下的最近開啟筆數相同
pub const MAX_RECENT_COUNT: u32 = 8;
/// 區塊清單最多存幾項（釘選、最近開啟與每個群組各一項）
pub const SIDEBAR_BLOCKS_MAX: usize = 200;

/// 側欄裡個案的名稱怎麼顯示
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SidebarNames {
    /// 姓名（1.x 與 alpha 的寫法）
    #[default]
    Name,
    /// 個案代號，旁人看不到姓名
    Code,
    /// 姓名與代號
    Both,
}

impl SidebarNames {
    fn as_str(self) -> &'static str {
        match self {
            SidebarNames::Name => "name",
            SidebarNames::Code => "code",
            SidebarNames::Both => "both",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        match text.trim() {
            "name" => Some(SidebarNames::Name),
            "code" => Some(SidebarNames::Code),
            "both" => Some(SidebarNames::Both),
            _ => None,
        }
    }
}

/// 設定頁「側欄」。區塊以文字表示："pinned"（釘選）、"recent"（最近開啟）、"group:群組 id"。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SidebarPreferences {
    /// 區塊的上下順序；空的表示用預設順序（釘選、各群組、最近開啟）
    pub order: Vec<String>,
    /// 關閉、不顯示於側欄的區塊
    pub hidden: Vec<String>,
    /// 最近開啟顯示幾位
    pub recent_count: u32,
    pub names: SidebarNames,
    /// 「今日」與「個案」旁是否顯示數字
    pub show_counts: bool,
}

impl Default for SidebarPreferences {
    fn default() -> Self {
        Self {
            order: Vec::new(),
            hidden: Vec::new(),
            recent_count: DEFAULT_RECENT_COUNT,
            names: SidebarNames::default(),
            show_counts: true,
        }
    }
}

fn is_sidebar_block(token: &str) -> bool {
    match token {
        "pinned" | "recent" => true,
        _ => token
            .strip_prefix("group:")
            .and_then(|id| id.parse::<i64>().ok())
            .is_some_and(|id| id > 0),
    }
}

/// 只留下認得的區塊，去掉重複，最多 SIDEBAR_BLOCKS_MAX 項
fn clean_blocks(tokens: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    tokens
        .into_iter()
        .filter(|token| is_sidebar_block(token) && seen.insert(token.clone()))
        .take(SIDEBAR_BLOCKS_MAX)
        .collect()
}

fn read_blocks(conn: &Connection, key: &str) -> Vec<String> {
    read_text(conn, key)
        .and_then(|text| serde_json::from_str::<Vec<String>>(&text).ok())
        .map(clean_blocks)
        .unwrap_or_default()
}

fn write_blocks(conn: &Connection, key: &str, tokens: &[String]) -> rusqlite::Result<()> {
    let text = serde_json::to_string(tokens).unwrap_or_else(|_| "[]".to_string());
    write_text(conn, key, &text)
}

impl SidebarPreferences {
    /// 整理成可以存的值：認不得的區塊拿掉，筆數收回範圍內
    pub fn cleaned(self) -> Self {
        Self {
            order: clean_blocks(self.order),
            hidden: clean_blocks(self.hidden),
            recent_count: self.recent_count.clamp(MIN_RECENT_COUNT, MAX_RECENT_COUNT),
            ..self
        }
    }
}

/// 讀取側欄的設定。沒有設定過或內容無法辨識的項目用預設值。
pub fn load_sidebar(conn: &Connection) -> SidebarPreferences {
    let defaults = SidebarPreferences::default();
    SidebarPreferences {
        order: read_blocks(conn, SIDEBAR_ORDER_KEY),
        hidden: read_blocks(conn, SIDEBAR_HIDDEN_KEY),
        recent_count: read_number(conn, SIDEBAR_RECENT_COUNT_KEY)
            .map(|count| count.clamp(MIN_RECENT_COUNT, MAX_RECENT_COUNT))
            .unwrap_or(defaults.recent_count),
        names: read_text(conn, SIDEBAR_NAMES_KEY)
            .and_then(|text| SidebarNames::parse(&text))
            .unwrap_or(defaults.names),
        show_counts: read_bool(conn, SIDEBAR_COUNTS_KEY).unwrap_or(defaults.show_counts),
    }
}

/// 儲存側欄的設定並回傳實際存入的值
pub fn save_sidebar(
    conn: &Connection,
    preferences: SidebarPreferences,
) -> rusqlite::Result<SidebarPreferences> {
    let preferences = preferences.cleaned();
    let tx = conn.unchecked_transaction()?;
    write_blocks(&tx, SIDEBAR_ORDER_KEY, &preferences.order)?;
    write_blocks(&tx, SIDEBAR_HIDDEN_KEY, &preferences.hidden)?;
    write_number(&tx, SIDEBAR_RECENT_COUNT_KEY, preferences.recent_count)?;
    write_text(&tx, SIDEBAR_NAMES_KEY, preferences.names.as_str())?;
    write_bool(&tx, SIDEBAR_COUNTS_KEY, preferences.show_counts)?;
    tx.commit()?;
    Ok(preferences)
}
