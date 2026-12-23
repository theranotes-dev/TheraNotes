//! 在個案頁或選單直接修改個案狀態，不必開啟整張表單。
//!
//! 改成「結案」而結案日期是空的時，一併填入當天；已有日期就不動。
//! 回傳修改前後的內容，讓畫面可以說明與復原。

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

/// 資料庫存的一律是中文，與介面語言無關
const CLOSED: &str = "結案";

#[derive(Debug)]
pub enum CaseStatusError {
    /// 狀態是空的
    Invalid,
    NotFound,
    Db(rusqlite::Error),
}

impl CaseStatusError {
    pub fn code(&self) -> String {
        match self {
            CaseStatusError::Invalid => "CASE_STATUS_INVALID".into(),
            CaseStatusError::NotFound => "CASE_NOT_FOUND".into(),
            CaseStatusError::Db(error) => error.to_string(),
        }
    }
}

impl From<rusqlite::Error> for CaseStatusError {
    fn from(error: rusqlite::Error) -> Self {
        CaseStatusError::Db(error)
    }
}

type Result<T> = std::result::Result<T, CaseStatusError>;

/// 個案的狀態與結案日期
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaseStatus {
    pub status: String,
    pub close_date: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StatusChange {
    pub before: CaseStatus,
    pub after: CaseStatus,
}

fn read(conn: &Connection, case_id: i64) -> Result<CaseStatus> {
    conn.query_row(
        "SELECT case_status, case_close_date FROM cases WHERE id = ?1",
        params![case_id],
        |row| {
            Ok(CaseStatus {
                status: row.get(0)?,
                close_date: row.get(1)?,
            })
        },
    )
    .optional()?
    .ok_or(CaseStatusError::NotFound)
}

fn write(conn: &Connection, case_id: i64, value: &CaseStatus) -> Result<()> {
    let changed = conn.execute(
        "UPDATE cases SET case_status = ?2, case_close_date = ?3 WHERE id = ?1",
        params![case_id, value.status, value.close_date],
    )?;
    if changed == 0 {
        return Err(CaseStatusError::NotFound);
    }
    Ok(())
}

/// 改成 `status`。`today` 是使用者當地的日期（`YYYY-MM-DD`），結案日期空白時使用。
pub fn change(conn: &Connection, case_id: i64, status: &str, today: &str) -> Result<StatusChange> {
    let status = status.trim();
    if status.is_empty() {
        return Err(CaseStatusError::Invalid);
    }
    let before = read(conn, case_id)?;
    let no_date = before
        .close_date
        .as_deref()
        .is_none_or(|date| date.trim().is_empty());
    let after = CaseStatus {
        status: status.to_string(),
        close_date: if status == CLOSED && no_date {
            Some(today.to_string())
        } else {
            before.close_date.clone()
        },
    };
    write(conn, case_id, &after)?;
    Ok(StatusChange { before, after })
}

/// 復原：放回修改前的狀態與結案日期
pub fn restore(conn: &Connection, case_id: i64, value: &CaseStatus) -> Result<()> {
    if value.status.trim().is_empty() {
        return Err(CaseStatusError::Invalid);
    }
    write(conn, case_id, value)
}
