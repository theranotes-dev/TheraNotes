//! 還原碼與還原資料。
//!
//! 還原資料放在 `.tndb` 檔頭的兩個槽裡，內容是「以還原碼加密的資料庫金鑰」。
//! 存的是 SQLCipher 由密碼導出的 32 位元組金鑰，不是密碼本身：長度固定，不洩漏密碼長度；
//! 還原碼外洩時對方也拿不到密碼原文。加密時一併驗證資料庫的鹽，還原資料因此不能搬到
//! 別的檔案使用。
//!
//! 兩個槽平時存同一份還原資料，各附一個以資料庫金鑰計算的驗證標記；登入後由
//! [`reconcile`] 比對，壞掉或過期的那一槽用完好的補回。
//!
//! 還原資料的格式（固定 89 位元組）一旦隨正式版發布就不能更動；要改請用新的版本位元組。
//!
//! | 位移 | 長度 | 內容 |
//! | --- | --- | --- |
//! | 0 | 1 | 版本，目前為 1 |
//! | 1 | 16 | 導出加密金鑰用的鹽 |
//! | 17 | 24 | XChaCha20-Poly1305 的隨機數 |
//! | 41 | 48 | 密文（32 位元組金鑰加上 16 位元組驗證碼） |
use super::header::{Header, SlotTag, FORMAT_VERSION, HEADER_SIZE, MAGIC, TAG_SIZE};
use super::vfs;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use hkdf::Hkdf;
use rusqlite::Connection;
use sha2::{Sha256, Sha512};
use std::fmt;
use std::io::Read;
use std::path::Path;
use zeroize::Zeroizing;

/// 還原碼使用的字元：排除容易混淆的 0、O、1、I、L。
const ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
/// 還原碼的字元數（不含連字號）。31 種字元取 24 個，約 119 位元。
const CODE_LENGTH: usize = 24;
const BLOB_VERSION: u8 = 1;
const BLOB_LENGTH: usize = 1 + 16 + 24 + 32 + 16;
/// SQLCipher 4 預設的 PBKDF2 次數。
const SQLCIPHER_KDF_ITERATIONS: u32 = 256_000;

/// SQLCipher 由密碼導出的資料庫金鑰。離開作用域時清除。
pub type DbKey = Zeroizing<[u8; 32]>;
/// 資料庫的鹽（資料庫本體的前 16 位元組）。
pub type DbSalt = [u8; 16];

#[derive(Debug)]
pub enum RecoveryError {
    /// 還原碼不正確，或檔案內沒有對應的還原資料。
    WrongCode,
    /// 密碼不正確。
    WrongPassword,
    /// 檔案不是 `.tndb`，或檔頭無法讀取。
    Header(String),
    Database(rusqlite::Error),
    Io(std::io::Error),
    /// 作業系統無法提供亂數。
    Random,
}

impl fmt::Display for RecoveryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongCode => write!(f, "還原碼不正確"),
            Self::WrongPassword => write!(f, "密碼不正確"),
            Self::Header(e) => write!(f, "無法讀取資料庫檔頭：{e}"),
            Self::Database(e) => write!(f, "資料庫錯誤：{e}"),
            Self::Io(e) => write!(f, "讀取檔案失敗：{e}"),
            Self::Random => write!(f, "無法取得亂數"),
        }
    }
}

impl std::error::Error for RecoveryError {}

impl From<rusqlite::Error> for RecoveryError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Database(e)
    }
}

type Result<T> = std::result::Result<T, RecoveryError>;

/// 由作業系統取得 `N` 個亂數位元組。緩衝區不先填入固定值，直接由亂數來源寫入。
fn random_array<const N: usize>() -> Result<[u8; N]> {
    let mut buffer = [std::mem::MaybeUninit::<u8>::uninit(); N];
    let filled = getrandom::fill_uninit(&mut buffer).map_err(|_| RecoveryError::Random)?;
    <[u8; N]>::try_from(&*filled).map_err(|_| RecoveryError::Random)
}

