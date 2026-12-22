//! 附件：檔案內容以 BLOB 存在加密資料庫的 `attachments` 資料表，
//! 不再以明文放在資料庫旁、以個案姓名命名的 `attachments/` 資料夾。
//!
//! 個案的附件欄位（attachment_1 至 3、family_genogram）存的是附件的「參照」，
//! 格式為 `attachment:<編號>/<檔名>`。舊版（1.6.x）存的是相對於資料庫資料夾的路徑，
//! 例如 `attachments/王小明/報告.pdf`，由 [`import_legacy_slot`] 移入資料庫後改為參照。
//!
//! 2.0 起每位個案的附件不限數量，附件頁直接列出資料表的內容（[`list_for_case`]），
//! 新增的附件不再寫進 attachment_1 至 3；只有家庭圖仍以參照指向其中一份附件。
//!
//! 寫入與讀出都以串流進行（SQLite 的 incremental blob I/O），大檔案不需整份放進記憶體。

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension, MAIN_DB};
use serde::Serialize;
use sha2::{Digest, Sha256};

/// 附件參照的開頭
pub const REF_PREFIX: &str = "attachment:";

/// 使用者新增附件的大小上限，沿用 1.6.x 的 10 MB
pub const MAX_UPLOAD_BYTES: u64 = 10 * 1024 * 1024;

/// 單一附件能存進資料庫的上限。SQLite 單一欄位最大約 1 GB（SQLITE_MAX_LENGTH），
/// 留一些餘裕。只有移入舊附件時可能遇到，使用者新增的附件受 [`MAX_UPLOAD_BYTES`] 限制。
pub const MAX_STORED_BYTES: u64 = 900 * 1024 * 1024;

/// 個案資料表中存放附件的欄位
pub const CASE_SLOTS: [&str; 4] = [
    "attachment_1",
    "attachment_2",
    "attachment_3",
    "family_genogram",
];

/// 舊版附件資料夾的名稱（相對於資料庫所在資料夾）
pub const LEGACY_DIR: &str = "attachments";

/// 串流複製時每次搬運的大小
const CHUNK: usize = 256 * 1024;

/// 這個大小以下的附件先整份讀進記憶體再一次寫入，比串流快數倍
/// （串流要先寫一份全 0 的內容再覆蓋）。使用者新增的附件都在這個範圍內。
pub const IN_MEMORY_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug)]
pub enum AttachmentError {
    /// 檔案超過大小上限
    TooLarge {
        size: u64,
        limit: u64,
    },
    /// 讀到的位元組數與宣告的大小不同（檔案在讀取途中被改動）
    SizeMismatch {
        expected: u64,
        actual: u64,
    },
    /// 資料庫裡的內容與存入時的雜湊值不符
    Corrupted,
    /// 參照或欄位名稱不正確
    Invalid(&'static str),
    /// 附件已不在資料庫裡
    NotFound,
    /// 不接受的檔案類型
    UnsupportedType,
    Io(io::Error),
    Database(rusqlite::Error),
}

impl std::fmt::Display for AttachmentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AttachmentError::TooLarge { limit, .. } => {
                write!(f, "檔案大小超過 {} MB 限制", limit / 1024 / 1024)
            }
            AttachmentError::SizeMismatch { .. } => {
                write!(f, "檔案於讀取途中有變動，請再試一次")
            }
            AttachmentError::Corrupted => write!(f, "附件內容與存入時不一致，無法開啟"),
            AttachmentError::Invalid(reason) => write!(f, "附件資料不正確：{reason}"),
            AttachmentError::NotFound => write!(f, "找不到附件"),
            AttachmentError::UnsupportedType => write!(f, "不支援的檔案類型"),
            AttachmentError::Io(error) => write!(f, "附件檔案讀寫失敗：{error}"),
            AttachmentError::Database(error) => write!(f, "附件存取失敗：{error}"),
        }
    }
}

impl std::error::Error for AttachmentError {}

impl AttachmentError {
    /// 給畫面用的錯誤代碼，文字由前端依語言顯示；沒有對應代碼的回傳原本的說明
    pub fn code(&self) -> String {
        match self {
            AttachmentError::TooLarge { .. } => "ATTACHMENT_TOO_LARGE".into(),
            AttachmentError::SizeMismatch { .. } => "ATTACHMENT_CHANGED".into(),
            AttachmentError::Corrupted => "ATTACHMENT_DAMAGED".into(),
            AttachmentError::NotFound => "ATTACHMENT_NOT_FOUND".into(),
            AttachmentError::UnsupportedType => "ATTACHMENT_TYPE".into(),
            AttachmentError::Io(error) if error.kind() == io::ErrorKind::NotFound => {
                "ATTACHMENT_NOT_FOUND".into()
            }
            AttachmentError::Io(error) if error.kind() == io::ErrorKind::StorageFull => {
                "ATTACHMENT_DISK_FULL".into()
            }
            AttachmentError::Io(error) if is_blocked(error) => "ATTACHMENT_ACCESS".into(),
            AttachmentError::Database(rusqlite::Error::SqliteFailure(error, _))
                if error.code == rusqlite::ErrorCode::DiskFull =>
            {
                "ATTACHMENT_DISK_FULL".into()
            }
            other => other.to_string(),
        }
    }
}

