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

// 無法轉換或複製的原因。畫面上的文字由前端依代碼與語言顯示。
/// 資料庫旁邊有尚未完成的寫入
pub const DATABASE_PENDING_WRITES: &str = "DATABASE_PENDING_WRITES";
/// 資料庫檔案沒有內容
pub const DATABASE_EMPTY: &str = "DATABASE_EMPTY";
/// 寫入的檔案與來源不一致
pub const DATABASE_COPY_MISMATCH: &str = "DATABASE_COPY_MISMATCH";
/// 要寫入的位置已經有另一個資料庫
pub const DATABASE_ALREADY_EXISTS: &str = "DATABASE_ALREADY_EXISTS";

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

/// 使用者選過的檔名（不一定是 [`FILE_NAME`]）。舊版的 `.db` 已經升級過時用旁邊的 `.tndb`。
/// 檔案不在時仍回傳這個路徑，介面才能說明找不到哪一個檔案。
pub fn locate_named(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    if has_tndb_extension(&path) {
        return path;
    }
    let upgraded = path.with_extension("tndb");
    if upgraded.exists() {
        upgraded
    } else {
        path
    }
}

/// 設定裡記的資料庫位置。`file` 是舊設定沒有記的檔名，這時用預設的檔名。
/// 使用者選過資料夾時，即使資料夾暫時不在（例如外接硬碟沒接）也回傳那裡的路徑，
/// 不可改用 `default_dir` 裡的資料庫：那可能是搬移前留下的舊資料。
///
/// 每次都要重新判斷，不可只在啟動時算一次：硬碟晚一點才接上時，那裡可能是舊版的 `.db`。
pub fn saved_path(dir: Option<&str>, file: Option<&str>, default_dir: &Path) -> PathBuf {
    match (dir, file) {
        (Some(dir), Some(name)) => locate_named(Path::new(dir), name),
        (Some(dir), None) => locate(Path::new(dir)),
        (None, _) => locate(default_dir),
    }
}

/// 資料夾路徑只有磁碟代號（`E:`）時補上斜線。少了斜線，Windows 會當成「E 槽目前的資料夾」，
/// 而從檔案總管開啟檔案時，那會是被開啟的檔案所在的資料夾，不是磁碟的最上層。
pub fn folder_path(dir: &str) -> String {
    let dir = dir.trim();
    match dir.as_bytes() {
        [letter, b':'] if letter.is_ascii_alphabetic() => format!("{dir}\\"),
        _ => dir.to_owned(),
    }
}

/// 資料庫的識別碼，用來分辨兩個檔案是不是同一個資料庫。不需要密碼。
///
/// 用的是 SQLCipher 建立資料庫時隨機產生、存在開頭的 salt。備份、升級、修改密碼之後都不變。
/// 檔案不在、讀不到或不是加密的資料庫時回傳 `None`。
pub fn database_id(path: &Path) -> Option<String> {
    let offset = if is_tndb_file(path).ok()? {
        HEADER_SIZE as u64
    } else {
        0
    };
    let mut file = File::open(path).ok()?;
    file.seek(SeekFrom::Start(offset)).ok()?;
    let mut salt = [0u8; 16];
    file.read_exact(&mut salt).ok()?;
    if &salt == b"SQLite format 3\0" {
        return None;
    }
    Some(salt.iter().map(|byte| format!("{byte:02x}")).collect())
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

/// SQLite 可能在資料庫旁邊留下的檔案。
pub fn sidecars(path: &Path) -> [PathBuf; 3] {
    ["-journal", "-wal", "-shm"].map(|suffix| sidecar(path, suffix))
}

/// 資料庫旁邊尚未完成寫入的日誌檔（有內容的才算），回傳它們的字尾。
fn pending_writes(path: &Path) -> Vec<&'static str> {
    ["-journal", "-wal"]
        .into_iter()
        .filter(|suffix| fs::metadata(sidecar(path, suffix)).is_ok_and(|m| m.len() > 0))
        .collect()
}