/// 產生新的還原碼，格式為 `XXXX-XXXX-XXXX-XXXX-XXXX-XXXX`。
pub fn generate_code() -> Result<String> {
    // 拒絕取樣，避免取餘數造成的偏差
    let limit = 256 - (256 % ALPHABET.len());
    let mut out = String::with_capacity(CODE_LENGTH + CODE_LENGTH / 4);
    let mut count = 0;
    while count < CODE_LENGTH {
        let [byte] = random_array::<1>()?;
        let value = byte as usize;
        if value >= limit {
            continue;
        }
        if count > 0 && count % 4 == 0 {
            out.push('-');
        }
        out.push(ALPHABET[value % ALPHABET.len()] as char);
        count += 1;
    }
    Ok(out)
}

/// 輸入時大小寫、連字號、空白都不計。
fn normalize(code: &str) -> Zeroizing<String> {
    Zeroizing::new(
        code.chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_uppercase())
            .collect(),
    )
}

/// 由還原碼導出加密金鑰。還原碼本身已有足夠的亂度，不需要慢速的導出函式。
fn wrapping_key(code: &str, salt: &[u8]) -> Zeroizing<[u8; 32]> {
    let mut key = Zeroizing::new([0u8; 32]);
    Hkdf::<Sha256>::new(Some(salt), normalize(code).as_bytes())
        .expand(b"theranotes-tndb-recovery-v1", key.as_mut_slice())
        .expect("32 位元組在 HKDF-SHA256 的輸出上限內");
    key
}

/// 與 SQLCipher 4 預設相同的金鑰導出：PBKDF2-HMAC-SHA512、256000 次。
pub fn derive_db_key(password: &str, salt: &DbSalt) -> DbKey {
    let mut key = Zeroizing::new([0u8; 32]);
    pbkdf2::pbkdf2_hmac::<Sha512>(
        password.as_bytes(),
        salt,
        SQLCIPHER_KDF_ITERATIONS,
        key.as_mut_slice(),
    );
    key
}

/// 一併納入驗證的資料：識別字串、格式版本、資料庫的鹽。
fn associated_data(db_salt: &DbSalt) -> Vec<u8> {
    let mut data = MAGIC.to_vec();
    data.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    data.extend_from_slice(db_salt);
    data
}

/// 以還原碼加密資料庫金鑰，產生一筆還原資料。
pub fn seal(code: &str, key: &DbKey, db_salt: &DbSalt) -> Result<Vec<u8>> {
    let salt = random_array::<16>()?;
    let nonce = random_array::<24>()?;
    let wrapping = wrapping_key(code, &salt);
    let cipher = XChaCha20Poly1305::new(&Key::from(*wrapping));
    let ciphertext = cipher
        .encrypt(
            &XNonce::from(nonce),
            Payload {
                msg: key.as_slice(),
                aad: &associated_data(db_salt),
            },
        )
        .expect("加密固定長度的資料不會失敗");
    let mut out = Vec::with_capacity(BLOB_LENGTH);
    out.push(BLOB_VERSION);
    out.extend_from_slice(&salt);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

/// 以還原碼解開一筆還原資料。還原碼不對、資料被改過、或不屬於這個資料庫時回傳 `None`。
pub fn unseal(code: &str, blob: &[u8], db_salt: &DbSalt) -> Option<DbKey> {
    if blob.len() != BLOB_LENGTH || blob[0] != BLOB_VERSION {
        return None;
    }
    let wrapping = wrapping_key(code, &blob[1..17]);
    let nonce: [u8; 24] = blob[17..41].try_into().ok()?;
    let cipher = XChaCha20Poly1305::new(&Key::from(*wrapping));
    let plaintext = Zeroizing::new(
        cipher
            .decrypt(
                &XNonce::from(nonce),
                Payload {
                    msg: &blob[41..],
                    aad: &associated_data(db_salt),
                },
            )
            .ok()?,
    );
    let mut key = Zeroizing::new([0u8; 32]);
    if plaintext.len() != key.len() {
        return None;
    }
    key.copy_from_slice(&plaintext);
    Some(key)
}

/// 開啟中的資料庫的鹽。
pub fn db_salt(conn: &Connection) -> Result<DbSalt> {
    let hex: String = conn.query_row("PRAGMA cipher_salt", [], |row| row.get(0))?;
    if hex.len() != 32 || !hex.is_ascii() {
        return Err(RecoveryError::Header("cipher_salt 長度不符".into()));
    }
    let bytes = (0..16)
        .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16))
        .collect::<std::result::Result<Vec<u8>, _>>()
        .map_err(|_| RecoveryError::Header("cipher_salt 格式不符".into()))?;
    DbSalt::try_from(bytes).map_err(|_| RecoveryError::Header("cipher_salt 長度不符".into()))
}

