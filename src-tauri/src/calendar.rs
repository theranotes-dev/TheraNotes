//! 行事曆：個案某一週的調整（改期、請假、排定）與其他行程。
//!
//! - 個案的調整沿用 1.x 的 `appointments`：一位個案一週一筆，`cancelled` 是請假，
//!   `scheduled` 是改期或不固定時段的排定。哪一筆算數由前端依 1.x 的規則推算
//!   （`src/lib/today/schedule.ts`）。這裡提供「整週換掉」的寫法：先刪掉這位個案在這一週的
//!   資料，再寫入新的，放在同一個交易裡，並回傳被換掉的資料，讓畫面可以「復原」。
//! - 其他行程是 `events`。`repeat_rule` 為 none、weekly 或 monthly；展開成每一天的工作由前端做。
//!   重複的行程只改某一次時（「僅這一次」），那一次改到哪裡存在 `event_exceptions`，
//!   跟著行程一起讀出與寫入。哪些單次調整仍對得上重複的日期，也由前端判斷。
//!
//! 錯誤回傳代碼，由前端對應成介面文字。

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

/// 行程標題最多幾個字
pub const EVENT_TITLE_MAX: usize = 60;
/// 一筆調整可以記的最長長度（分鐘）。畫面上可選的範圍較小（與設定的預設長度相同，10 至 240），
/// 這裡放寬是為了讓 1.x 留下的資料在「復原」時也寫得回去；0 表示沿用設定的預設長度。
pub const DURATION_MAX: i64 = 24 * 60;

#[derive(Debug)]
pub enum CalendarError {
    /// 日期、時間、長度或狀態不正確，或日期不在指定的那一週
    AppointmentInvalid,
    TitleEmpty,
    TitleTooLong,
    DateInvalid,
    /// 時間格式不對，或結束不晚於開始
    TimeInvalid,
    RepeatInvalid,
    NotFound,
    Db(rusqlite::Error),
}

impl CalendarError {
    pub fn code(&self) -> String {
        match self {
            CalendarError::AppointmentInvalid => "APPOINTMENT_INVALID".into(),
            CalendarError::TitleEmpty => "EVENT_TITLE_EMPTY".into(),
            CalendarError::TitleTooLong => "EVENT_TITLE_TOO_LONG".into(),
            CalendarError::DateInvalid => "EVENT_DATE_INVALID".into(),
            CalendarError::TimeInvalid => "EVENT_TIME_INVALID".into(),
            CalendarError::RepeatInvalid => "EVENT_REPEAT_INVALID".into(),
            CalendarError::NotFound => "CALENDAR_NOT_FOUND".into(),
            CalendarError::Db(error) => error.to_string(),
        }
    }
}

impl From<rusqlite::Error> for CalendarError {
    fn from(error: rusqlite::Error) -> Self {
        CalendarError::Db(error)
    }
}

pub type Result<T> = std::result::Result<T, CalendarError>;

/// 要寫入的一筆調整（不含編號與建立時間）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppointmentInput {
    pub appointment_date: String,
    pub appointment_time: String,
    pub duration: i64,
    /// scheduled 或 cancelled
    pub status: String,
    pub is_from_recurring: bool,
    pub notes: Option<String>,
}

/// 重複的行程中，某一次改到別的時間
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventException {
    /// 依重複的規則，這一次原本的日期
    pub original_date: String,
    pub event_date: String,
    pub start_time: String,
    pub end_time: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CalendarEvent {
    pub id: i64,
    pub title: String,
    pub event_date: String,
    pub start_time: String,
    pub end_time: String,
    pub repeat_rule: String,
    pub repeat_until: Option<String>,
    pub notes: Option<String>,
    pub exceptions: Vec<EventException>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct EventInput {
    pub title: String,
    pub event_date: String,
    pub start_time: String,
    pub end_time: String,
    pub repeat_rule: String,
    pub repeat_until: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub exceptions: Vec<EventException>,
}

/// `YYYY-MM-DD`（只檢查格式與月、日的範圍）
fn is_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    let shape_ok = bytes.len() == 10
        && bytes.iter().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                *b == b'-'
            } else {
                b.is_ascii_digit()
            }
        });
    if !shape_ok {
        return false;
    }
    let month: u32 = value[5..7].parse().unwrap_or(0);
    let day: u32 = value[8..10].parse().unwrap_or(0);
    (1..=12).contains(&month) && (1..=31).contains(&day)
}

