//! 密碼與還原碼的日期紀錄，以及還原碼檔案的預設儲存位置。
//!
//! 日期存在資料庫的 `app_meta`（跟著資料庫走，搬到另一台電腦也看得到），格式 `YYYY-MM-DD`。
//! 這些紀錄只供設定頁顯示，寫入失敗不影響修改密碼或發放還原碼本身。

use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};

/// 上次設定或修改密碼的日期
pub const PASSWORD_CHANGED_KEY: &str = "security.password_changed_at";
/// 目前這組還原碼的發放日期
pub const RECOVERY_ISSUED_KEY: &str = "security.recovery_issued_at";

/// 今天的日期（本地時間）
pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// 把 `key` 的日期記為今天。
pub fn record_today(conn: &Connection, key: &str) -> rusqlite::Result<()> {
    record(conn, key, &today())
}

/// 把 `key` 的日期記為 `date`。
pub fn record(conn: &Connection, key: &str, date: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO app_meta (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value,
             updated_at = datetime('now', 'localtime')",
        params![key, date],
    )?;
    Ok(())
}

/// 讀出 `key` 的日期；沒有紀錄（例如由舊版升級的資料庫）或讀取失敗時回傳 `None`。
pub fn recorded(conn: &Connection, key: &str) -> Option<String> {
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

/// 還原碼文字檔的預設儲存資料夾：依序取 `candidates` 中第一個存在、
/// 而且不是資料庫所在資料夾（也不在它底下）的資料夾。
///
/// 還原碼與資料庫放在一起（例如同一個雲端同步資料夾），拿到資料夾的人就能開啟資料庫，
/// 所以預設位置要避開。都不合適時回傳 `None`，由系統的儲存對話框自己決定。
pub fn default_code_dir(db_dir: &Path, candidates: &[PathBuf]) -> Option<PathBuf> {
    let db_dir = db_dir
        .canonicalize()
        .unwrap_or_else(|_| db_dir.to_path_buf());
    candidates
        .iter()
        .filter(|dir| dir.is_dir())
        .find(|dir| {
            let dir = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
            !dir.starts_with(&db_dir)
        })
        .cloned()
}

/// 檢查還原碼檔案的儲存路徑：只接受 `.txt`，避免這個指令被拿來寫其他類型的檔案。
pub fn is_text_file_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("txt"))
}
