//! 還原碼的測試：發放、驗證、只憑檔案與還原碼重設密碼、修改密碼的三個步驟，
//! 以及檔頭被竄改或被換掉時的行為。
//!
//! 強制結束測試會把這支測試程式再執行一次當作子程序；次數可用環境變數
//! `TNDB_CRASH_ITERS` 調整（預設 6）。全部使用假資料，密碼於執行時隨機產生。

use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use rusqlite::Connection;
use sha2::{Digest, Sha256};
use theranotes_lib::tndb::header::HEADER_SIZE;
use theranotes_lib::tndb::recovery::{self, ChangeStep, Health, RecoveryError};
use theranotes_lib::tndb::{self, vfs};

// ---------- 共用工具 ----------

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn file_hash(path: &Path) -> String {
    hex(&Sha256::digest(std::fs::read(path).unwrap()))
}

/// 不需要品質的亂數，只用來產生測試密碼與決定強制結束的時間點
fn rand_u64() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish()
}

/// 每次執行都不同的測試密碼，程式裡不放固定的密碼
fn new_password() -> String {
    format!("{:016x}{:016x}", rand_u64(), rand_u64())
}

fn assert_healthy(conn: &Connection) {
    let result: String = conn
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .unwrap();
    assert_eq!(result, "ok", "integrity_check");
    let mut statement = conn.prepare("PRAGMA cipher_integrity_check").unwrap();
    let errors: Vec<String> = statement
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(|row| row.unwrap())
        .collect();
    assert!(errors.is_empty(), "cipher_integrity_check: {errors:?}");
}

/// 建立一個有 `rows` 筆假資料的 .tndb
fn make_db(path: &Path, password: &str, rows: usize) -> Connection {
    let conn = tndb::open(path, password).unwrap();
    conn.execute_batch("CREATE TABLE notes(id INTEGER PRIMARY KEY, body TEXT); BEGIN;")
        .unwrap();
    for i in 0..rows {
        conn.execute(
            "INSERT INTO notes(body) VALUES(?1)",
            [format!("（測試資料）紀錄 {i}")],
        )
        .unwrap();
    }
    conn.execute_batch("COMMIT").unwrap();
    conn
}

fn count(conn: &Connection) -> i64 {
    conn.query_row("SELECT count(*) FROM notes", [], |row| row.get(0))
        .unwrap()
}

fn content_hash(conn: &Connection) -> String {
    let mut hasher = Sha256::new();
    let mut statement = conn
        .prepare("SELECT id, body FROM notes ORDER BY id")
        .unwrap();
    let mut rows = statement.query([]).unwrap();
    while let Some(row) = rows.next().unwrap() {
        let (id, body): (i64, String) = (row.get(0).unwrap(), row.get(1).unwrap());
        hasher.update(format!("{id}\x1f{body}\n"));
    }
    hex(&hasher.finalize())
}

fn head(path: &Path) -> Vec<u8> {
    let mut bytes = vec![0u8; HEADER_SIZE];
    std::fs::File::open(path)
        .unwrap()
        .read_exact(&mut bytes)
        .unwrap();
    bytes
}

fn poke(path: &Path, at: u64, bytes: &[u8]) {
    let mut file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    file.seek(SeekFrom::Start(at)).unwrap();
    file.write_all(bytes).unwrap();
}

fn is_wrong_code<T: std::fmt::Debug>(result: Result<T, RecoveryError>) -> bool {
    matches!(result, Err(RecoveryError::WrongCode))
}

// ---------- 還原碼本身 ----------

#[test]
fn codes_have_the_expected_shape_and_differ() {
    let a = recovery::generate_code().unwrap();
    let b = recovery::generate_code().unwrap();
    assert_ne!(a, b);
    assert_eq!(a.len(), 29);
    let groups: Vec<&str> = a.split('-').collect();
    assert_eq!(groups.len(), 6);
    for group in groups {
        assert_eq!(group.len(), 4);
        assert!(group
            .chars()
            .all(|c| "ABCDEFGHJKMNPQRSTUVWXYZ23456789".contains(c)));
    }
}

