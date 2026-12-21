//! 舊版 `.db` 與 `.tndb` 之間的轉換，以及資料庫檔的定位與開啟。
//!
//! `.db` → `.tndb` 只是在前面加上檔頭，資料庫內容原樣複製，所以不需要密碼；
//! 去掉檔頭就轉回 `.db`。兩個方向都先寫入同資料夾的暫存檔、落盤、比對無誤後才改名，
//! 中途被強制結束時，正式檔名底下不會出現不完整的檔案，來源檔也不會被改動。
use super::header::{Header, HEADER_SIZE, MAGIC};
use super::vfs;
use rusqlite::{Connection, OpenFlags};
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// 2.0 的資料庫檔名。
pub const FILE_NAME: &str = "TheraNotes.tndb";
/// v1.6.x 的資料庫檔名。
pub const LEGACY_FILE_NAME: &str = "TheraNotes.db";

/// 副檔名是否為 `.tndb`（不分大小寫）。
pub fn has_tndb_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("tndb"))
}

/// 檔案開頭是否為 `.tndb` 的識別字串。以內容判斷，不看副檔名。
pub fn is_tndb_file(path: &Path) -> io::Result<bool> {
    let mut magic = [0u8; MAGIC.len()];
    let mut f = File::open(path)?;
    match f.read_exact(&mut magic) {
        Ok(()) => Ok(&magic == MAGIC),
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
        Err(e) => Err(e),
    }
}

/// 資料夾內應該使用的資料庫檔：已有 `.tndb` 就用它；只有舊版 `.db` 時回傳舊檔
/// （登入時會升級）；兩者都沒有時回傳 `.tndb`，供建立新資料庫。
pub fn locate(dir: &Path) -> PathBuf {
    let tndb = dir.join(FILE_NAME);
    if tndb.exists() {
        return tndb;
    }
    let legacy = dir.join(LEGACY_FILE_NAME);
    if legacy.exists() {
        return legacy;
    }
    tndb
}

/// 依副檔名選擇讀寫層開啟資料庫檔（不存在則建立）。尚未套用密碼。
pub fn open_file(path: &Path) -> rusqlite::Result<Connection> {
    if has_tndb_extension(path) {
        vfs::register();
        Connection::open_with_flags_and_vfs(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE,
            vfs::VFS_NAME,
        )
    } else {
        Connection::open(path)
    }
}

fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    path.with_file_name(name)
}

/// 來源旁邊若留有未完成寫入的日誌檔，直接複製會得到不一致的資料庫，所以拒絕。
/// 以密碼正常開啟一次（SQLite 會自動回復）之後日誌檔就會消失。
fn ensure_no_pending_writes(path: &Path) -> io::Result<()> {
    for suffix in ["-journal", "-wal"] {
        let p = sidecar(path, suffix);
        if fs::metadata(&p).map(|m| m.len() > 0).unwrap_or(false) {
            return Err(io::Error::other(format!(
                "{} 有尚未完成的寫入（{}），請先正常開啟一次資料庫",
                path.display(),
                p.display()
            )));
        }
    }
    Ok(())
}

/// `src` 從 `src_offset` 起的內容，是否與 `dst` 從 `dst_offset` 起的內容完全相同。
fn same_content(src: &Path, src_offset: u64, dst: &Path, dst_offset: u64) -> io::Result<bool> {
    let mut a = File::open(src)?;
    let mut b = File::open(dst)?;
    let (la, lb) = (a.metadata()?.len(), b.metadata()?.len());
    if la < src_offset || lb < dst_offset || la - src_offset != lb - dst_offset {
        return Ok(false);
    }
    a.seek(SeekFrom::Start(src_offset))?;
    b.seek(SeekFrom::Start(dst_offset))?;
    let mut ba = vec![0u8; 1 << 16];
    let mut bb = vec![0u8; 1 << 16];
    let mut left = la - src_offset;
    while left > 0 {
        let n = left.min(ba.len() as u64) as usize;
        a.read_exact(&mut ba[..n])?;
        b.read_exact(&mut bb[..n])?;
        if ba[..n] != bb[..n] {
            return Ok(false);
        }
        left -= n as u64;
    }
    Ok(true)
}

/// 改名後把資料夾也落盤，改名本身才不會在斷電時遺失。Windows 上沒有對應做法。
fn sync_parent_dir(path: &Path) {
    #[cfg(unix)]
    if let Some(dir) = path.parent() {
        if let Ok(d) = File::open(dir) {
            let _ = d.sync_all();
        }
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// 寫入暫存檔、落盤、比對，最後才改名成 `dst`。失敗時移除暫存檔，`dst` 不受影響。
fn write_atomically(src: &Path, src_offset: u64, dst: &Path, prefix: &[u8]) -> io::Result<()> {
    let tmp = sidecar(dst, ".tmp");
    let result = (|| {
        let mut input = File::open(src)?;
        input.seek(SeekFrom::Start(src_offset))?;
        let mut out = File::create(&tmp)?;
        out.write_all(prefix)?;
        io::copy(&mut input, &mut out)?;
        out.sync_all()?;
        drop(out);
        if !same_content(src, src_offset, &tmp, prefix.len() as u64)? {
            return Err(io::Error::other("轉換後的內容與來源不一致"));
        }
        fs::rename(&tmp, dst)?;
        sync_parent_dir(dst);
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// `.db` → `.tndb`：加上空白檔頭，資料庫內容原樣複製。不需要密碼，`db` 不會被改動。
/// `tndb` 已存在時會被取代（改名是最後一步）。
pub fn db_to_tndb(db: &Path, tndb: &Path) -> io::Result<()> {
    if fs::metadata(db)?.len() == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "來源資料庫是空的",
        ));
    }
    if is_tndb_file(db)? {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "來源已經是 .tndb",
        ));
    }
    ensure_no_pending_writes(db)?;
    write_atomically(db, 0, tndb, &Header::new().to_bytes())
}