/// 由密碼算出金鑰，並實際以它開啟一次資料庫，確認密碼正確且與 SQLCipher 的導出結果一致。
fn verified_key(conn: &Connection, password: &str) -> Result<(DbKey, DbSalt)> {
    let salt = db_salt(conn)?;
    let key = derive_db_key(password, &salt);
    let path = conn
        .path()
        .ok_or_else(|| RecoveryError::Header("沒有檔案路徑".into()))?
        .to_string();
    super::open_with_key(Path::new(&path), &key).map_err(|_| RecoveryError::WrongPassword)?;
    Ok((key, salt))
}

fn read_header(conn: &Connection) -> Result<Header> {
    vfs::read_header(conn).map_err(RecoveryError::Header)
}

fn write_header(conn: &Connection, header: &Header) -> Result<()> {
    vfs::write_header(conn, header).map_err(RecoveryError::Header)
}

/// 檔頭內是否已有還原資料。
pub fn has_recovery_data(conn: &Connection) -> Result<bool> {
    Ok(read_header(conn)?.slots.iter().any(Option::is_some))
}

/// 槽的驗證標記：以資料庫金鑰對「資料庫的鹽加上還原資料」計算，只有持有金鑰的一方算得出來。
/// 登入後用它分辨哪一筆還原資料屬於目前的金鑰。
fn slot_tag(key: &DbKey, db_salt: &DbSalt, blob: &[u8]) -> SlotTag {
    let mut tag = [0u8; TAG_SIZE];
    Hkdf::<Sha256>::new(Some(db_salt), key.as_slice())
        .expand_multi_info(&[b"theranotes-tndb-slot-tag-v1", blob], &mut tag)
        .expect("16 位元組在 HKDF-SHA256 的輸出上限內");
    tag
}

/// 不因內容而提早結束的比較。
fn same_tag(a: &SlotTag, b: &SlotTag) -> bool {
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// 要覆寫的槽：有空槽用空槽，否則用第二槽（兩槽平時存同一份，覆寫任一槽都留有另一份）。
fn slot_to_overwrite(header: &Header) -> usize {
    header.slots.iter().position(Option::is_none).unwrap_or(1)
}

/// 分兩次把新的還原資料寫進兩個槽，每次只更動一個槽：寫到一半中斷時，
/// 另一個槽裡仍有一份完整的還原資料。
fn write_both_slots(
    conn: &Connection,
    header: &mut Header,
    blob: Vec<u8>,
    tag: SlotTag,
) -> Result<()> {
    let first = slot_to_overwrite(header);
    for index in [first, 1 - first] {
        header.slots[index] = Some(blob.clone());
        header.tags[index] = Some(tag);
        write_header(conn, header)?;
    }
    Ok(())
}

/// 為目前的密碼發放新的還原碼（首次設定、升級後、重新產生時使用），回傳還原碼。
/// 需要目前的密碼；舊的還原碼隨之失效。
///
/// 先覆寫其中一槽，確定寫入後才覆寫另一槽，中途中斷時舊的還原碼仍然有效。
pub fn issue(conn: &Connection, password: &str) -> Result<String> {
    let (key, salt) = verified_key(conn, password)?;
    let code = generate_code()?;
    let mut header = read_header(conn)?;
    let blob = seal(&code, &key, &salt)?;
    let tag = slot_tag(&key, &salt, &blob);
    write_both_slots(conn, &mut header, blob, tag)?;
    Ok(code)
}

/// 登入後檢查還原資料的結果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Health {
    /// 沒有發放過還原碼。
    NotIssued,
    /// 兩個槽都是屬於目前金鑰的同一份還原資料。
    Healthy,
    /// 有一個槽損壞、過期或被改過，已用完好的那一份補回。還原碼不變。
    Repaired,
    /// 檔頭裡的還原資料全部無法使用，已清除；原本的還原碼失效，需要重新發放。
    Lost,
}