/// 沒有權限，或檔案正被其他程式使用
fn is_blocked(error: &io::Error) -> bool {
    // Windows 的 ERROR_SHARING_VIOLATION 與 ERROR_LOCK_VIOLATION
    let in_use = cfg!(windows) && matches!(error.raw_os_error(), Some(32 | 33));
    in_use || error.kind() == io::ErrorKind::PermissionDenied
}

impl From<io::Error> for AttachmentError {
    fn from(error: io::Error) -> Self {
        AttachmentError::Io(error)
    }
}

impl From<rusqlite::Error> for AttachmentError {
    fn from(error: rusqlite::Error) -> Self {
        AttachmentError::Database(error)
    }
}

pub type Result<T> = std::result::Result<T, AttachmentError>;

/// 新附件要掛在哪裡、叫什麼名字
#[derive(Debug, Clone, Copy)]
pub struct NewAttachment<'a> {
    pub case_id: i64,
    pub session_id: Option<i64>,
    pub file_name: &'a str,
    /// 從舊版移入時，原本的相對路徑
    pub source: Option<&'a str>,
}

/// 附件的基本資料（不含內容）
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    pub id: i64,
    pub case_id: i64,
    pub session_id: Option<i64>,
    pub file_name: String,
    pub mime_type: Option<String>,
    pub size: u64,
    pub sha256: String,
    pub source: Option<String>,
    /// 存入的時間（本地時間，YYYY-MM-DD HH:MM:SS）
    pub created_at: String,
}

/// 使用者可以新增的檔案類型
pub const UPLOAD_EXTENSIONS: [&str; 10] = [
    "jpg", "jpeg", "png", "gif", "bmp", "webp", "pdf", "txt", "doc", "docx",
];

/// 依副檔名確認是可以新增的類型
pub fn check_type(file_name: &str) -> Result<()> {
    let extension = Path::new(file_name)
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    match extension {
        Some(extension) if UPLOAD_EXTENSIONS.contains(&extension.as_str()) => Ok(()),
        _ => Err(AttachmentError::UnsupportedType),
    }
}

/// 組出存在個案欄位裡的參照
pub fn make_ref(id: i64, file_name: &str) -> String {
    format!("{REF_PREFIX}{id}/{file_name}")
}

/// 是否為資料庫附件的參照（不是舊版的檔案路徑）
pub fn is_ref(value: &str) -> bool {
    value.starts_with(REF_PREFIX)
}

/// 從參照取出附件編號
pub fn parse_ref(value: &str) -> Option<i64> {
    let rest = value.strip_prefix(REF_PREFIX)?;
    let digits = rest.split('/').next()?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|id| *id > 0)
}

/// 依副檔名推測檔案類型；不認得的回傳 `None`
pub fn mime_for(file_name: &str) -> Option<&'static str> {
    let extension = Path::new(file_name)
        .extension()?
        .to_str()?
        .to_ascii_lowercase();
    Some(match extension.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "webp" => "image/webp",
        "pdf" => "application/pdf",
        "txt" => "text/plain",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        _ => return None,
    })
}

/// 檔名最多保留幾個字
const MAX_NAME_CHARS: usize = 200;

/// 把檔名整理成各平台都能用的單一檔名（去掉路徑與不合法的字元）。太長時縮短主檔名，保留副檔名
pub fn safe_file_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or("");
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches(['.', ' ']);
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        "attachment".to_string()
    } else {
        shorten(trimmed)
    }
}