#[test]
fn sealed_key_opens_only_with_its_code_and_its_database() {
    // 模擬資料庫的鹽：每次執行都不同
    let salt: [u8; 16] = std::array::from_fn(|_| rand_u64() as u8);
    let mut other_salt = salt;
    other_salt[0] ^= 1;
    let key = recovery::derive_db_key(&new_password(), &salt);
    let code = recovery::generate_code().unwrap();
    let blob = recovery::seal(&code, &key, &salt).unwrap();
    assert_eq!(blob.len(), 89);

    assert_eq!(
        recovery::unseal(&code, &blob, &salt).unwrap().as_slice(),
        key.as_slice()
    );
    // 輸入時小寫、不含連字號、夾雜空白都可以
    let typed = format!(" {} ", code.replace('-', " ").to_lowercase());
    assert!(recovery::unseal(&typed, &blob, &salt).is_some());

    assert!(recovery::unseal(&recovery::generate_code().unwrap(), &blob, &salt).is_none());
    assert!(recovery::unseal(&code, &blob, &other_salt).is_none());
    let mut tampered = blob.clone();
    tampered[60] ^= 1;
    assert!(recovery::unseal(&code, &tampered, &salt).is_none());
    assert!(recovery::unseal(&code, &blob[..88], &salt).is_none());

    // 同一組還原碼與金鑰，每次加密的結果都不同
    assert_ne!(recovery::seal(&code, &key, &salt).unwrap(), blob);
}

// ---------- 發放與重設 ----------

#[test]
fn password_can_be_reset_with_only_the_file_and_the_code() {
    let home = tempfile::tempdir().unwrap();
    let path = home.path().join("TheraNotes.tndb");
    let forgotten = new_password();
    let conn = make_db(&path, &forgotten, 3000);
    assert!(!recovery::has_recovery_data(&conn).unwrap());

    // 發放需要目前的密碼
    assert!(matches!(
        recovery::issue(&conn, &new_password()),
        Err(RecoveryError::WrongPassword)
    ));
    assert!(!recovery::has_recovery_data(&conn).unwrap());
    let code = recovery::issue(&conn, &forgotten).unwrap();
    assert!(recovery::has_recovery_data(&conn).unwrap());
    let before = content_hash(&conn);
    drop(conn);

    // 全新環境：另一個資料夾裡只有這一個檔案
    let fresh = tempfile::tempdir().unwrap();
    let moved = fresh.path().join("copied.tndb");
    std::fs::copy(&path, &moved).unwrap();
    assert_eq!(std::fs::read_dir(fresh.path()).unwrap().count(), 1);

    // 錯誤的還原碼：明確失敗，檔案不變
    let untouched = file_hash(&moved);
    let wrong = recovery::generate_code().unwrap();
    assert!(is_wrong_code(recovery::verify_code(&moved, &wrong)));
    assert!(is_wrong_code(recovery::reset_with_code(
        &moved,
        &wrong,
        &new_password()
    )));
    assert_eq!(file_hash(&moved), untouched);

    // 第一步：驗證還原碼，不改動檔案
    let typed = code.replace('-', "").to_lowercase();
    recovery::verify_code(&moved, &typed).unwrap();
    assert_eq!(file_hash(&moved), untouched);

    // 第二步：設定新密碼
    let second_password = new_password();
    let second_code = recovery::reset_with_code(&moved, &typed, &second_password).unwrap();
    let conn = tndb::open(&moved, &second_password).unwrap();
    assert_healthy(&conn);
    assert_eq!(content_hash(&conn), before);
    assert_eq!(count(&conn), 3000);
    drop(conn);
    assert!(tndb::open(&moved, &forgotten).is_err(), "舊密碼應失效");

    // 舊還原碼失效，新還原碼可用
    assert!(is_wrong_code(recovery::verify_code(&moved, &code)));
    let third_password = new_password();
    let third_code = recovery::reset_with_code(&moved, &second_code, &third_password).unwrap();
    assert!(tndb::open(&moved, &third_password).is_ok());
    assert_ne!(second_code, third_code);

    // 備份就是複製檔案：改密碼前的備份，用當時的還原碼仍可重設
    let old_backup = fresh.path().join("backup.tndb");
    std::fs::copy(&path, &old_backup).unwrap();
    assert!(is_wrong_code(recovery::verify_code(
        &old_backup,
        &third_code
    )));
    recovery::reset_with_code(&old_backup, &code, &new_password()).unwrap();
}