/// 登入後比對檔頭的還原資料，必要時重建。
///
/// `key` 是由登入密碼導出的資料庫金鑰（[`derive_db_key`]）。先確認它真的打得開這個資料庫，
/// 打不開就不做任何更動並回傳 [`RecoveryError::WrongPassword`]。
///
/// 驗證標記相符的槽才算屬於目前的金鑰。修改密碼中斷後留下的另一把金鑰的還原資料、
/// 損壞的槽、被換掉的內容都會被完好的那一份取代。沒有任何一槽可用時全部清除，
/// 由呼叫端提示使用者重新發放還原碼。
pub fn reconcile(conn: &Connection, key: &DbKey) -> Result<Health> {
    let path = conn
        .path()
        .ok_or_else(|| RecoveryError::Header("沒有檔案路徑".into()))?
        .to_string();
    super::open_with_key(Path::new(&path), key).map_err(|_| RecoveryError::WrongPassword)?;
    let salt = db_salt(conn)?;

    let header = read_header(conn)?;
    if header.slots.iter().all(Option::is_none) && header.damaged == [false, false] {
        return Ok(Health::NotIssued);
    }
    let valid = (0..2).find(|&index| match (&header.slots[index], &header.tags[index]) {
        (Some(blob), Some(tag)) => same_tag(&slot_tag(key, &salt, blob), tag),
        _ => false,
    });
    let mut wanted = Header::new();
    wanted.version = header.version;
    let health = match valid {
        Some(index) => {
            wanted.slots = [header.slots[index].clone(), header.slots[index].clone()];
            wanted.tags = [header.tags[index], header.tags[index]];
            Health::Repaired
        }
        None => Health::Lost,
    };
    if wanted == header {
        return Ok(Health::Healthy);
    }
    // 一次只更動一個槽，先補壞掉的那個
    let first = valid.map_or(0, |index| 1 - index);
    let mut current = header;
    for index in [first, 1 - first] {
        current.slots[index] = wanted.slots[index].clone();
        current.tags[index] = wanted.tags[index];
        write_header(conn, &current)?;
    }
    Ok(health)
}

/// 檔頭的槽裡是否有任何內容（含已損壞的），也就是登入後是否需要執行 [`reconcile`]。
pub fn needs_reconcile(conn: &Connection) -> Result<bool> {
    let header = read_header(conn)?;
    Ok(header.slots.iter().any(Option::is_some) || header.damaged.contains(&true))
}

/// 修改密碼做到哪一步為止。正式流程一律用 [`ChangeStep::Finish`]；其餘供測試模擬中斷。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeStep {
    /// 只寫入新金鑰的還原資料（保留舊的）。
    WriteNew,
    /// 再執行 rekey。
    Rekey,
    /// 最後把另一個槽也換成新的還原資料。
    Finish,
}