fn shorten(name: &str) -> String {
    let length = name.chars().count();
    if length <= MAX_NAME_CHARS {
        return name.to_string();
    }
    let extension: String = match name.rsplit_once('.') {
        Some((_, extension)) if extension.chars().count() <= 10 => format!(".{extension}"),
        _ => String::new(),
    };
    let stem: String = name
        .chars()
        .take(MAX_NAME_CHARS - extension.chars().count())
        .collect();
    format!("{stem}{extension}")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// 從 `reader` 讀入恰好 `size` 位元組存成新附件，回傳附件編號。
///
/// 在一個 savepoint 裡完成：途中失敗時不會留下半份附件。
pub fn add_from_reader(
    conn: &Connection,
    attachment: NewAttachment<'_>,
    reader: &mut dyn Read,
    size: u64,
) -> Result<i64> {
    if size > MAX_STORED_BYTES {
        return Err(AttachmentError::TooLarge {
            size,
            limit: MAX_STORED_BYTES,
        });
    }
    if attachment.case_id <= 0 || attachment.session_id.is_some_and(|id| id <= 0) {
        return Err(AttachmentError::Invalid("個案或紀錄編號不正確"));
    }
    let file_name = safe_file_name(attachment.file_name);

    // 用 savepoint 而不是交易，呼叫端已在交易中時也能使用
    conn.execute_batch("SAVEPOINT attachment_add")?;
    match store(conn, attachment, &file_name, reader, size) {
        Ok(id) => {
            conn.execute_batch("RELEASE attachment_add")?;
            Ok(id)
        }
        Err(error) => {
            let _ = conn.execute_batch("ROLLBACK TO attachment_add; RELEASE attachment_add");
            Err(error)
        }
    }
}

fn store(
    conn: &Connection,
    attachment: NewAttachment<'_>,
    file_name: &str,
    reader: &mut dyn Read,
    size: u64,
) -> Result<i64> {
    if size <= IN_MEMORY_BYTES {
        return store_in_memory(conn, attachment, file_name, reader, size);
    }
    conn.execute(
        "INSERT INTO attachments (case_id, session_id, file_name, mime_type, size, sha256, source, data)
         VALUES (?1, ?2, ?3, ?4, ?5, '', ?6, zeroblob(?5))",
        params![
            attachment.case_id,
            attachment.session_id,
            file_name,
            mime_for(file_name),
            size as i64,
            attachment.source,
        ],
    )?;
    let id = conn.last_insert_rowid();

    let mut hasher = Sha256::new();
    {
        let mut blob = conn.blob_open(MAIN_DB, c"attachments", c"data", id, false)?;
        let mut buffer = vec![0u8; CHUNK];
        let mut written: u64 = 0;
        loop {
            let read = reader.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            if written + read as u64 > size {
                return Err(AttachmentError::SizeMismatch {
                    expected: size,
                    actual: written + read as u64,
                });
            }
            blob.write_all(&buffer[..read])?;
            hasher.update(&buffer[..read]);
            written += read as u64;
        }
        if written != size {
            return Err(AttachmentError::SizeMismatch {
                expected: size,
                actual: written,
            });
        }
    }

    conn.execute(
        "UPDATE attachments SET sha256 = ?1 WHERE id = ?2",
        params![hex(&hasher.finalize()), id],
    )?;
    Ok(id)
}

fn store_in_memory(
    conn: &Connection,
    attachment: NewAttachment<'_>,
    file_name: &str,
    reader: &mut dyn Read,
    size: u64,
) -> Result<i64> {
    let mut bytes = Vec::with_capacity(size as usize);
    // 多讀一個位元組，才知道來源是否比宣告的大
    reader.take(size + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != size {
        return Err(AttachmentError::SizeMismatch {
            expected: size,
            actual: bytes.len() as u64,
        });
    }
    conn.execute(
        "INSERT INTO attachments (case_id, session_id, file_name, mime_type, size, sha256, source, data)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            attachment.case_id,
            attachment.session_id,
            file_name,
            mime_for(file_name),
            size as i64,
            hex(&Sha256::digest(&bytes)),
            attachment.source,
            bytes,
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// 把整份內容存成新附件，回傳附件編號
pub fn add_bytes(conn: &Connection, attachment: NewAttachment<'_>, bytes: &[u8]) -> Result<i64> {
    add_from_reader(conn, attachment, &mut &bytes[..], bytes.len() as u64)
}

/// 把磁碟上的檔案存成新附件，回傳附件編號。超過 `limit` 時拒絕。
pub fn add_file(
    conn: &Connection,
    attachment: NewAttachment<'_>,
    path: &Path,
    limit: u64,
) -> Result<i64> {
    let mut file = fs::File::open(path)?;
    let size = file.metadata()?.len();
    if size > limit {
        return Err(AttachmentError::TooLarge { size, limit });
    }
    add_from_reader(conn, attachment, &mut file, size)
}

/// 讀出使用者要新增的檔案，回傳檔名與內容。
///
/// 讀檔可能很慢（尚未下載的雲端檔案、網路資料夾），所以不需要資料庫連線，呼叫端讀完再存入。
pub fn read_upload(path: &Path) -> Result<(String, Vec<u8>)> {
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    check_type(&file_name)?;
    if !path.is_file() {
        return Err(AttachmentError::NotFound);
    }
    let file = fs::File::open(path)?;
    let size = file.metadata()?.len();
    let too_large = |size| AttachmentError::TooLarge {
        size,
        limit: MAX_UPLOAD_BYTES,
    };
    if size > MAX_UPLOAD_BYTES {
        return Err(too_large(size));
    }
    // 讀取途中檔案變大時也不超過上限
    let mut bytes = Vec::with_capacity(size as usize);
    file.take(MAX_UPLOAD_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_UPLOAD_BYTES {
        return Err(too_large(bytes.len() as u64));
    }
    Ok((file_name, bytes))
}

const INFO_COLUMNS: &str =
    "id, case_id, session_id, file_name, mime_type, size, sha256, source, created_at";

fn info_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Info> {
    Ok(Info {
        id: row.get(0)?,
        case_id: row.get(1)?,
        session_id: row.get(2)?,
        file_name: row.get(3)?,
        mime_type: row.get(4)?,
        size: row.get::<_, i64>(5)?.max(0) as u64,
        sha256: row.get(6)?,
        source: row.get(7)?,
        created_at: row.get(8)?,
    })
}

/// 讀出附件的基本資料；不存在時回傳 `None`
pub fn info(conn: &Connection, id: i64) -> Result<Option<Info>> {
    Ok(conn
        .query_row(
            &format!("SELECT {INFO_COLUMNS} FROM attachments WHERE id = ?1"),
            params![id],
            info_from_row,
        )
        .optional()?)
}

/// 列出個案的附件，先加入的在前；給 `session_id` 時只列該次紀錄的附件
pub fn list(conn: &Connection, case_id: i64, session_id: Option<i64>) -> Result<Vec<Info>> {
    let mut statement = conn.prepare(&format!(
        "SELECT {INFO_COLUMNS} FROM attachments
         WHERE case_id = ?1 AND (?2 IS NULL OR session_id = ?2)
         ORDER BY created_at, id"
    ))?;
    let rows = statement.query_map(params![case_id, session_id], info_from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// 附件頁的一列：資料庫裡的附件，或還沒能移入的舊版檔案
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// 參照；尚未移入的舊版附件是原本的相對路徑
    pub reference: String,
    /// 資料庫裡的編號；尚未移入的舊版附件沒有
    pub id: Option<i64>,
    pub session_id: Option<i64>,
    pub file_name: String,
    pub mime_type: Option<String>,
    /// 檔案大小；舊版附件的檔案不見時沒有
    pub size: Option<u64>,
    pub created_at: Option<String>,
    /// 刪除時會一併刪除留在舊版附件資料夾的原檔（開啟「同步刪除舊檔案」時才有）
    pub original: bool,
}

/// 個案的所有附件。資料庫裡的在前；個案欄位若還留著舊版路徑（移入失敗或檔案不見），接在後面。
pub fn list_for_case(conn: &Connection, db_dir: &Path, case_id: i64) -> Result<Vec<Entry>> {
    let stored = list(conn, case_id, None)?;
    let sync = deletes_originals(conn)?;
    let originals: Vec<bool> = stored
        .iter()
        .map(|info| Ok(sync && has_own_original(conn, db_dir, info)?))
        .collect::<Result<_>>()?;
    let mut entries: Vec<Entry> = stored
        .into_iter()
        .zip(originals)
        .map(|(info, original)| Entry {
            reference: make_ref(info.id, &info.file_name),
            id: Some(info.id),
            session_id: info.session_id,
            file_name: info.file_name,
            mime_type: info.mime_type,
            size: Some(info.size),
            created_at: Some(info.created_at),
            original,
        })
        .collect();
    for path in legacy_paths(conn, case_id)? {
        let file_name = display_name(&path);
        entries.push(Entry {
            id: None,
            session_id: None,
            mime_type: mime_for(&file_name).map(str::to_string),
            size: resolve_legacy_path(db_dir, &path)
                .and_then(|file| fs::metadata(file).ok())
                .filter(|metadata| metadata.is_file())
                .map(|metadata| metadata.len()),
            created_at: None,
            original: false,
            file_name,
            reference: path,
        });
    }
    Ok(entries)
}

/// 原檔是否還在磁碟上，而且只有這份附件用到（刪除附件時會一併刪除）。
/// 清單常常要讀，這裡不比對內容；內容改過的檔案在刪除時會留下
fn has_own_original(conn: &Connection, db_dir: &Path, found: &Info) -> Result<bool> {
    let Some(source) = &found.source else {
        return Ok(false);
    };
    if !resolve_legacy_path(db_dir, source).is_some_and(|file| file.is_file()) {
        return Ok(false);
    }
    let shared: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM attachments WHERE source = ?1 AND id <> ?2)",
        params![source, found.id],
        |row| row.get(0),
    )?;
    Ok(!shared
        && !pending_legacy(conn)?
            .iter()
            .any(|slot| &slot.path == source))
}

/// 個案欄位裡還沒移入資料庫的舊版路徑
fn legacy_paths(conn: &Connection, case_id: i64) -> Result<Vec<String>> {
    let values: Vec<Option<String>> = conn
        .query_row(
            &format!("SELECT {} FROM cases WHERE id = ?1", CASE_SLOTS.join(", ")),
            params![case_id],
            |row| (0..CASE_SLOTS.len()).map(|index| row.get(index)).collect(),
        )
        .optional()?
        .unwrap_or_default();
    let mut paths: Vec<String> = Vec::new();
    for value in values.into_iter().flatten() {
        if !value.trim().is_empty() && !is_ref(&value) && !paths.contains(&value) {
            paths.push(value);
        }
    }
    Ok(paths)
}

/// 個案所有附件的檔名，匯出時列出
pub fn names_for_case(conn: &Connection, case_id: i64) -> Result<Vec<String>> {
    let mut names: Vec<String> = list(conn, case_id, None)?
        .into_iter()
        .map(|info| info.file_name)
        .collect();
    names.extend(
        legacy_paths(conn, case_id)?
            .iter()
            .map(|path| display_name(path)),
    );
    Ok(names)
}

/// 把附件內容寫到 `writer`，同時核對雜湊值。回傳寫出的位元組數。
///
/// 內容與存入時不符時回傳 [`AttachmentError::Corrupted`]；
/// 這時 `writer` 已收到不完整或錯誤的內容，呼叫端要自行丟棄。
pub fn write_to(conn: &Connection, id: i64, writer: &mut dyn Write) -> Result<u64> {
    let found = info(conn, id)?.ok_or(AttachmentError::NotFound)?;
    let mut blob = conn.blob_open(MAIN_DB, c"attachments", c"data", id, true)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; CHUNK];
    let mut total: u64 = 0;
    loop {
        let read = blob.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        writer.write_all(&buffer[..read])?;
        total += read as u64;
    }
    if total != found.size || hex(&hasher.finalize()) != found.sha256 {
        return Err(AttachmentError::Corrupted);
    }
    Ok(total)
}

/// 把內容寫成 `target` 這個檔案。先寫到同一個資料夾的暫存檔，完整且核對無誤後才換上，
/// 途中失敗不會留下半份檔案，也不會動到原本同名的檔案。
pub fn save_as(target: &Path, write: impl FnOnce(&mut dyn Write) -> Result<u64>) -> Result<()> {
    let mut random = [0u8; 8];
    getrandom::fill(&mut random).map_err(|error| io::Error::other(error.to_string()))?;
    let mut name = target
        .file_name()
        .ok_or(AttachmentError::Invalid("沒有檔名"))?
        .to_os_string();
    name.push(format!(".{}.tmp", hex(&random)));
    let temporary = target.with_file_name(name);

    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        write(&mut file)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, target)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// 把附件取出到 `dir`，供其他程式檢視。檔案設為唯讀：取出的檔案關閉程式時會清除，
/// 在其他程式裡修改後存檔會遺失，唯讀時那些程式會提醒另存新檔。
pub fn extract_read_only(conn: &Connection, id: i64, dir: &Path) -> Result<PathBuf> {
    let found = info(conn, id)?.ok_or(AttachmentError::NotFound)?;
    fs::create_dir_all(dir)?;
    let path = dir.join(safe_file_name(&found.file_name));
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o400);
    }
    let mut file = options.open(&path)?;
    let written = write_to(conn, id, &mut file).and_then(|_| Ok(file.sync_all()?));
    drop(file);
    if let Err(error) = written {
        let _ = fs::remove_file(&path);
        return Err(error);
    }
    #[cfg(windows)]
    {
        let mut permissions = fs::metadata(&path)?.permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&path, permissions)?;
    }
    Ok(path)
}