/// 檔案在，但裡面沒有資料庫：0 位元組，或只有 `.tndb` 的檔頭。同步沒有完成、複製中斷或
/// 磁碟空間不足都可能留下這種檔案。
///
/// SQLite 會把它當成新的資料庫，任何密碼都能開啟，所以要在開啟之前先檢查；
/// 開啟 0 位元組的 `.tndb` 還會補上檔頭，改動原本的檔案。
pub fn is_empty_database(path: &Path) -> io::Result<bool> {
    Ok(match fs::metadata(path)?.len() {
        0 => true,
        length => length == HEADER_SIZE as u64 && is_tndb_file(path)?,
    })
}

/// 同 [`is_empty_database`]，但看的是已開啟的連線。第一次建立到一半就中斷的檔案有大小，
/// SQLite 開啟時才會退回成沒有內容，這時任何密碼也都能開啟。
pub fn has_no_content(conn: &Connection) -> rusqlite::Result<bool> {
    let pages: i64 = conn.query_row("PRAGMA page_count", [], |row| row.get(0))?;
    Ok(pages == 0)
}

/// 在沒有內容的檔案的位置建立新資料庫之前，先移除它與旁邊留下的日誌檔。留著的話，
/// 檔頭裡以前的還原資料會被當成新資料庫的。檔案有內容時不動它，回傳 `false`。
pub fn discard_empty_database(path: &Path) -> io::Result<bool> {
    if !path.exists() || !is_empty_database(path)? {
        return Ok(false);
    }
    for file in sidecars(path) {
        match fs::remove_file(file) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    fs::remove_file(path)?;
    Ok(true)
}

/// 來源旁邊若留有未完成寫入的日誌檔，直接複製會得到不一致的資料庫，所以拒絕。
/// 以密碼正常開啟一次（SQLite 會自動回復）之後日誌檔就會消失。
pub(crate) fn ensure_no_pending_writes(path: &Path) -> io::Result<()> {
    match pending_writes(path).first() {
        Some(suffix) => {
            eprintln!("有尚未完成的寫入：{}", sidecar(path, suffix).display());
            Err(io::Error::other(DATABASE_PENDING_WRITES))
        }
        None => Ok(()),
    }
}

/// `a` 從 `src_offset` 起的內容，是否與 `dst` 從 `dst_offset` 起的內容完全相同。
fn same_content(
    a: &mut File,
    src_offset: u64,
    dst: &Path,
    dst_offset: u64,
    progress: &mut dyn FnMut(u64),
) -> io::Result<bool> {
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
        progress(n as u64);
    }
    Ok(true)
}

/// 改名後把資料夾也落盤，改名本身才不會在斷電時遺失。Windows 上沒有對應做法。
pub(crate) fn sync_parent_dir(path: &Path) {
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
    write_with_progress(src, src_offset, dst, prefix, &mut |_, _| {})
}

/// 同 [`write_atomically`]，過程中以（已完成，全部）回報進度。寫入與比對各算一半。
fn write_with_progress(
    src: &Path,
    src_offset: u64,
    dst: &Path,
    prefix: &[u8],
    progress: &mut dyn FnMut(u64, u64),
) -> io::Result<()> {
    let mut input = File::open(src)?;
    write_from(
        &mut input,
        src_offset,
        dst,
        prefix,
        &mut || Ok(()),
        progress,
    )
}

/// 複製期間來源被改動，寫出的內容與來源不一致。
#[derive(Debug)]
struct ContentMismatch;

impl fmt::Display for ContentMismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(DATABASE_COPY_MISMATCH)
    }
}

impl std::error::Error for ContentMismatch {}

/// 是否因為複製期間有人寫入來源而失敗。比對時檔案變短（SQLite 收回空間）會讀不到預期的
/// 長度。Windows 上 SQLite 寫入時會鎖住檔案的一小段，這時讀取會得到 ERROR_LOCK_VIOLATION。
fn changed_while_copying(error: &io::Error) -> bool {
    const ERROR_LOCK_VIOLATION: i32 = 33;
    error.get_ref().is_some_and(|e| e.is::<ContentMismatch>())
        || error.kind() == io::ErrorKind::UnexpectedEof
        || (cfg!(windows) && error.raw_os_error() == Some(ERROR_LOCK_VIOLATION))
}