#[test]
fn reissuing_needs_the_password_and_retires_the_old_code() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.tndb");
    let password = new_password();
    let conn = make_db(&path, &password, 10);
    let first = recovery::issue(&conn, &password).unwrap();
    let second = recovery::issue(&conn, &password).unwrap();
    assert_ne!(first, second);
    // 兩個槽存同一份還原資料，各有驗證標記
    let header = vfs::read_header(&conn).unwrap();
    assert!(header.slots[0].is_some() && header.slots[0] == header.slots[1]);
    assert!(header.tags[0].is_some() && header.tags[0] == header.tags[1]);
    drop(conn);

    assert!(is_wrong_code(recovery::verify_code(&path, &first)));
    recovery::verify_code(&path, &second).unwrap();
}

#[test]
fn changing_the_password_reissues_the_code() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.tndb");
    let (old_password, new_pw) = (new_password(), new_password());
    let conn = make_db(&path, &old_password, 50);
    let old_code = recovery::issue(&conn, &old_password).unwrap();
    let new_code = recovery::change_password(&conn, &new_pw).unwrap();
    assert_eq!(count(&conn), 50);
    let header = vfs::read_header(&conn).unwrap();
    assert!(header.slots[0].is_some() && header.slots[0] == header.slots[1]);
    drop(conn);

    assert!(tndb::open(&path, &old_password).is_err());
    let conn = tndb::open(&path, &new_pw).unwrap();
    assert_healthy(&conn);
    drop(conn);
    assert!(is_wrong_code(recovery::verify_code(&path, &old_code)));
    recovery::verify_code(&path, &new_code).unwrap();
}

#[test]
fn password_change_interrupted_after_each_step_keeps_a_working_code() {
    let dir = tempfile::tempdir().unwrap();
    for (index, step) in [ChangeStep::WriteNew, ChangeStep::Rekey, ChangeStep::Finish]
        .into_iter()
        .enumerate()
    {
        let path = dir.path().join(format!("s{index}.tndb"));
        let (old_password, new_pw) = (new_password(), new_password());
        let conn = make_db(&path, &old_password, 1);
        let old_code = recovery::issue(&conn, &old_password).unwrap();
        let new_code = recovery::generate_code().unwrap();
        recovery::change_password_steps(&conn, &new_pw, &new_code, step).unwrap();
        drop(conn); // 模擬在這一步之後中斷

        // 只做完第一步時仍是舊密碼；其後是新密碼
        let (current, good, bad) = if step == ChangeStep::WriteNew {
            (&old_password, &old_code, &new_code)
        } else {
            (&new_pw, &new_code, &old_code)
        };
        assert!(tndb::open(&path, current).is_ok(), "{step:?}");

        // 不對應目前密碼的還原碼應失敗，且失敗的嘗試不影響資料庫
        let copy = dir.path().join(format!("s{index}-copy.tndb"));
        std::fs::copy(&path, &copy).unwrap();
        assert!(
            is_wrong_code(recovery::reset_with_code(&copy, bad, &new_password())),
            "{step:?}"
        );
        assert!(tndb::open(&copy, current).is_ok(), "{step:?}");

        // 對應目前密碼的還原碼一定可用
        let reset_password = new_password();
        recovery::reset_with_code(&path, good, &reset_password).unwrap();
        let conn = tndb::open(&path, &reset_password).unwrap();
        assert_healthy(&conn);
        assert_eq!(count(&conn), 1);
    }
}

// ---------- 檔頭受損或被換掉 ----------