/// 修改密碼的三個步驟，使用指定的還原碼。
///
/// 1. 寫入新金鑰的還原資料，保留舊的。
/// 2. rekey。
/// 3. 把另一個槽也換成新的還原資料。
///
/// 任何一步之後中斷，當下有效的密碼都有一組對應的還原碼。rekey 不會更換資料庫的鹽，
/// 所以新金鑰可以在 rekey 之前先算出。
#[doc(hidden)]
pub fn change_password_steps(
    conn: &Connection,
    new_password: &str,
    new_code: &str,
    until: ChangeStep,
) -> Result<()> {
    let salt = db_salt(conn)?;
    let new_key = derive_db_key(new_password, &salt);
    let mut header = read_header(conn)?;
    let blob = seal(new_code, &new_key, &salt)?;
    let tag = slot_tag(&new_key, &salt, &blob);
    let free = slot_to_overwrite(&header);
    header.slots[free] = Some(blob.clone());
    header.tags[free] = Some(tag);
    write_header(conn, &header)?;
    if until == ChangeStep::WriteNew {
        return Ok(());
    }

    conn.pragma_update(None, "rekey", new_password)?;
    if db_salt(conn)? != salt {
        return Err(RecoveryError::Header(
            "rekey 後資料庫的鹽改變，還原資料需要重寫".into(),
        ));
    }
    if until == ChangeStep::Rekey {
        return Ok(());
    }

    header.slots[1 - free] = Some(blob);
    header.tags[1 - free] = Some(tag);
    write_header(conn, &header)
}

/// 修改已開啟資料庫的密碼，並換發還原碼。回傳新的還原碼；舊的還原碼隨之失效。
pub fn change_password(conn: &Connection, new_password: &str) -> Result<String> {
    let code = generate_code()?;
    change_password_steps(conn, new_password, &code, ChangeStep::Finish)?;
    Ok(code)
}

/// 直接從檔案讀出檔頭與資料庫的鹽（資料庫未開啟時使用）。
pub fn read_header_file(path: &Path) -> Result<(Header, DbSalt)> {
    let not_tndb = || RecoveryError::Header("不是 .tndb 檔".into());
    let mut file = std::fs::File::open(path).map_err(RecoveryError::Io)?;
    let mut bytes = Vec::with_capacity(HEADER_SIZE + 16);
    file.by_ref()
        .take((HEADER_SIZE + 16) as u64)
        .read_to_end(&mut bytes)
        .map_err(RecoveryError::Io)?;
    if bytes.len() != HEADER_SIZE + 16 {
        return Err(not_tndb());
    }
    let (head, salt) = bytes.split_at(HEADER_SIZE);
    let head: &[u8; HEADER_SIZE] = head.try_into().map_err(|_| not_tndb())?;
    let header = Header::from_bytes(head).map_err(RecoveryError::Header)?;
    let salt = DbSalt::try_from(salt).map_err(|_| not_tndb())?;
    Ok((header, salt))
}

/// 以還原碼開啟資料庫。還原碼解出的金鑰必須真的打得開資料庫才算正確。
fn open_with_code(path: &Path, code: &str) -> Result<Connection> {
    let (header, salt) = read_header_file(path)?;
    for blob in header.slots.iter().flatten() {
        if let Some(key) = unseal(code, blob, &salt) {
            if let Ok(conn) = super::open_with_key(path, &key) {
                return Ok(conn);
            }
        }
    }
    Err(RecoveryError::WrongCode)
}

/// 忘記密碼的第一步：只確認還原碼正確，不改動檔案。
pub fn verify_code(path: &Path, code: &str) -> Result<()> {
    open_with_code(path, code).map(|_| ())
}

/// 忘記密碼的第二步：只憑 `.tndb` 與還原碼設定新密碼。回傳新的還原碼；舊的隨之失效。
pub fn reset_with_code(path: &Path, code: &str, new_password: &str) -> Result<String> {
    let conn = open_with_code(path, code)?;
    change_password(&conn, new_password)
}