/// `HH:MM` 換成分鐘數
fn minutes_of(value: &str) -> Option<i64> {
    let (hours, minutes) = value.split_once(':')?;
    if hours.len() != 2 || minutes.len() != 2 {
        return None;
    }
    let hours: i64 = hours.parse().ok()?;
    let minutes: i64 = minutes.parse().ok()?;
    (hours < 24 && minutes < 60).then_some(hours * 60 + minutes)
}

/// 調整的時間：與前端相同，接受 `H:MM`、`HH:MM`，後面可以再接秒數（1.x 留下的資料）
fn is_appointment_time(value: &str) -> bool {
    let Some((hours, rest)) = value.split_once(':') else {
        return false;
    };
    let minutes = rest.get(..2).unwrap_or("");
    !hours.is_empty()
        && hours.len() <= 2
        && hours.bytes().all(|b| b.is_ascii_digit())
        && minutes.len() == 2
        && minutes.bytes().all(|b| b.is_ascii_digit())
        && hours.parse::<u32>().is_ok_and(|h| h < 24)
        && minutes.parse::<u32>().is_ok_and(|m| m < 60)
}

fn check_appointment(row: &AppointmentInput, from: &str, to: &str) -> Result<()> {
    let valid = is_date(&row.appointment_date)
        && row.appointment_date.as_str() >= from
        && row.appointment_date.as_str() <= to
        && is_appointment_time(&row.appointment_time)
        && (0..=DURATION_MAX).contains(&row.duration)
        && matches!(row.status.as_str(), "scheduled" | "cancelled" | "completed");
    if valid {
        Ok(())
    } else {
        Err(CalendarError::AppointmentInvalid)
    }
}