#[test]
fn damaged_recovery_data_never_blocks_the_password() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("d.tndb");
    let password = new_password();
    let conn = make_db(&path, &password, 1);
    let code = recovery::issue(&conn, &password).unwrap();
    drop(conn);

    // 兩個槽都被竄改：還原碼失效，但密碼仍可正常開啟，登入後可重新發放
    let tampered = dir.path().join("tampered.tndb");
    std::fs::copy(&path, &tampered).unwrap();
    for at in [300u64, 2200] {
        poke(&tampered, at, &[0xFF; 8]);
    }
    assert!(is_wrong_code(recovery::verify_code(&tampered, &code)));
    let conn = tndb::open(&tampered, &password).unwrap();
    assert_healthy(&conn);
    let reissued = recovery::issue(&conn, &password).unwrap();
    drop(conn);
    recovery::verify_code(&tampered, &reissued).unwrap();

    // 更新還原資料時寫到一半中斷（只寫壞其中一槽）：另一槽的還原資料仍有效
    for (index, slot_at) in [256u64, 2176].into_iter().enumerate() {
        let torn = dir.path().join(format!("torn{index}.tndb"));
        std::fs::copy(&path, &torn).unwrap();
        poke(&torn, slot_at, &[0x5A; 700]);
        recovery::verify_code(&torn, &code).unwrap();
    }

    // 識別字串損毀：還原碼與密碼都拒絕，檔案不被改動
    let magic = dir.path().join("magic.tndb");
    std::fs::copy(&path, &magic).unwrap();
    poke(&magic, 0, b"XXXX");
    let before = file_hash(&magic);
    assert!(matches!(
        recovery::verify_code(&magic, &code),
        Err(RecoveryError::Header(_))
    ));
    assert!(tndb::open(&magic, &password).is_err());
    assert_eq!(file_hash(&magic), before);

    // 不是 .tndb 的檔案
    let short = dir.path().join("short.tndb");
    std::fs::write(&short, b"TNDB").unwrap();
    assert!(matches!(
        recovery::verify_code(&short, &code),
        Err(RecoveryError::Header(_))
    ));
}

/// 有人留著舊檔頭與舊還原碼，等使用者改密碼後把舊檔頭貼回去。
#[test]
fn stale_header_replayed_after_a_password_change_is_useless() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.tndb");
    let (old_password, new_pw) = (new_password(), new_password());
    let conn = make_db(&path, &old_password, 1);
    let old_code = recovery::issue(&conn, &old_password).unwrap();
    drop(conn);
    let old_head = head(&path);

    let conn = tndb::open(&path, &old_password).unwrap();
    recovery::change_password(&conn, &new_pw).unwrap();
    drop(conn);
    poke(&path, 0, &old_head);

    let attacker = new_password();
    assert!(is_wrong_code(recovery::reset_with_code(
        &path, &old_code, &attacker
    )));
    assert!(tndb::open(&path, &old_password).is_err());
    assert!(tndb::open(&path, &attacker).is_err());
    let conn = tndb::open(&path, &new_pw).unwrap();
    assert_healthy(&conn);
}

/// 還原資料長度固定，不隨密碼長度改變；檔頭裡也找不到密碼。
#[test]
fn recovery_data_does_not_reveal_the_password_or_its_length() {
    let dir = tempfile::tempdir().unwrap();
    for length in [4usize, 8, 20] {
        let password: String = new_password().chars().take(length).collect();
        let path = dir.path().join(format!("{length}.tndb"));
        let conn = make_db(&path, &password, 1);
        recovery::issue(&conn, &password).unwrap();
        let header = vfs::read_header(&conn).unwrap();
        assert_eq!(header.slots.iter().flatten().next().unwrap().len(), 89);
        drop(conn);
        let bytes = head(&path);
        assert!(
            !bytes
                .windows(password.len())
                .any(|window| window == password.as_bytes()),
            "檔頭不應包含密碼"
        );
    }
}

/// 還原資料綁定所屬的資料庫：搬到另一個檔案（同一組密碼）也解不開。
#[test]
fn recovery_data_is_bound_to_its_database() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (dir.path().join("a.tndb"), dir.path().join("b.tndb"));
    let password = new_password();
    let conn = make_db(&a, &password, 1);
    let code_a = recovery::issue(&conn, &password).unwrap();
    drop(conn);
    let conn = make_db(&b, &password, 1);
    recovery::issue(&conn, &password).unwrap();
    drop(conn);

    poke(&b, 0, &head(&a));
    assert!(is_wrong_code(recovery::reset_with_code(
        &b,
        &code_a,
        &new_password()
    )));
    assert!(tndb::open(&b, &password).is_ok());
}