/// 複製的主體：寫入暫存檔、落盤、呼叫 `copied`、比對，最後改名成 `dst`。
/// `copied` 在全部寫完、還沒開始比對時呼叫一次，回傳錯誤就中止。
fn write_from(
    input: &mut File,
    src_offset: u64,
    dst: &Path,
    prefix: &[u8],
    copied: &mut dyn FnMut() -> io::Result<()>,
    progress: &mut dyn FnMut(u64, u64),
) -> io::Result<()> {
    let total = input.metadata()?.len().saturating_sub(src_offset) * 2;
    let mut done = 0u64;
    let mut advance = |bytes: u64| {
        done += bytes;
        progress(done, total);
    };
    let tmp = sidecar(dst, ".tmp");
    let result = (|| {
        input.seek(SeekFrom::Start(src_offset))?;
        let mut out = File::create(&tmp)?;
        out.write_all(prefix)?;
        let mut buffer = vec![0u8; 1 << 20];
        loop {
            let read = match input.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => read,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            };
            out.write_all(&buffer[..read])?;
            advance(read as u64);
        }
        out.sync_all()?;
        drop(out);
        copied()?;
        if !same_content(input, src_offset, &tmp, prefix.len() as u64, &mut advance)? {
            return Err(io::Error::other(ContentMismatch));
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

/// 在沒有人寫入資料庫的時候執行傳入的動作。程式內就是先取得資料庫連線的鎖：
/// 每個會寫入的指令都持有這個鎖，拿得到就表示沒有寫到一半的交易。
pub type WhileIdle<'a> = &'a dyn Fn(&mut dyn FnMut());

/// 不擋住寫入時最多試幾次
const TRIES_WITHOUT_BLOCKING: u32 = 3;

/// 複製使用中的資料庫，期間不必擋住其他人讀寫，備份大檔案時程式才不會停住。
/// 期間有人寫入時重新複製；試了幾次都遇到寫入，才擋住寫入再複製一次。
fn write_open_database(
    src: &Path,
    src_offset: u64,
    dst: &Path,
    while_idle: WhileIdle,
    progress: &mut dyn FnMut(u64, u64),
) -> io::Result<()> {
    for _ in 0..TRIES_WITHOUT_BLOCKING {
        match write_without_blocking(src, src_offset, dst, while_idle, progress) {
            Err(error) if changed_while_copying(&error) => {}
            result => return result,
        }
    }
    let mut result = Ok(());
    while_idle(&mut || {
        result = ensure_no_pending_writes(src)
            .and_then(|()| write_with_progress(src, src_offset, dst, &[], progress));
    });
    result
}

/// 全部複製完的那一刻確認沒有寫到一半的交易，接著逐位元組比對。每個位置的內容在
/// 複製時與比對時都相同，表示在那一刻也相同，所以複本就是資料庫在那一刻的內容。
/// 期間有人寫入時比對不會通過。
fn write_without_blocking(
    src: &Path,
    src_offset: u64,
    dst: &Path,
    while_idle: WhileIdle,
    progress: &mut dyn FnMut(u64, u64),
) -> io::Result<()> {
    let mut input = File::open(src)?;
    let result = write_from(
        &mut input,
        src_offset,
        dst,
        &[],
        &mut || {
            let mut pending = Ok(());
            while_idle(&mut || pending = ensure_no_pending_writes(src));
            pending
        },
        progress,
    );
    // macOS 與 Linux 上，關閉檔案會連帶解除本程式對同一個檔案的鎖定，
    // 所以要在 SQLite 沒有使用檔案的時候才關
    let mut input = Some(input);
    while_idle(&mut || drop(input.take()));
    result
}

/// 複製使用中的資料庫檔（`.tndb` 或 `.db`），過程中以（已完成，全部）回報進度。
/// 做法見 [`write_open_database`]。
pub fn copy_open_database(
    src: &Path,
    dst: &Path,
    while_idle: WhileIdle,
    progress: &mut dyn FnMut(u64, u64),
) -> io::Result<()> {
    write_open_database(src, 0, dst, while_idle, progress)
}

/// `.db` → `.tndb`：加上空白檔頭，資料庫內容原樣複製。不需要密碼，`db` 不會被改動。
/// `tndb` 已存在時會被取代（改名是最後一步）。
pub fn db_to_tndb(db: &Path, tndb: &Path) -> io::Result<()> {
    if is_empty_database(db)? {
        return Err(io::Error::new(io::ErrorKind::InvalidData, DATABASE_EMPTY));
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
    ensure_valid_header(tndb)?;
    ensure_no_pending_writes(tndb)?;
    write_atomically(tndb, HEADER_SIZE as u64, db, &[])
}

/// 同 [`tndb_to_db`]，用於使用中的資料庫。做法見 [`write_open_database`]。
pub fn open_tndb_to_db(tndb: &Path, db: &Path, while_idle: WhileIdle) -> io::Result<()> {
    let mut valid = Ok(());
    while_idle(&mut || valid = ensure_valid_header(tndb));
    valid?;
    write_open_database(tndb, HEADER_SIZE as u64, db, while_idle, &mut |_, _| {})
}

fn ensure_valid_header(tndb: &Path) -> io::Result<()> {
    let mut head = [0u8; HEADER_SIZE];
    File::open(tndb)?.read_exact(&mut head).map_err(|e| {
        if e.kind() == io::ErrorKind::UnexpectedEof {
            io::Error::new(io::ErrorKind::InvalidData, "不是 .tndb 檔")
        } else {
            e
        }
    })?;
    Header::from_bytes(&head)
        .map(|_| ())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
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

impl UpgradeError {
    /// 系統回報的原因，不含畫面上已有的說明
    pub fn detail(&self) -> Option<String> {
        match self {
            Self::WrongPasswordOrCorrupt => None,
            Self::Database(e) | Self::Verify(e) => Some(e.to_string()),
            Self::Io(e) => Some(e.to_string()),
        }
    }
}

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

/// 兩個檔案的內容是否完全相同
pub fn is_identical(a: &Path, b: &Path) -> io::Result<bool> {
    same_content(&mut File::open(a)?, 0, b, 0, &mut |_| {})
}

/// 原樣複製一個資料庫檔（`.tndb` 或 `.db`）：寫暫存檔、落盤、逐位元組比對後才改名。
/// 來源有尚未完成的寫入時拒絕。`dst` 已存在時會被取代。
pub fn copy_verified(src: &Path, dst: &Path) -> io::Result<()> {
    ensure_no_pending_writes(src)?;
    write_atomically(src, 0, dst, &[])
}

/// 連同未完成寫入的日誌檔一起原樣複製，兩者放在一起時仍可由 SQLite 回復成一致的內容。
/// 只用在無法先正常開啟資料庫、又必須保留它的時候（還原備份前保留目前的資料）。
pub fn copy_with_pending_writes(src: &Path, dst: &Path) -> io::Result<()> {
    write_atomically(src, 0, dst, &[])?;
    for suffix in pending_writes(src) {
        write_atomically(&sidecar(src, suffix), 0, &sidecar(dst, suffix), &[])?;
    }
    Ok(())
}

/// 把 v1.6.x 的 `.db` 轉換成 `tndb`，資料庫的結構不變。升級結構見 `upgrade::upgrade_legacy`。
///
/// 1. 先以密碼開啟舊檔：確認密碼正確，也讓 SQLite 回復上次沒寫完的交易。
/// 2. 加上檔頭轉成 `.tndb`（寫暫存檔、比對、改名）。
/// 3. 以同一組密碼開啟新檔確認可用；不行就移除新檔。
///
/// 原本的 `.db` 會原封不動留在原處。
pub fn convert_legacy(db: &Path, tndb: &Path, password: &str) -> Result<(), UpgradeError> {
    check_legacy_password(db, password)?;

    db_to_tndb(db, tndb).map_err(UpgradeError::Io)?;

    if let Err(e) = super::open_existing(tndb, password) {
        let _ = fs::remove_file(tndb);
        return Err(UpgradeError::Verify(e));
    }
    Ok(())
}
