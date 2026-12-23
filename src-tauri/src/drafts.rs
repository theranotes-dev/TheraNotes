//! 表單草稿：自動儲存的內容放在加密資料庫的 `drafts` 資料表，
//! 不再以明文寫進 WebView 的 localStorage。
//!
//! 一個「目標」最多一份草稿，目標由種類與對應的個案或紀錄決定：
//!
//! | 種類 | case_id | session_id |
//! | --- | --- | --- |
//! | `new_case`（新增個案） | 無 | 無 |
//! | `edit_case`（編輯個案） | 該個案 | 無 |
//! | `new_session`（新增紀錄） | 該個案；由舊版移入的沒有 | 無 |
//! | `edit_session`（編輯紀錄） | 紀錄所屬的個案 | 該紀錄 |
//!
//! 草稿內容是表單自己的 JSON 字串，這裡不解讀欄位。
//!
//! 前端停止輸入一小段時間後才寫入資料庫。還沒寫入的先放在記憶體（[`Unwritten`]），
//! 程式不經過關閉視窗就結束時（例如 macOS 從 Dock 結束或登出），由後端補寫。

use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

/// 單一草稿的大小上限。表單內容是純文字，遠小於這個數字；
/// 上限只是避免異常的呼叫把資料庫撐大。
pub const MAX_CONTENT_BYTES: usize = 4 * 1024 * 1024;

/// 舊版（1.6.x）存在 localStorage 的草稿鍵名
const LEGACY_NEW_CASE: &str = "newCaseForm_autosave";
const LEGACY_EDIT_CASE_PREFIX: &str = "editCaseForm_autosave_";
const LEGACY_NEW_SESSION: &str = "sessionForm_autosave";
const LEGACY_EDIT_SESSION_PREFIX: &str = "sessionForm_autosave_";

#[derive(Debug)]
pub enum DraftError {
    /// 種類與個案、紀錄的組合不合規則
    InvalidTarget(&'static str),
    /// 內容超過大小上限
    TooLarge,
    Database(rusqlite::Error),
}

impl std::fmt::Display for DraftError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DraftError::InvalidTarget(reason) => write!(f, "草稿的對象不正確：{reason}"),
            DraftError::TooLarge => write!(f, "草稿內容過大，無法暫存"),
            DraftError::Database(error) => write!(f, "草稿存取失敗：{error}"),
        }
    }
}

impl std::error::Error for DraftError {}

impl From<rusqlite::Error> for DraftError {
    fn from(error: rusqlite::Error) -> Self {
        DraftError::Database(error)
    }
}

/// 草稿屬於哪一份表單
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target<'a> {
    pub kind: &'a str,
    pub case_id: Option<i64>,
    pub session_id: Option<i64>,
}

impl<'a> Target<'a> {
    pub fn new(kind: &'a str, case_id: Option<i64>, session_id: Option<i64>) -> Self {
        Target {
            kind,
            case_id,
            session_id,
        }
    }

    fn validate(&self) -> Result<(), DraftError> {
        let positive = |id: Option<i64>| id.is_none_or(|value| value > 0);
        if !positive(self.case_id) || !positive(self.session_id) {
            return Err(DraftError::InvalidTarget("編號必須大於 0"));
        }
        match (self.kind, self.case_id, self.session_id) {
            ("new_case", None, None) => Ok(()),
            ("edit_case", Some(_), None) => Ok(()),
            ("new_session", _, None) => Ok(()),
            ("edit_session", Some(_), Some(_)) => Ok(()),
            ("new_case" | "edit_case" | "new_session" | "edit_session", _, _) => {
                Err(DraftError::InvalidTarget("種類與個案、紀錄的組合不符"))
            }
            _ => Err(DraftError::InvalidTarget("未知的種類")),
        }
    }
}

/// 與 `idx_drafts_target` 相同的比對方式：沒有編號的以 0 代表
const MATCH_TARGET: &str = "kind = ?1 AND ifnull(case_id, 0) = ?2 AND ifnull(session_id, 0) = ?3";