// ---------- 登入後比對並重建 ----------

/// 以密碼開啟並執行登入後的檢查
fn login_check(path: &Path, password: &str) -> (Connection, Result<Health, RecoveryError>) {
    let conn = tndb::open(path, password).unwrap();
    let salt = recovery::db_salt(&conn).unwrap();
    let key = recovery::derive_db_key(password, &salt);
    let result = recovery::reconcile(&conn, &key);
    (conn, result)
}

fn both_slots_match(conn: &Connection) -> bool {
    let header = vfs::read_header(conn).unwrap();
    header.slots[0].is_some()
        && header.slots[0] == header.slots[1]
        && header.tags[0].is_some()
        && header.tags[0] == header.tags[1]
}

#[test]
fn login_check_leaves_good_recovery_data_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.tndb");
    let password = new_password();

    // 沒發放過還原碼
    let conn = make_db(&path, &password, 3);
    drop(conn);
    let (conn, result) = login_check(&path, &password);
    assert_eq!(result.unwrap(), Health::NotIssued);

    let code = recovery::issue(&conn, &password).unwrap();
    drop(conn);
    let before = file_hash(&path);
    let (conn, result) = login_check(&path, &password);
    assert_eq!(result.unwrap(), Health::Healthy);
    drop(conn);
    assert_eq!(file_hash(&path), before, "完好時不應改動檔案");
    recovery::verify_code(&path, &code).unwrap();
}

#[test]
fn login_check_rebuilds_a_damaged_slot_from_the_other() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.tndb");
    let password = new_password();
    let conn = make_db(&path, &password, 3);
    let code = recovery::issue(&conn, &password).unwrap();
    drop(conn);
    let good = head(&path);

    // 內容損壞、驗證標記被改、整個槽被清空，三種情況、兩個槽各試一次
    let slot_starts = [256u64, 2176];
    for (index, start) in slot_starts.into_iter().enumerate() {
        let damages: [(u64, Vec<u8>); 3] = [
            (start + 40, vec![0xFF; 8]),
            (start + 1920 - 16, vec![0xA5; 16]),
            (start, vec![0u8; 1920]),
        ];
        for (case, (at, bytes)) in damages.into_iter().enumerate() {
            let copy = dir.path().join(format!("c{index}-{case}.tndb"));
            std::fs::copy(&path, &copy).unwrap();
            poke(&copy, at, &bytes);
            assert_ne!(head(&copy), good);

            let (conn, result) = login_check(&copy, &password);
            assert_eq!(result.unwrap(), Health::Repaired, "槽 {index} 情況 {case}");
            assert!(both_slots_match(&conn));
            assert_healthy(&conn);
            assert_eq!(count(&conn), 3);
            drop(conn);
            assert_eq!(head(&copy), good, "補回後應與原本的檔頭完全相同");
            recovery::verify_code(&copy, &code).unwrap();

            // 再檢查一次就是完好的
            let (_conn, result) = login_check(&copy, &password);
            assert_eq!(result.unwrap(), Health::Healthy);
        }
    }
}

#[test]
fn login_check_cleans_up_after_an_interrupted_password_change() {
    let dir = tempfile::tempdir().unwrap();
    for (index, step) in [ChangeStep::WriteNew, ChangeStep::Rekey]
        .into_iter()
        .enumerate()
    {
        let path = dir.path().join(format!("s{index}.tndb"));
        let (old_password, new_pw) = (new_password(), new_password());
        let conn = make_db(&path, &old_password, 2);
        let old_code = recovery::issue(&conn, &old_password).unwrap();
        let new_code = recovery::generate_code().unwrap();
        recovery::change_password_steps(&conn, &new_pw, &new_code, step).unwrap();
        drop(conn); // 模擬在這一步之後中斷

        let (current, good, stale) = if step == ChangeStep::WriteNew {
            (&old_password, &old_code, &new_code)
        } else {
            (&new_pw, &new_code, &old_code)
        };
        let (conn, result) = login_check(&path, current);
        assert_eq!(result.unwrap(), Health::Repaired, "{step:?}");
        // 只留下對應目前密碼的那一份
        assert!(both_slots_match(&conn), "{step:?}");
        assert_eq!(count(&conn), 2);
        drop(conn);
        recovery::verify_code(&path, good).unwrap();
        assert!(
            is_wrong_code(recovery::verify_code(&path, stale)),
            "{step:?}"
        );
    }
}