/// 清除取出的檔案。仍被其他程式開著而刪不掉的留到下次。
pub fn clear_extracted(dir: &Path) {
    // Windows 上唯讀的檔案要先取消唯讀才刪得掉
    #[cfg(windows)]
    #[allow(clippy::permissions_set_readonly_false)]
    for folder in fs::read_dir(dir).into_iter().flatten().flatten() {
        for file in fs::read_dir(folder.path()).into_iter().flatten().flatten() {
            if let Ok(metadata) = file.metadata() {
                let mut permissions = metadata.permissions();
                permissions.set_readonly(false);
                let _ = fs::set_permissions(file.path(), permissions);
            }
        }
    }
    // 逐一刪除各次取出的資料夾，其中一個刪不掉時其他的仍會清除
    for folder in fs::read_dir(dir).into_iter().flatten().flatten() {
        let _ = fs::remove_dir_all(folder.path());
    }
    let _ = fs::remove_dir(dir);
}

/// 讀出整份附件內容
pub fn read_all(conn: &Connection, id: i64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    write_to(conn, id, &mut bytes)?;
    Ok(bytes)
}

/// 刪除附件，並清空指向它的個案欄位（家庭圖，或從 1.x 帶過來的附件欄位）。
/// `reference` 也可以是尚未移入的舊版路徑，這時清空欄位並刪除那個檔案。
/// 從 1.x 移入、原檔還留在磁碟上的，只有開啟「同步刪除舊檔案」時才一併刪除原檔。
pub fn remove(conn: &Connection, db_dir: &Path, case_id: i64, reference: &str) -> Result<()> {
    let transaction = conn.unchecked_transaction()?;
    if is_ref(reference) {
        let id = parse_ref(reference).ok_or(AttachmentError::Invalid("參照格式不正確"))?;
        let found = info(&transaction, id)?
            .filter(|found| found.case_id == case_id)
            .ok_or(AttachmentError::NotFound)?;
        transaction.execute("DELETE FROM attachments WHERE id = ?1", params![id])?;
        // 欄位裡的檔名可能與資料表的不同，只比對編號
        let prefix = format!("{REF_PREFIX}{id}/");
        for column in CASE_SLOTS {
            transaction.execute(
                &format!(
                    "UPDATE cases SET {column} = NULL
                     WHERE id = ?1 AND substr({column}, 1, ?2) = ?3"
                ),
                params![case_id, prefix.chars().count() as i64, prefix],
            )?;
        }
        // 刪不掉原檔時整件事取消，附件仍在，可以再試一次
        let original = if deletes_originals(&transaction)? {
            unchanged_original(db_dir, &found)?
        } else {
            None
        };
        if let (Some(path), Some(source)) = (original, &found.source) {
            if !legacy_file_in_use(&transaction, source)? {
                remove_legacy_files(db_dir, &[path])?;
            }
        }
        transaction.commit()?;
        return Ok(());
    }

    let mut cleared = 0;
    for column in CASE_SLOTS {
        cleared += transaction.execute(
            &format!("UPDATE cases SET {column} = NULL WHERE id = ?1 AND {column} = ?2"),
            params![case_id, reference],
        )?;
    }
    if cleared == 0 {
        return Err(AttachmentError::NotFound);
    }
    // 其他個案也指著同一個檔案時只清空欄位，不刪檔案
    if !legacy_file_in_use(&transaction, reference)? {
        if let Some(path) = resolve_legacy_path(db_dir, reference).filter(|path| path.is_file()) {
            remove_legacy_files(db_dir, &[path])?;
        }
    }
    transaction.commit()?;
    Ok(())
}

