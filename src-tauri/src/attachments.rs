//! 附件：檔案內容以 BLOB 存在加密資料庫的 `attachments` 資料表，
//! 不再以明文放在資料庫旁、以個案姓名命名的 `attachments/` 資料夾。
//!
//! 個案的附件欄位（attachment_1 至 3、family_genogram）存的是附件的「參照」，
//! 格式為 `attachment:<編號>/<檔名>`。舊版（1.6.x）存的是相對於資料庫資料夾的路徑，
//! 例如 `attachments/王小明/報告.pdf`，由 [`import_legacy_slot`] 移入資料庫後改為參照。
//!
//! 寫入與讀出都以串流進行（SQLite 的 incremental blob I/O），大檔案不需整份放進記憶體。

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension, MAIN_DB};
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
const IN_MEMORY_BYTES: u64 = 64 * 1024 * 1024;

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
            AttachmentError::Io(error) => write!(f, "附件檔案讀寫失敗：{error}"),
            AttachmentError::Database(error) => write!(f, "附件存取失敗：{error}"),
        }
    }
}

impl std::error::Error for AttachmentError {}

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

/// 把檔名整理成各平台都能用的單一檔名（去掉路徑與不合法的字元）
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
        trimmed.chars().take(200).collect()
    }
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

/// 讀出附件的基本資料；不存在時回傳 `None`
pub fn info(conn: &Connection, id: i64) -> Result<Option<Info>> {
    Ok(conn
        .query_row(
            "SELECT id, case_id, session_id, file_name, mime_type, size, sha256, source
             FROM attachments WHERE id = ?1",
            params![id],
            |row| {
                Ok(Info {
                    id: row.get(0)?,
                    case_id: row.get(1)?,
                    session_id: row.get(2)?,
                    file_name: row.get(3)?,
                    mime_type: row.get(4)?,
                    size: row.get::<_, i64>(5)?.max(0) as u64,
                    sha256: row.get(6)?,
                    source: row.get(7)?,
                })
            },
        )
        .optional()?)
}

/// 列出個案的附件；給 `session_id` 時只列該次紀錄的附件
pub fn list(conn: &Connection, case_id: i64, session_id: Option<i64>) -> Result<Vec<Info>> {
    let mut statement = conn.prepare(
        "SELECT id FROM attachments
         WHERE case_id = ?1 AND (?2 IS NULL OR session_id = ?2)
         ORDER BY id",
    )?;
    let ids: Vec<i64> = statement
        .query_map(params![case_id, session_id], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut result = Vec::with_capacity(ids.len());
    for id in ids {
        if let Some(found) = info(conn, id)? {
            result.push(found);
        }
    }
    Ok(result)
}

/// 把附件內容寫到 `writer`，同時核對雜湊值。回傳寫出的位元組數。
///
/// 內容與存入時不符時回傳 [`AttachmentError::Corrupted`]；
/// 這時 `writer` 已收到不完整或錯誤的內容，呼叫端要自行丟棄。
pub fn write_to(conn: &Connection, id: i64, writer: &mut dyn Write) -> Result<u64> {
    let found = info(conn, id)?.ok_or(AttachmentError::Invalid("找不到附件"))?;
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

/// 讀出整份附件內容
pub fn read_all(conn: &Connection, id: i64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    write_to(conn, id, &mut bytes)?;
    Ok(bytes)
}

/// 刪除附件；回傳是否真的刪到
pub fn delete(conn: &Connection, id: i64) -> Result<bool> {
    Ok(conn.execute("DELETE FROM attachments WHERE id = ?1", params![id])? > 0)
}

/// 刪除個案時，連同它所有的附件一起刪除（程式沒有開外鍵，不能靠 ON DELETE CASCADE）
pub fn delete_for_case(conn: &Connection, case_id: i64) -> Result<usize> {
    Ok(conn.execute(
        "DELETE FROM attachments WHERE case_id = ?1",
        params![case_id],
    )?)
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
        let Some(path) = resolve_legacy_path(db_dir, &source) else {
            continue;
        };
        if !path.is_file() || paths.contains(&path) {
            continue;
        }
        // 內容與存進資料庫的一致才算原檔；之後被換掉的檔案不碰
        if file_sha256(&path)? == sha256 {
            paths.push(path);
        }
    }
    Ok(paths)
}

/// 刪除已移入資料庫的舊版原檔，再移除因此變空的資料夾。回傳刪除的檔案數。
///
/// 只刪 [`legacy_originals`] 列出的檔案；附件資料夾裡其他檔案（例如沒有對應到個案的）不動。
pub fn delete_legacy_originals(conn: &Connection, db_dir: &Path) -> Result<usize> {
    let originals = legacy_originals(conn, db_dir)?;
    let mut removed = 0;
    for path in &originals {
        fs::remove_file(path)?;
        removed += 1;
    }

    // 由深到淺移除變空的資料夾，最後是 attachments/ 本身
    let root = db_dir.join(LEGACY_DIR);
    let mut directories: Vec<PathBuf> = originals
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
    Ok(removed)
}

// ---------------------------------------------------------------------------
// 程式內部的設定值（app_meta）
// ---------------------------------------------------------------------------

/// 使用者選擇保留舊版原檔時記下的鍵
pub const KEEP_LEGACY_ORIGINALS_KEY: &str = "legacy_attachments.keep_originals";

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
