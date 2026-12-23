//! 每位個案各自調整要顯示哪些欄位（個案頁的「調整欄位」）。
//!
//! 只存與預設不同的選擇：沒有調整過的欄位跟著設定的「表單欄位」走，之後改了預設也會跟著改。
//! 隱藏欄位不會刪除內容。匯出檔仍照設定的「表單欄位」。

use std::collections::BTreeMap;

use rusqlite::{params, Connection, OptionalExtension, Result};

/// 欄位的代號（與設定的「表單欄位」選項相同）與是否顯示
pub type Choices = BTreeMap<String, bool>;

/// 個案不存在
pub const CASE_NOT_FOUND: &str = "CASE_NOT_FOUND";

/// 這位個案調整過的欄位
pub fn list(conn: &Connection, case_id: i64) -> Result<Choices> {
    conn.prepare_cached("SELECT field, shown FROM case_fields WHERE case_id = ?1")?
        .query_map(params![case_id], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}

/// 換成這份選擇；空的就是恢復預設。回傳 false 表示個案不存在，沒有存入。
pub fn save(conn: &Connection, case_id: i64, choices: &Choices) -> Result<bool> {
    let transaction = conn.unchecked_transaction()?;
    let exists = transaction
        .query_row(
            "SELECT 1 FROM cases WHERE id = ?1",
            params![case_id],
            |_| Ok(()),
        )
        .optional()?
        .is_some();
    if !exists {
        return Ok(false);
    }
    forget_case(&transaction, case_id)?;
    for (field, shown) in choices {
        transaction.execute(
            "INSERT INTO case_fields (case_id, field, shown) VALUES (?1, ?2, ?3)",
            params![case_id, field, shown],
        )?;
    }
    transaction.commit()?;
    Ok(true)
}

/// 刪除個案時一併清除
pub fn forget_case(conn: &Connection, case_id: i64) -> Result<()> {
    conn.execute(
        "DELETE FROM case_fields WHERE case_id = ?1",
        params![case_id],
    )?;
    Ok(())
}
