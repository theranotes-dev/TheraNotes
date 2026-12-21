//! 背景自動整理：刪除資料後把空出來的頁面還給檔案系統。
//!
//! 採用 SQLite 的漸進式回收（`auto_vacuum = INCREMENTAL`）：刪除資料時空頁先記在待回收清單，
//! 之後每次只回收一小批，使用時感覺不到停頓。不設使用者入口，也不顯示進度。
use rusqlite::Connection;

/// 每批回收的頁數。4 KB 的頁面下約 1 MB，實測每批只需數毫秒。
pub const BATCH_PAGES: u32 = 256;
/// 待回收的空間超過這個大小才開始回收，避免為了零星的空頁反覆改寫檔案。
pub const START_THRESHOLD_BYTES: u64 = 8 * 1024 * 1024;

const AUTO_VACUUM_INCREMENTAL: i64 = 2;

/// 讀取數值型的 pragma。SQLCipher 會把部分 pragma（例如 `page_size`）以文字回傳，兩種都接受。
fn pragma_i64(conn: &Connection, name: &str) -> rusqlite::Result<i64> {
    use rusqlite::types::{Type, ValueRef};
    conn.query_row(&format!("PRAGMA {name}"), [], |row| {
        match row.get_ref(0)? {
            ValueRef::Integer(value) => Ok(value),
            ValueRef::Text(text) => std::str::from_utf8(text)
                .ok()
                .and_then(|text| text.trim().parse().ok())
                .ok_or_else(|| rusqlite::Error::InvalidColumnType(0, name.to_string(), Type::Text)),
            other => Err(rusqlite::Error::InvalidColumnType(
                0,
                name.to_string(),
                other.data_type(),
            )),
        }
    })
}

/// 資料庫是否已設為漸進式回收。
pub fn is_incremental(conn: &Connection) -> rusqlite::Result<bool> {
    Ok(pragma_i64(conn, "auto_vacuum")? == AUTO_VACUUM_INCREMENTAL)
}

/// 新資料庫：必須在建立第一張資料表之前呼叫，設定才會寫進檔案。
pub fn prepare_new_database(conn: &Connection) -> rusqlite::Result<()> {
    conn.pragma_update(None, "auto_vacuum", "INCREMENTAL")
}

/// 既有的資料庫若還不是漸進式回收，切換過去。切換需要重寫整個檔案一次（`VACUUM`），
/// 所以只在還沒切換時做；回傳這次是否做了切換。
///
/// `VACUUM` 是先寫到暫存檔再換回來，中途中斷時資料庫維持原狀。
pub fn ensure_incremental(conn: &Connection) -> rusqlite::Result<bool> {
    if is_incremental(conn)? {
        return Ok(false);
    }
    conn.pragma_update(None, "auto_vacuum", "INCREMENTAL")?;
    conn.execute_batch("VACUUM")?;
    Ok(true)
}

/// 待回收的空間（位元組）。
pub fn reclaimable_bytes(conn: &Connection) -> rusqlite::Result<u64> {
    let pages = pragma_i64(conn, "freelist_count")?.max(0) as u64;
    let page_size = pragma_i64(conn, "page_size")?.max(0) as u64;
    Ok(pages * page_size)
}

/// 回收最多 `pages` 頁。
fn reclaim_pages(conn: &Connection, pages: u32) -> rusqlite::Result<()> {
    // 這個 pragma 每回收一頁回傳一列，必須讀到結束才會回收完指定的頁數
    let mut statement = conn.prepare(&format!("PRAGMA incremental_vacuum({pages})"))?;
    let mut rows = statement.query([])?;
    while rows.next()?.is_some() {}
    Ok(())
}

/// 分批回收的狀態：超過門檻才開始，開始後持續到待回收清單清空為止。
#[derive(Debug, Default)]
pub struct Reclaimer {
    active: bool,
}

impl Reclaimer {
    pub fn new() -> Self {
        Self::default()
    }

    /// 是否正在回收（下一批可以很快接著做）。
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// 做一批。回傳這一批之後是否還有要回收的。
    ///
    /// 資料庫不是漸進式回收、或正在交易當中時什麼都不做。
    pub fn step(&mut self, conn: &Connection) -> rusqlite::Result<bool> {
        if !conn.is_autocommit() || !is_incremental(conn)? {
            self.active = false;
            return Ok(false);
        }
        let pending = reclaimable_bytes(conn)?;
        if pending == 0 || (!self.active && pending <= START_THRESHOLD_BYTES) {
            self.active = false;
            return Ok(false);
        }
        reclaim_pages(conn, BATCH_PAGES)?;
        self.active = pragma_i64(conn, "freelist_count")? > 0;
        Ok(self.active)
    }
}