/// 讀出草稿內容；沒有草稿時回傳 `None`
pub fn load(conn: &Connection, target: Target<'_>) -> Result<Option<String>, DraftError> {
    target.validate()?;
    let content = conn
        .query_row(
            &format!("SELECT content FROM drafts WHERE {MATCH_TARGET}"),
            params![
                target.kind,
                target.case_id.unwrap_or(0),
                target.session_id.unwrap_or(0)
            ],
            |row| row.get(0),
        )
        .optional()?;
    Ok(content)
}

/// 存入草稿；同一個目標已有草稿時覆蓋
pub fn save(conn: &Connection, target: Target<'_>, content: &str) -> Result<(), DraftError> {
    target.validate()?;
    if content.len() > MAX_CONTENT_BYTES {
        return Err(DraftError::TooLarge);
    }
    let updated = conn.execute(
        &format!(
            "UPDATE drafts SET content = ?4, updated_at = datetime('now', 'localtime')
             WHERE {MATCH_TARGET}"
        ),
        params![
            target.kind,
            target.case_id.unwrap_or(0),
            target.session_id.unwrap_or(0),
            content
        ],
    )?;
    if updated == 0 {
        conn.execute(
            "INSERT INTO drafts (kind, case_id, session_id, content) VALUES (?1, ?2, ?3, ?4)",
            params![target.kind, target.case_id, target.session_id, content],
        )?;
    }
    Ok(())
}

/// 刪除草稿；本來就沒有也算成功
pub fn discard(conn: &Connection, target: Target<'_>) -> Result<(), DraftError> {
    target.validate()?;
    conn.execute(
        &format!("DELETE FROM drafts WHERE {MATCH_TARGET}"),
        params![
            target.kind,
            target.case_id.unwrap_or(0),
            target.session_id.unwrap_or(0)
        ],
    )?;
    Ok(())
}

type TargetKey = (String, Option<i64>, Option<i64>);

/// 還沒寫入資料庫的草稿，每個目標只留最新的一份。只在記憶體裡，不寫進任何檔案。
#[derive(Default)]
pub struct Unwritten(Mutex<HashMap<TargetKey, String>>);

impl Unwritten {
    fn key(target: Target<'_>) -> TargetKey {
        (target.kind.to_string(), target.case_id, target.session_id)
    }

    /// 別處出錯而留下的鎖不影響這裡：結束前的補寫一定要能進行
    fn drafts(&self) -> MutexGuard<'_, HashMap<TargetKey, String>> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }

    /// 記下剛輸入的內容
    pub fn keep(&self, target: Target<'_>, content: String) -> Result<(), DraftError> {
        target.validate()?;
        if content.len() > MAX_CONTENT_BYTES {
            return Err(DraftError::TooLarge);
        }
        self.drafts().insert(Self::key(target), content);
        Ok(())
    }

    /// 這份內容已經寫入資料庫。之後又輸入了別的內容時，較新的那一份留著
    pub fn written(&self, target: Target<'_>, content: &str) {
        let mut drafts = self.drafts();
        let key = Self::key(target);
        if drafts.get(&key).is_some_and(|kept| kept == content) {
            drafts.remove(&key);
        }
    }

    /// 還沒寫入的內容。寫入失敗後回到表單時，它比資料庫裡的新
    pub fn latest(&self, target: Target<'_>) -> Option<String> {
        self.drafts().get(&Self::key(target)).cloned()
    }

    pub fn is_empty(&self) -> bool {
        self.drafts().is_empty()
    }

    /// 草稿已捨棄
    pub fn forget(&self, target: Target<'_>) {
        self.drafts().remove(&Self::key(target));
    }

    /// 個案已刪除。編號之後可能由新的個案沿用，留著會變成別人的草稿
    pub fn forget_case(&self, id: i64) {
        self.drafts()
            .retain(|(_, case_id, _), _| *case_id != Some(id));
    }