/// 這位個案在 `from` 到 `to`（含）之間的調整
pub fn week_appointments(
    conn: &Connection,
    case_id: i64,
    from: &str,
    to: &str,
) -> Result<Vec<AppointmentInput>> {
    let rows = conn
        .prepare(
            "SELECT appointment_date, appointment_time, duration, status, is_from_recurring, notes
             FROM appointments
             WHERE case_id = ?1 AND appointment_date BETWEEN ?2 AND ?3
             ORDER BY id",
        )?
        .query_map(params![case_id, from, to], |row| {
            Ok(AppointmentInput {
                appointment_date: row.get(0)?,
                appointment_time: row.get(1)?,
                duration: row.get(2)?,
                status: row.get(3)?,
                is_from_recurring: row.get::<_, i64>(4)? != 0,
                notes: row.get(5)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// 把這位個案在 `from` 到 `to`（含）之間的調整整個換成 `rows`，回傳換掉之前的資料。
/// `rows` 是空的就是還原成原本的時段。全部寫入成功才算數。
pub fn replace_week(
    conn: &Connection,
    case_id: i64,
    from: &str,
    to: &str,
    rows: &[AppointmentInput],
) -> Result<Vec<AppointmentInput>> {
    if !is_date(from) || !is_date(to) || from > to {
        return Err(CalendarError::AppointmentInvalid);
    }
    for row in rows {
        check_appointment(row, from, to)?;
    }
    let exists = conn
        .query_row(
            "SELECT 1 FROM cases WHERE id = ?1",
            params![case_id],
            |_| Ok(()),
        )
        .optional()?;
    if exists.is_none() {
        return Err(CalendarError::NotFound);
    }

    let tx = conn.unchecked_transaction()?;
    let previous = week_appointments(&tx, case_id, from, to)?;
    tx.execute(
        "DELETE FROM appointments WHERE case_id = ?1 AND appointment_date BETWEEN ?2 AND ?3",
        params![case_id, from, to],
    )?;
    for row in rows {
        tx.execute(
            "INSERT INTO appointments
                 (case_id, appointment_date, appointment_time, duration, status, is_from_recurring, notes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                case_id,
                row.appointment_date,
                row.appointment_time,
                row.duration,
                row.status,
                row.is_from_recurring as i64,
                row.notes,
            ],
        )?;
    }
    tx.commit()?;
    Ok(previous)
}

/// 個案被刪除時，清掉他的調整。
pub fn forget_case(conn: &Connection, case_id: i64) -> Result<()> {
    conn.execute(
        "DELETE FROM appointments WHERE case_id = ?1",
        params![case_id],
    )?;
    Ok(())
}

/// 開始與結束的格式正確，且結束晚於開始
fn check_times(start: &str, end: &str) -> Result<()> {
    match (minutes_of(start), minutes_of(end)) {
        (Some(start), Some(end)) if end > start => Ok(()),
        _ => Err(CalendarError::TimeInvalid),
    }
}

/// 檢查單次的調整：日期與時間正確，同一次不重複。不重複的行程沒有單次的調整。
fn clean_exceptions(input: &EventInput) -> Result<Vec<EventException>> {
    if input.repeat_rule == "none" {
        return Ok(Vec::new());
    }
    for (index, item) in input.exceptions.iter().enumerate() {
        let repeated = input.exceptions[..index]
            .iter()
            .any(|other| other.original_date == item.original_date);
        if repeated || !is_date(&item.original_date) || !is_date(&item.event_date) {
            return Err(CalendarError::DateInvalid);
        }
        check_times(&item.start_time, &item.end_time)?;
    }
    Ok(input.exceptions.clone())
}

/// 檢查並整理行程的內容（去掉標題與備註前後的空白，空的備註存成 NULL）
fn clean_event(input: &EventInput) -> Result<EventInput> {
    let title = input.title.trim().to_string();
    if title.is_empty() {
        return Err(CalendarError::TitleEmpty);
    }
    if title.chars().count() > EVENT_TITLE_MAX {
        return Err(CalendarError::TitleTooLong);
    }
    if !is_date(&input.event_date) {
        return Err(CalendarError::DateInvalid);
    }
    check_times(&input.start_time, &input.end_time)?;
    if !matches!(input.repeat_rule.as_str(), "none" | "weekly" | "monthly") {
        return Err(CalendarError::RepeatInvalid);
    }
    let repeat_until = match input.repeat_until.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(date) if is_date(date) && date >= input.event_date.as_str() => Some(date.to_string()),
        Some(_) => return Err(CalendarError::DateInvalid),
    };
    let notes = input
        .notes
        .as_deref()
        .map(str::trim)
        .filter(|notes| !notes.is_empty())
        .map(str::to_string);
    Ok(EventInput {
        title,
        event_date: input.event_date.clone(),
        start_time: input.start_time.clone(),
        end_time: input.end_time.clone(),
        repeat_rule: input.repeat_rule.clone(),
        repeat_until: if input.repeat_rule == "none" {
            None
        } else {
            repeat_until
        },
        notes,
        exceptions: clean_exceptions(input)?,
    })
}

fn event_from_row(row: &rusqlite::Row) -> rusqlite::Result<CalendarEvent> {
    Ok(CalendarEvent {
        id: row.get(0)?,
        title: row.get(1)?,
        event_date: row.get(2)?,
        start_time: row.get(3)?,
        end_time: row.get(4)?,
        repeat_rule: row.get(5)?,
        repeat_until: row.get(6)?,
        notes: row.get(7)?,
        exceptions: Vec::new(),
    })
}

/// 這個行程的單次調整，依原本的日期排列
fn exceptions_of(conn: &Connection, event_id: i64) -> rusqlite::Result<Vec<EventException>> {
    conn.prepare(
        "SELECT original_date, event_date, start_time, end_time
         FROM event_exceptions WHERE event_id = ?1 ORDER BY original_date",
    )?
    .query_map(params![event_id], |row| {
        Ok(EventException {
            original_date: row.get(0)?,
            event_date: row.get(1)?,
            start_time: row.get(2)?,
            end_time: row.get(3)?,
        })
    })?
    .collect()
}

/// 把這個行程的單次調整整個換成 `items`
fn replace_exceptions(conn: &Connection, event_id: i64, items: &[EventException]) -> Result<()> {
    conn.execute(
        "DELETE FROM event_exceptions WHERE event_id = ?1",
        params![event_id],
    )?;
    for item in items {
        conn.execute(
            "INSERT INTO event_exceptions (event_id, original_date, event_date, start_time, end_time)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                event_id,
                item.original_date,
                item.event_date,
                item.start_time,
                item.end_time,
            ],
        )?;
    }
    Ok(())
}

/// 可能出現在 `from` 到 `to`（含）之間的行程：當天的行程、在 `to` 之前開始而還沒結束重複的
/// 行程，以及有某一次改到這段期間的行程。實際落在哪幾天由前端展開。
pub fn list_events(conn: &Connection, from: &str, to: &str) -> Result<Vec<CalendarEvent>> {
    let mut events = conn
        .prepare(
            "SELECT id, title, event_date, start_time, end_time, repeat_rule, repeat_until, notes
             FROM events
             WHERE (event_date <= ?2
                    AND (event_date >= ?1
                         OR (repeat_rule <> 'none'
                             AND (repeat_until IS NULL OR repeat_until >= ?1))))
                OR EXISTS (SELECT 1 FROM event_exceptions x
                           WHERE x.event_id = events.id AND x.event_date BETWEEN ?1 AND ?2)
             ORDER BY event_date, start_time, id",
        )?
        .query_map(params![from, to], event_from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for event in events
        .iter_mut()
        .filter(|event| event.repeat_rule != "none")
    {
        event.exceptions = exceptions_of(conn, event.id)?;
    }
    Ok(events)
}

pub fn get_event(conn: &Connection, id: i64) -> Result<CalendarEvent> {
    let mut event = conn
        .query_row(
            "SELECT id, title, event_date, start_time, end_time, repeat_rule, repeat_until, notes
             FROM events WHERE id = ?1",
            params![id],
            event_from_row,
        )
        .optional()?
        .ok_or(CalendarError::NotFound)?;
    event.exceptions = exceptions_of(conn, id)?;
    Ok(event)
}

pub fn add_event(conn: &Connection, input: &EventInput) -> Result<CalendarEvent> {
    let event = clean_event(input)?;
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO events (title, event_date, start_time, end_time, repeat_rule, repeat_until, notes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            event.title,
            event.event_date,
            event.start_time,
            event.end_time,
            event.repeat_rule,
            event.repeat_until,
            event.notes,
        ],
    )?;
    let id = tx.last_insert_rowid();
    replace_exceptions(&tx, id, &event.exceptions)?;
    tx.commit()?;
    get_event(conn, id)
}

pub fn update_event(conn: &Connection, id: i64, input: &EventInput) -> Result<CalendarEvent> {
    let event = clean_event(input)?;
    let tx = conn.unchecked_transaction()?;
    let changed = tx.execute(
        "UPDATE events SET title = ?1, event_date = ?2, start_time = ?3, end_time = ?4,
             repeat_rule = ?5, repeat_until = ?6, notes = ?7,
             updated_at = datetime('now', 'localtime')
         WHERE id = ?8",
        params![
            event.title,
            event.event_date,
            event.start_time,
            event.end_time,
            event.repeat_rule,
            event.repeat_until,
            event.notes,
            id,
        ],
    )?;
    if changed == 0 {
        return Err(CalendarError::NotFound);
    }
    replace_exceptions(&tx, id, &event.exceptions)?;
    tx.commit()?;
    get_event(conn, id)
}

/// 刪除行程，回傳被刪掉的內容（給「復原」重新建立）
pub fn delete_event(conn: &Connection, id: i64) -> Result<CalendarEvent> {
    let event = get_event(conn, id)?;
    let tx = conn.unchecked_transaction()?;
    replace_exceptions(&tx, id, &[])?;
    tx.execute("DELETE FROM events WHERE id = ?1", params![id])?;
    tx.commit()?;
    Ok(event)
}