/// 改變附件屬於哪一次紀錄；`None` 表示只屬於個案
pub fn assign_session(conn: &Connection, id: i64, session_id: Option<i64>) -> Result<()> {
    if let Some(session_id) = session_id {
        let same_case: bool = conn.query_row(
            "SELECT EXISTS (
                 SELECT 1 FROM sessions
                 JOIN attachments ON attachments.case_id = sessions.case_id
                 WHERE sessions.id = ?1 AND attachments.id = ?2
             )",
            params![session_id, id],
            |row| row.get(0),
        )?;
        if !same_case {
            return Err(AttachmentError::NotFound);
        }
    }
    let changed = conn.execute(
        "UPDATE attachments SET session_id = ?1 WHERE id = ?2",
        params![session_id, id],
    )?;
    if changed == 0 {
        return Err(AttachmentError::NotFound);
    }
    Ok(())
}

/// 刪除個案時，連同它所有的附件一起刪除（程式沒有開外鍵，不能靠 ON DELETE CASCADE）。
///
/// 已移入的附件，原檔只有開啟「同步刪除舊檔案」時才刪。還沒移入的附件只存在於舊版附件資料夾，
/// 那個檔案就是附件本身，所以一併刪除。其他個案也在用的檔案都不刪。
/// 刪不掉時回傳錯誤，資料庫維持原樣。
pub fn delete_for_case(conn: &Connection, db_dir: &Path, case_id: i64) -> Result<usize> {
    let transaction = conn.unchecked_transaction()?;
    let mut candidates: Vec<(String, PathBuf)> = Vec::new();
    if deletes_originals(&transaction)? {
        for found in list(&transaction, case_id, None)? {
            if let (Some(path), Some(source)) =
                (unchanged_original(db_dir, &found)?, found.source.clone())
            {
                candidates.push((source, path));
            }
        }
    }
    for source in legacy_paths(&transaction, case_id)? {
        if let Some(path) = resolve_legacy_path(db_dir, &source).filter(|path| path.is_file()) {
            candidates.push((source, path));
        }
    }

    let deleted = transaction.execute(
        "DELETE FROM attachments WHERE case_id = ?1",
        params![case_id],
    )?;
    // 欄位也清空，下面才能判斷檔案是否還有其他個案在用
    for column in CASE_SLOTS {
        transaction.execute(
            &format!("UPDATE cases SET {column} = NULL WHERE id = ?1"),
            params![case_id],
        )?;
    }
    let mut files: Vec<PathBuf> = Vec::new();
    for (source, path) in candidates {
        if !files.contains(&path) && !legacy_file_in_use(&transaction, &source)? {
            files.push(path);
        }
    }
    remove_legacy_files(db_dir, &files)?;
    transaction.commit()?;
    Ok(deleted)
}

