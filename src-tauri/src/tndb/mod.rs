//! `.tndb`：TheraNotes 2.0 的單一檔案資料庫格式。
//!
//! 檔案 = 4096 位元組的 TheraNotes 檔頭 + 原樣的 SQLCipher 資料庫。
//! 檔頭用來放識別字串、格式版本與還原資料；資料庫本身的加密方式沒有改變。
//!
//! - [`header`]：檔頭的格式。
//! - [`vfs`]：跳過檔頭的 SQLite 讀寫層，以及在資料庫開啟期間讀寫檔頭的方法。
//! - [`recovery`]：還原碼，以及存放在檔頭的還原資料。
//! - [`convert`]：舊版 `.db` 的升級、匯出為 `.db`，以及資料庫檔的定位。
//! - [`maintenance`]：背景自動整理（漸進式回收空間）。
//!
//! 這個格式一旦隨正式版發布就不能更動既有欄位的意義。要擴充時請提高
//! [`header::FORMAT_VERSION`]，並保留讀取舊版本的能力。
pub mod convert;
pub mod header;
pub mod recovery;
pub mod vfs;
// 放在最後，避免與同時進行的其他變更改到同一行
pub mod maintenance;

use rusqlite::{Connection, OpenFlags};
use std::path::Path;

/// 開啟 `.tndb`（不存在則建立）並套用密碼。密碼錯誤或檔案不是 `.tndb` 時回傳錯誤。
pub fn open(path: &Path, password: &str) -> rusqlite::Result<Connection> {
    open_with_flags(
        path,
        password,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE,
    )
}

/// 同 [`open`]，但檔案不存在時回傳錯誤，不建立新的。
pub fn open_existing(path: &Path, password: &str) -> rusqlite::Result<Connection> {
    open_with_flags(path, password, OpenFlags::SQLITE_OPEN_READ_WRITE)
}

fn open_with_flags(path: &Path, password: &str, flags: OpenFlags) -> rusqlite::Result<Connection> {
    vfs::register();
    let conn = Connection::open_with_flags_and_vfs(path, flags, vfs::VFS_NAME)?;
    conn.pragma_update(None, "key", password)?;
    // 實際讀一次才知道密碼對不對
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))?;
    Ok(conn)
}

/// 以 32 位元組的資料庫金鑰（不經密碼）開啟既有的 `.tndb`。以還原碼重設密碼時使用。
pub fn open_with_key(path: &Path, key: &[u8; 32]) -> rusqlite::Result<Connection> {
    vfs::register();
    let conn = Connection::open_with_flags_and_vfs(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE,
        vfs::VFS_NAME,
    )?;
    let mut pragma = zeroize::Zeroizing::new(String::with_capacity(3 + 64));
    pragma.push_str("x'");
    for byte in key {
        use std::fmt::Write;
        let _ = write!(pragma, "{byte:02x}");
    }
    pragma.push('\'');
    conn.pragma_update(None, "key", pragma.as_str())?;
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))?;
    Ok(conn)
}