    /// 紀錄已刪除，理由同上
    pub fn forget_session(&self, id: i64) {
        self.drafts()
            .retain(|(_, _, session_id), _| *session_id != Some(id));
    }

    /// 開啟資料庫時呼叫：之前留下的屬於另一個資料庫，或還原前的內容
    pub fn clear(&self) {
        self.drafts().clear();
    }

    /// 程式結束前補寫。回傳寫不進去的份數
    pub fn write_all(&self, conn: &Connection) -> usize {
        let drafts = std::mem::take(&mut *self.drafts());
        drafts
            .iter()
            .filter(|((kind, case_id, session_id), content)| {
                save(conn, Target::new(kind, *case_id, *session_id), content).is_err()
            })
            .count()
    }
}

/// 個案被刪除時，連同它與它底下紀錄的草稿一起刪除。
/// 要在刪除該個案的紀錄之前呼叫。
pub fn discard_for_case(conn: &Connection, case_id: i64) -> Result<(), DraftError> {
    conn.execute(
        "DELETE FROM drafts
         WHERE case_id = ?1
            OR session_id IN (SELECT id FROM sessions WHERE case_id = ?1)",
        params![case_id],
    )?;
    Ok(())
}

/// 紀錄被刪除時，連同它的草稿一起刪除
pub fn discard_for_session(conn: &Connection, session_id: i64) -> Result<(), DraftError> {
    conn.execute(
        "DELETE FROM drafts WHERE session_id = ?1",
        params![session_id],
    )?;
    Ok(())
}

/// 把舊版存在 localStorage 的草稿（鍵名與內容）移進資料庫，回傳實際移入的份數。
///
/// - 鍵名不是草稿、內容不是 JSON、或對應的個案與紀錄已不存在的，一律略過。
/// - 資料庫裡同一個目標已有草稿時保留資料庫的那份（它比較新）。
/// - 全部在同一個交易裡完成：失敗時一份都不會寫入，呼叫端就不該清除原本的草稿。
pub fn import_legacy(conn: &Connection, entries: &[(String, String)]) -> Result<usize, DraftError> {
    let transaction = conn.unchecked_transaction()?;
    let mut imported = 0;

    for (key, content) in entries {
        if content.len() > MAX_CONTENT_BYTES
            || serde_json::from_str::<serde_json::Value>(content).is_err()
        {
            continue;
        }
        let Some(target) = legacy_target(&transaction, key)? else {
            continue;
        };
        if load(&transaction, target)?.is_some() {
            continue;
        }
        save(&transaction, target, content)?;
        imported += 1;
    }

    transaction.commit()?;
    Ok(imported)
}

/// 舊版鍵名對應到哪一個目標；不是草稿鍵名或對象已不存在時回傳 `None`
fn legacy_target(conn: &Connection, key: &str) -> Result<Option<Target<'static>>, DraftError> {
    if key == LEGACY_NEW_CASE {
        return Ok(Some(Target::new("new_case", None, None)));
    }
    if key == LEGACY_NEW_SESSION {
        // 舊版的新增紀錄草稿不分個案，全程式共用一份
        return Ok(Some(Target::new("new_session", None, None)));
    }
    if let Some(id) = legacy_id(key, LEGACY_EDIT_CASE_PREFIX) {
        let exists: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM cases WHERE id = ?1)",
            params![id],
            |row| row.get(0),
        )?;
        return Ok(exists.then(|| Target::new("edit_case", Some(id), None)));
    }
    if let Some(id) = legacy_id(key, LEGACY_EDIT_SESSION_PREFIX) {
        let case_id: Option<i64> = conn
            .query_row(
                "SELECT case_id FROM sessions WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?;
        return Ok(case_id.map(|case_id| Target::new("edit_session", Some(case_id), Some(id))));
    }
    Ok(None)
}

/// 取出鍵名結尾的編號，例如 `editCaseForm_autosave_12` 的 12
fn legacy_id(key: &str, prefix: &str) -> Option<i64> {
    let digits = key.strip_prefix(prefix)?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|id| *id > 0)
}