/// 刪除紀錄時，原本掛在這次紀錄的附件改為只屬於個案（與資料表的 ON DELETE SET NULL 相同）
pub fn detach_session(conn: &Connection, session_id: i64) -> Result<usize> {
    Ok(conn.execute(
        "UPDATE attachments SET session_id = NULL WHERE session_id = ?1",
        params![session_id],
    )?)
}

// ---------------------------------------------------------------------------
// 舊版附件的移入
// ---------------------------------------------------------------------------

/// 一個還存著舊版路徑的個案附件欄位
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegacySlot {
    pub case_id: i64,
    pub column: &'static str,
    pub path: String,
}

/// 單一欄位移入的結果
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotOutcome {
    /// 已移入，欄位改存這個參照
    Imported(String),
    /// 找不到檔案，欄位維持原樣
    Missing,
    /// 檔案太大，欄位維持原樣
    TooLarge,
    /// 路徑指向附件資料夾以外的地方，不處理
    Unsafe,
    /// 欄位在移入途中已被改動，不處理
    Changed,
}

/// 列出還存著舊版路徑（不是參照）的個案附件欄位
pub fn pending_legacy(conn: &Connection) -> Result<Vec<LegacySlot>> {
    let mut statement = conn.prepare(&format!(
        "SELECT id, {} FROM cases ORDER BY id",
        CASE_SLOTS.join(", ")
    ))?;
    let mut rows = statement.query([])?;
    let mut slots = Vec::new();
    while let Some(row) = rows.next()? {
        let case_id: i64 = row.get(0)?;
        for (index, column) in CASE_SLOTS.iter().enumerate() {
            let value: Option<String> = row.get(index + 1)?;
            if let Some(path) = value.filter(|v| !v.trim().is_empty() && !is_ref(v)) {
                slots.push(LegacySlot {
                    case_id,
                    column,
                    path,
                });
            }
        }
    }
    Ok(slots)
}