/// `.tndb` → `.db`：去掉檔頭，讓其他 SQLCipher 工具可以開啟。`tndb` 不會被改動。
/// 還原資料放在檔頭，所以匯出的 `.db` 不含還原資料。
pub fn tndb_to_db(tndb: &Path, db: &Path) -> io::Result<()> {
    let mut head = [0u8; HEADER_SIZE];
    File::open(tndb)?.read_exact(&mut head).map_err(|e| {
        if e.kind() == io::ErrorKind::UnexpectedEof {
            io::Error::new(io::ErrorKind::InvalidData, "不是 .tndb 檔")
        } else {
            e
        }
    })?;
    Header::from_bytes(&head).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    ensure_no_pending_writes(tndb)?;
    write_atomically(tndb, HEADER_SIZE as u64, db, &[])
}

/// 舊版資料庫升級失敗的原因。任何一種情況下，原本的 `.db` 都沒有被改動。
#[derive(Debug)]
pub enum UpgradeError {
    /// 密碼錯誤，或檔案不是有效的資料庫。尚未開始轉換。
    WrongPasswordOrCorrupt,
    /// 開啟舊資料庫時發生其他錯誤。
    Database(rusqlite::Error),
    /// 讀寫檔案失敗。
    Io(io::Error),
    /// 轉換出的檔案無法以同一組密碼開啟；該檔已移除。
    Verify(rusqlite::Error),
}

impl fmt::Display for UpgradeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongPasswordOrCorrupt => write!(f, "資料庫密碼錯誤或檔案已損毀"),
            Self::Database(e) => write!(f, "無法開啟舊版資料庫：{e}"),
            Self::Io(e) => write!(f, "升級資料庫檔案失敗：{e}"),
            Self::Verify(e) => write!(f, "升級後的資料庫無法開啟，已保留原本的資料庫：{e}"),
        }
    }
}

impl std::error::Error for UpgradeError {}

fn is_not_a_database(e: &rusqlite::Error) -> bool {
    matches!(
        e,
        rusqlite::Error::SqliteFailure(f, _) if f.code == rusqlite::ErrorCode::NotADatabase
    )
}

/// 以密碼開啟 v1.6.x 的 `.db` 一次：確認密碼正確，也讓 SQLite 回復上次沒寫完的交易。
/// 不做其他更動。
pub fn check_legacy_password(db: &Path, password: &str) -> Result<(), UpgradeError> {
    let conn = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(UpgradeError::Database)?;
    conn.pragma_update(None, "key", password)
        .map_err(UpgradeError::Database)?;
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))
        .map_err(|e| {
            if is_not_a_database(&e) {
                UpgradeError::WrongPasswordOrCorrupt
            } else {
                UpgradeError::Database(e)
            }
        })
}

/// 原樣複製一個資料庫檔（`.tndb` 或 `.db`）：寫暫存檔、落盤、逐位元組比對後才改名。
/// 來源有尚未完成的寫入時拒絕。`dst` 已存在時會被取代。
pub fn copy_verified(src: &Path, dst: &Path) -> io::Result<()> {
    ensure_no_pending_writes(src)?;
    write_atomically(src, 0, dst, &[])
}

/// 把 v1.6.x 的 `.db` 升級成同資料夾、同檔名的 `.tndb`，回傳新檔的路徑。
///
/// 1. 先以密碼開啟舊檔：確認密碼正確，也讓 SQLite 回復上次沒寫完的交易。
/// 2. 加上檔頭轉成 `.tndb`（寫暫存檔、比對、改名）。
/// 3. 以同一組密碼開啟新檔確認可用；不行就移除新檔。
///
/// 原本的 `.db` 會原封不動留在原處。旁邊已經有 `.tndb` 時視為升級過，直接回傳它。
pub fn upgrade_legacy(db: &Path, password: &str) -> Result<PathBuf, UpgradeError> {
    let tndb = db.with_extension("tndb");
    if tndb.exists() {
        return Ok(tndb);
    }

    check_legacy_password(db, password)?;

    db_to_tndb(db, &tndb).map_err(UpgradeError::Io)?;

    if let Err(e) = super::open(&tndb, password) {
        let _ = fs::remove_file(&tndb);
        return Err(UpgradeError::Verify(e));
    }
    Ok(tndb)
}
