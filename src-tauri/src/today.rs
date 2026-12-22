//! 今日頁需要、而現有指令查不到的資料：一段日期內有哪些紀錄、每位個案已有幾筆紀錄，
//! 以及哪些待補紀錄被隱藏。
//!
//! 哪一天有哪些晤談（固定時段、改期、請假）由前端依個案與預約資料推算，
//! 這裡只負責查詢，不解讀時段。

use rusqlite::{params, Connection};
use serde::Serialize;

/// 一筆紀錄的日期與時間（不含內容）
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SessionRef {
    pub id: i64,
    pub case_id: i64,
    pub session_date: String,
    pub session_time: Option<String>,
}

/// 某位個案在某個日期之前已有的紀錄筆數
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SessionCount {
    pub case_id: i64,
    pub count: i64,
}

/// 被隱藏的待補紀錄。`hidden_until` 是本地時間 `YYYY-MM-DDTHH:MM`，`None` 表示一直隱藏
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Dismissal {
    pub case_id: i64,
    pub session_date: String,
    pub hidden_until: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TodayData {
    /// `from` 到 `to`（含）之間的紀錄
    pub sessions: Vec<SessionRef>,
    /// 各個案在 `today` 之前的紀錄筆數，用來顯示「第幾次晤談」
    pub counts_before_today: Vec<SessionCount>,
    /// `from` 之後被隱藏的待補紀錄
    pub dismissals: Vec<Dismissal>,
}

/// 讀取今日頁的資料。日期都是 `YYYY-MM-DD`。
pub fn load(conn: &Connection, from: &str, to: &str, today: &str) -> rusqlite::Result<TodayData> {
    let mut stmt = conn.prepare(
        "SELECT id, case_id, session_date, session_time FROM sessions
         WHERE session_date BETWEEN ?1 AND ?2
         ORDER BY session_date, session_time, id",
    )?;
    let sessions = stmt
        .query_map(params![from, to], |row| {
            Ok(SessionRef {
                id: row.get(0)?,
                case_id: row.get(1)?,
                session_date: row.get(2)?,
                session_time: row.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut stmt = conn.prepare(
        "SELECT case_id, COUNT(*) FROM sessions WHERE session_date < ?1
         GROUP BY case_id ORDER BY case_id",
    )?;
    let counts_before_today = stmt
        .query_map(params![today], |row| {
            Ok(SessionCount {
                case_id: row.get(0)?,
                count: row.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut stmt = conn.prepare(
        "SELECT case_id, session_date, hidden_until FROM pending_record_dismissals
         WHERE session_date >= ?1 ORDER BY case_id, session_date",
    )?;
    let dismissals = stmt
        .query_map(params![from], |row| {
            Ok(Dismissal {
                case_id: row.get(0)?,
                session_date: row.get(1)?,
                hidden_until: row.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    Ok(TodayData {
        sessions,
        counts_before_today,
        dismissals,
    })
}

/// 隱藏一筆待補紀錄。同一位個案同一天再隱藏一次會更新期限。
pub fn dismiss(
    conn: &Connection,
    case_id: i64,
    session_date: &str,
    hidden_until: Option<&str>,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO pending_record_dismissals (case_id, session_date, hidden_until)
         VALUES (?1, ?2, ?3)
         ON CONFLICT (case_id, session_date) DO UPDATE SET hidden_until = excluded.hidden_until",
        params![case_id, session_date, hidden_until],
    )?;
    Ok(())
}

/// 復原隱藏：這筆待補紀錄重新列出
pub fn restore(conn: &Connection, case_id: i64, session_date: &str) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM pending_record_dismissals WHERE case_id = ?1 AND session_date = ?2",
        params![case_id, session_date],
    )?;
    Ok(())
}

/// 刪除個案時一併清掉它的隱藏紀錄（資料庫沒有開啟外鍵的連帶刪除）
pub fn forget_case(conn: &Connection, case_id: i64) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM pending_record_dismissals WHERE case_id = ?1",
        params![case_id],
    )?;
    Ok(())
}