/// 把舊版的相對路徑對應到磁碟上的檔案。
///
/// 只接受 `attachments/` 底下、不含 `..` 或絕對路徑的路徑，
/// 而且實際位置（解開捷徑後）仍在附件資料夾內；否則回傳 `None`。
pub fn resolve_legacy_path(db_dir: &Path, relative: &str) -> Option<PathBuf> {
    let relative = Path::new(relative);
    let mut components = relative.components();
    match components.next() {
        Some(Component::Normal(first)) if first == LEGACY_DIR => {}
        _ => return None,
    }
    let mut depth = 0;
    for component in components {
        match component {
            Component::Normal(_) => depth += 1,
            _ => return None,
        }
    }
    if depth == 0 {
        return None;
    }

    let root = db_dir.join(LEGACY_DIR);
    let path = db_dir.join(relative);
    match (fs::canonicalize(&root), fs::canonicalize(&path)) {
        (Ok(root), Ok(real)) if real.starts_with(&root) && real.is_file() => Some(path),
        // 檔案不存在時無法解開捷徑，但路徑本身已確認在附件資料夾內
        (_, Err(_)) => Some(path),
        _ => None,
    }
}

/// 把一個舊版附件欄位移入資料庫。
///
/// 存入後從資料庫讀回並與原檔比對，一致才把欄位改成參照；
/// 存入、比對與改欄位在同一個交易裡完成，失敗時資料庫維持原樣。
/// 原檔不會被刪除，刪除由 [`delete_legacy_originals`] 另外處理。
pub fn import_legacy_slot(
    conn: &Connection,
    db_dir: &Path,
    slot: &LegacySlot,
) -> Result<SlotOutcome> {
    if !CASE_SLOTS.contains(&slot.column) {
        return Err(AttachmentError::Invalid("未知的附件欄位"));
    }
    let Some(path) = resolve_legacy_path(db_dir, &slot.path) else {
        return Ok(SlotOutcome::Unsafe);
    };
    let Ok(metadata) = fs::metadata(&path) else {
        return Ok(SlotOutcome::Missing);
    };
    if !metadata.is_file() {
        return Ok(SlotOutcome::Missing);
    }
    if metadata.len() > MAX_STORED_BYTES {
        return Ok(SlotOutcome::TooLarge);
    }

    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let original_hash = file_sha256(&path)?;

    let transaction = conn.unchecked_transaction()?;
    let id = add_file(
        &transaction,
        NewAttachment {
            case_id: slot.case_id,
            session_id: None,
            file_name: &file_name,
            source: Some(&slot.path),
        },
        &path,
        MAX_STORED_BYTES,
    )?;

    // 讀回比對：資料庫裡的內容必須與原檔一致
    let stored = info(&transaction, id)?.ok_or(AttachmentError::Corrupted)?;
    write_to(&transaction, id, &mut io::sink())?;
    if stored.sha256 != original_hash {
        return Err(AttachmentError::SizeMismatch {
            expected: metadata.len(),
            actual: stored.size,
        });
    }

    let reference = make_ref(id, &stored.file_name);
    let changed = transaction.execute(
        &format!(
            "UPDATE cases SET {column} = ?1 WHERE id = ?2 AND {column} = ?3",
            column = slot.column
        ),
        params![reference, slot.case_id, slot.path],
    )?;
    if changed != 1 {
        // 欄位已被改動（例如同時有人編輯），放棄這次移入
        return Ok(SlotOutcome::Changed);
    }
    transaction.commit()?;
    Ok(SlotOutcome::Imported(reference))
}

fn file_sha256(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; CHUNK];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex(&hasher.finalize()))
}

/// 已移入資料庫、原檔仍留在磁碟上且內容未變的舊版附件
pub fn legacy_originals(conn: &Connection, db_dir: &Path) -> Result<Vec<PathBuf>> {
    let mut statement = conn
        .prepare("SELECT source, sha256 FROM attachments WHERE source IS NOT NULL ORDER BY id")?;
    let rows: Vec<(String, String)> = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;

    let mut paths: Vec<PathBuf> = Vec::new();
    for (source, sha256) in rows {
        if let Some(path) = matching_file(db_dir, &source, &sha256)? {
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
    }
    Ok(paths)
}

/// 舊版路徑上的檔案。內容與存進資料庫的一致才算原檔；之後被換掉的檔案不碰
fn matching_file(db_dir: &Path, source: &str, sha256: &str) -> Result<Option<PathBuf>> {
    match resolve_legacy_path(db_dir, source).filter(|path| path.is_file()) {
        Some(path) if file_sha256(&path)? == sha256 => Ok(Some(path)),
        _ => Ok(None),
    }
}

/// 這份附件移入後仍留在磁碟上的原檔
fn unchanged_original(db_dir: &Path, found: &Info) -> Result<Option<PathBuf>> {
    match &found.source {
        Some(source) => matching_file(db_dir, source, &found.sha256),
        None => Ok(None),
    }
}

/// 是否還有附件或個案欄位用到這個舊版檔案
fn legacy_file_in_use(conn: &Connection, source: &str) -> Result<bool> {
    let stored: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM attachments WHERE source = ?1)",
        params![source],
        |row| row.get(0),
    )?;
    Ok(stored || pending_legacy(conn)?.iter().any(|slot| slot.path == source))
}