#[test]
fn login_check_reports_lost_recovery_data_and_allows_reissue() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.tndb");
    let password = new_password();
    let conn = make_db(&path, &password, 3);
    let code = recovery::issue(&conn, &password).unwrap();
    drop(conn);

    // 兩個槽都被改過
    for at in [300u64, 2200] {
        poke(&path, at, &[0xFF; 8]);
    }
    let (conn, result) = login_check(&path, &password);
    assert_eq!(result.unwrap(), Health::Lost);
    assert!(!recovery::has_recovery_data(&conn).unwrap());
    assert_healthy(&conn);
    assert_eq!(count(&conn), 3);

    let reissued = recovery::issue(&conn, &password).unwrap();
    drop(conn);
    assert!(is_wrong_code(recovery::verify_code(&path, &code)));
    recovery::verify_code(&path, &reissued).unwrap();
    let (_conn, result) = login_check(&path, &password);
    assert_eq!(result.unwrap(), Health::Healthy);
}

#[test]
fn login_check_rejects_recovery_data_planted_from_another_key() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.tndb");
    let password = new_password();
    let conn = make_db(&path, &password, 3);
    recovery::issue(&conn, &password).unwrap();

    // 別人用自己的金鑰與還原碼做出格式正確的還原資料（含標記的位置填入任意值），換進檔頭
    let salt = recovery::db_salt(&conn).unwrap();
    let other_key = recovery::derive_db_key(&new_password(), &salt);
    let planted_code = recovery::generate_code().unwrap();
    let mut header = vfs::read_header(&conn).unwrap();
    let planted = recovery::seal(&planted_code, &other_key, &salt).unwrap();
    header.slots = [Some(planted.clone()), Some(planted)];
    vfs::write_header(&conn, &header).unwrap();
    drop(conn);

    let (conn, result) = login_check(&path, &password);
    assert_eq!(result.unwrap(), Health::Lost);
    assert!(!recovery::has_recovery_data(&conn).unwrap());
}

#[test]
fn login_check_with_the_wrong_key_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.tndb");
    let password = new_password();
    let conn = make_db(&path, &password, 3);
    let code = recovery::issue(&conn, &password).unwrap();
    let before = vfs::read_header(&conn).unwrap();

    let salt = recovery::db_salt(&conn).unwrap();
    let wrong_key = recovery::derive_db_key(&new_password(), &salt);
    assert!(matches!(
        recovery::reconcile(&conn, &wrong_key),
        Err(RecoveryError::WrongPassword)
    ));
    assert_eq!(vfs::read_header(&conn).unwrap(), before);
    drop(conn);
    recovery::verify_code(&path, &code).unwrap();
}

// ---------- 強制結束 ----------

const CHILD_ENV: &str = "TNDB_RECOVERY_CHILD";