/// 刪除已移入資料庫的舊版原檔，再移除因此變空的資料夾。回傳刪除的檔案數。
///
/// 只刪 [`legacy_originals`] 列出的檔案；附件資料夾裡其他檔案（例如沒有對應到個案的）不動。
pub fn delete_legacy_originals(conn: &Connection, db_dir: &Path) -> Result<usize> {
    let originals = legacy_originals(conn, db_dir)?;
    remove_legacy_files(db_dir, &originals)?;
    Ok(originals.len())
}

/// 刪除舊版附件資料夾裡的檔案，再由深到淺移除因此變空的資料夾，最後是 attachments/ 本身。
///
/// 先把所有檔案改名：其中一個被其他程式開著時改名會失敗，這時全部改回原名，一個都不刪。
fn remove_legacy_files(db_dir: &Path, files: &[PathBuf]) -> Result<()> {
    let mut random = [0u8; 8];
    getrandom::fill(&mut random).map_err(|error| io::Error::other(error.to_string()))?;
    let suffix = format!(".{}.deleting", hex(&random));
    let renamed = |path: &Path| {
        let mut name = path.as_os_str().to_os_string();
        name.push(&suffix);
        PathBuf::from(name)
    };
    let restore = |paths: &[PathBuf]| {
        for path in paths {
            let _ = fs::rename(renamed(path), path);
        }
    };
    for (index, path) in files.iter().enumerate() {
        if let Err(error) = fs::rename(path, renamed(path)) {
            restore(&files[..index]);
            return Err(error.into());
        }
    }
    for (index, path) in files.iter().enumerate() {
        if let Err(error) = fs::remove_file(renamed(path)) {
            restore(&files[index..]);
            return Err(error.into());
        }
    }

    let root = db_dir.join(LEGACY_DIR);
    let mut directories: Vec<PathBuf> = files
        .iter()
        .flat_map(|path| path.ancestors().skip(1).map(Path::to_path_buf))
        .filter(|dir| dir.starts_with(&root))
        .collect();
    directories.sort_by_key(|dir| std::cmp::Reverse(dir.components().count()));
    directories.dedup();
    for dir in directories {
        // 不是空的就留著，失敗不影響結果
        let _ = fs::remove_dir(&dir);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 程式內部的設定值（app_meta）
// ---------------------------------------------------------------------------

/// 使用者選擇保留舊版原檔時記下的鍵
pub const KEEP_LEGACY_ORIGINALS_KEY: &str = "legacy_attachments.keep_originals";

/// 設定頁「同步刪除舊檔案」的鍵：刪除附件或個案時一併刪除原檔。
/// 預設關閉：移入後，程式與留在磁碟上的原檔就不再有關聯，只刪除資料庫裡的附件
const SYNC_LEGACY_DELETION_KEY: &str = "legacy_attachments.sync_deletion";

/// 上次告訴使用者「有幾個檔案沒有移入」時的數量
const UNMOVED_REPORTED_KEY: &str = "legacy_attachments.unmoved_reported";

/// 記下沒有移入的檔案數，回傳是否要告訴使用者。
///
/// 沒有移入的檔案每次登入都會再試一次（例如使用者把附件資料夾補回來了），
/// 數量沒有變多時就不必每次登入都說。
pub fn note_unmoved(conn: &Connection, count: usize) -> Result<bool> {
    let reported = meta_get(conn, UNMOVED_REPORTED_KEY)?
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0);
    if count != reported {
        meta_set(conn, UNMOVED_REPORTED_KEY, &count.to_string())?;
    }
    Ok(count > reported)
}

pub fn deletes_originals(conn: &Connection) -> Result<bool> {
    Ok(meta_get(conn, SYNC_LEGACY_DELETION_KEY)?.as_deref() == Some("1"))
}

pub fn set_deletes_originals(conn: &Connection, enabled: bool) -> Result<()> {
    meta_set(
        conn,
        SYNC_LEGACY_DELETION_KEY,
        if enabled { "1" } else { "0" },
    )
}

pub fn meta_get(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT value FROM app_meta WHERE key = ?1",
            params![key],
            |row| row.get(0),
        )
        .optional()?
        .flatten())
}

pub fn meta_set(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO app_meta (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value,
             updated_at = datetime('now', 'localtime')",
        params![key, value],
    )?;
    Ok(())
}

/// 附件欄位在畫面或匯出時顯示的名稱：只留檔名，不顯示參照或舊版的資料夾路徑
pub fn display_name(value: &str) -> String {
    value
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(value)
        .to_string()
}