fn iterations() -> usize {
    std::env::var("TNDB_CRASH_ITERS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(6)
}

fn say(line: &str) {
    let mut out = std::io::stdout();
    writeln!(out, "{line}").unwrap();
    out.flush().unwrap();
}

/// 子程序的進入點：開啟資料庫，印出 READY 後修改密碼。
/// 一般執行測試時沒有設定環境變數，什麼都不做。
#[test]
fn recovery_child_entry() {
    let Ok(spec) = std::env::var(CHILD_ENV) else {
        return;
    };
    // 測試框架會先印出「test 名稱 ... 」而不換行；先換行，之後的訊息才會各自成行
    say("");
    let parts: Vec<&str> = spec.split('\u{1f}').collect();
    let (path, old_password, new_pw, new_code) =
        (Path::new(parts[0]), parts[1], parts[2], parts[3]);
    let conn = tndb::open(path, old_password).unwrap();
    say("READY");
    recovery::change_password_steps(&conn, new_pw, new_code, ChangeStep::Finish).unwrap();
    say("DONE");
}

/// 啟動修改密碼的子程序
fn spawn_change(
    path: &Path,
    old_password: &str,
    new_pw: &str,
    new_code: &str,
) -> (std::process::Child, BufReader<std::process::ChildStdout>) {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "recovery_child_entry",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(
            CHILD_ENV,
            format!(
                "{}\u{1f}{old_password}\u{1f}{new_pw}\u{1f}{new_code}",
                path.display()
            ),
        )
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let out = BufReader::new(child.stdout.take().unwrap());
    (child, out)
}

fn wait_ready(out: &mut BufReader<std::process::ChildStdout>) {
    let mut line = String::new();
    loop {
        line.clear();
        assert!(out.read_line(&mut line).unwrap() > 0, "子程序沒有就緒");
        if line.trim() == "READY" {
            return;
        }
    }
}

#[test]
fn killing_a_password_change_leaves_one_password_with_a_working_code() {
    let dir = tempfile::tempdir().unwrap();

    // 先完整跑一次，量出修改密碼需要多久，強制結束的時間點才會落在整段過程裡
    let full = {
        let path = dir.path().join("timing.tndb");
        let (old_password, new_pw) = (new_password(), new_password());
        let conn = make_db(&path, &old_password, 20_000);
        recovery::issue(&conn, &old_password).unwrap();
        drop(conn);
        let code = recovery::generate_code().unwrap();
        let (mut child, mut out) = spawn_change(&path, &old_password, &new_pw, &code);
        wait_ready(&mut out);
        let started = std::time::Instant::now();
        let mut rest = String::new();
        out.read_to_string(&mut rest).unwrap();
        let elapsed = started.elapsed();
        assert!(rest.contains("DONE"), "子程序沒有完成：{rest}");
        assert!(child.wait().unwrap().success());
        assert!(tndb::open(&path, &new_pw).is_ok());
        recovery::verify_code(&path, &code).unwrap();
        elapsed.as_millis() as u64
    };

    let (mut with_old, mut with_new) = (0, 0);
    for round in 0..iterations() {
        let path = dir.path().join(format!("k{round}.tndb"));
        let (old_password, new_pw) = (new_password(), new_password());
        // 資料多一點，rekey 才需要一段時間
        let conn = make_db(&path, &old_password, 20_000);
        let old_code = recovery::issue(&conn, &old_password).unwrap();
        let before = content_hash(&conn);
        drop(conn);
        let new_code = recovery::generate_code().unwrap();

        let (mut child, mut out) = spawn_change(&path, &old_password, &new_pw, &new_code);
        wait_ready(&mut out);
        std::thread::sleep(Duration::from_millis(rand_u64() % (full + full / 10 + 1)));
        let _ = child.kill();
        child.wait().unwrap();

        // 舊密碼或新密碼，恰好有一組能開啟，資料完好
        let old_opens = tndb::open(&path, &old_password);
        let new_opens = tndb::open(&path, &new_pw);
        let (conn, code) = match (old_opens, new_opens) {
            (Ok(conn), Err(_)) => {
                with_old += 1;
                (conn, &old_code)
            }
            (Err(_), Ok(conn)) => {
                with_new += 1;
                (conn, &new_code)
            }
            (old, new) => panic!(
                "第 {round} 輪：舊密碼 {}，新密碼 {}",
                old.is_ok(),
                new.is_ok()
            ),
        };
        assert_healthy(&conn);
        assert_eq!(content_hash(&conn), before);
        drop(conn);

        // 目前有效的密碼一定有一組對應的還原碼
        recovery::verify_code(&path, code).unwrap();
        std::fs::remove_file(&path).unwrap();
    }
    println!(
        "完整修改需 {full} 毫秒；強制結束後仍是舊密碼 {with_old} 次，已換成新密碼 {with_new} 次"
    );
}
