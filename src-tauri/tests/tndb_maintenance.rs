//! 背景自動整理的測試：漸進式回收的設定會保存、既有資料庫可以切換、
//! 刪除大量資料後分批回收會讓檔案逐步縮小，且資料完好。全部使用假資料。

use std::path::Path;

use rusqlite::Connection;
use sha2::{Digest, Sha256};
use theranotes_lib::migrations::run_migrations;
use theranotes_lib::tndb::header::HEADER_SIZE;
use theranotes_lib::tndb::maintenance::{
    ensure_incremental, is_incremental, prepare_new_database, reclaimable_bytes, Reclaimer,
    BATCH_PAGES, START_THRESHOLD_BYTES,
};
use theranotes_lib::tndb::{self, vfs};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// 不需要品質的亂數，只用來產生測試密碼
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

/// SQLCipher 會把部分 pragma（例如 page_size）以文字回傳，兩種都接受
fn pragma_i64(conn: &Connection, name: &str) -> i64 {
    let value: rusqlite::types::Value = conn
        .query_row(&format!("PRAGMA {name}"), [], |row| row.get(0))
        .unwrap();
    match value {
        rusqlite::types::Value::Integer(n) => n,
        rusqlite::types::Value::Text(text) => text.trim().parse().unwrap(),
        other => panic!("PRAGMA {name} 回傳 {other:?}"),
    }
}

fn pragma_text(conn: &Connection, name: &str) -> String {
    conn.query_row(&format!("PRAGMA {name}"), [], |row| row.get(0))
        .unwrap()
}

fn file_len(path: &Path) -> u64 {
    std::fs::metadata(path).unwrap().len()
}

/// 填入 `rows` 筆、每筆約 `size` 位元組的假資料
fn fill(conn: &Connection, rows: usize, size: i64) {
    conn.execute_batch("CREATE TABLE IF NOT EXISTS pad(id INTEGER PRIMARY KEY, body BLOB); BEGIN;")
        .unwrap();
    for _ in 0..rows {
        conn.execute("INSERT INTO pad(body) VALUES(randomblob(?1))", [size])
            .unwrap();
    }
    conn.execute_batch("COMMIT").unwrap();
}

fn pad_hash(conn: &Connection) -> (String, i64) {
    let mut hasher = Sha256::new();
    let mut count = 0;
    let mut statement = conn
        .prepare("SELECT id, body FROM pad ORDER BY id")
        .unwrap();
    let mut rows = statement.query([]).unwrap();
    while let Some(row) = rows.next().unwrap() {
        let (id, body): (i64, Vec<u8>) = (row.get(0).unwrap(), row.get(1).unwrap());
        hasher.update(id.to_le_bytes());
        hasher.update(&body);
        count += 1;
    }
    (hex(&hasher.finalize()), count)
}

#[test]
fn new_database_keeps_the_setting_after_migrations_and_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("new.tndb");
    let password = new_password();

    // 與登入流程相同的順序：開啟、設定、才建立資料表
    let conn = tndb::open(&path, &password).unwrap();
    prepare_new_database(&conn).unwrap();
    run_migrations(&conn).unwrap();
    assert!(is_incremental(&conn).unwrap());
    drop(conn);

    let conn = tndb::open(&path, &password).unwrap();
    assert!(is_incremental(&conn).unwrap(), "設定應保存在檔案內");
    // 已經是漸進式回收時不會再重寫檔案
    assert!(!ensure_incremental(&conn).unwrap());
    assert_healthy(&conn);
}

#[test]
fn existing_database_is_switched_once_with_data_and_header_intact() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.tndb");
    let password = new_password();

    // 沒有設定過的資料庫（升級上來的舊資料庫就是這樣）
    let conn = tndb::open(&path, &password).unwrap();
    run_migrations(&conn).unwrap();
    conn.execute(
        "INSERT INTO cases(client_id, name) VALUES('T-001', '測試個案')",
        [],
    )
    .unwrap();
    fill(&conn, 2000, 1500);
    let mut header = vfs::read_header(&conn).unwrap();
    header.slots[0] = Some(b"placeholder recovery data".to_vec());
    vfs::write_header(&conn, &header).unwrap();
    assert!(!is_incremental(&conn).unwrap());
    let before = pad_hash(&conn);
    let salt = pragma_text(&conn, "cipher_salt");
    let version = pragma_i64(&conn, "user_version");
    let head_before = std::fs::read(&path).unwrap()[..HEADER_SIZE].to_vec();

    assert!(ensure_incremental(&conn).unwrap(), "第一次應做切換");
    assert!(is_incremental(&conn).unwrap());
    assert!(!ensure_incremental(&conn).unwrap(), "之後不再重做");
    drop(conn);

    let conn = tndb::open(&path, &password).unwrap();
    assert!(is_incremental(&conn).unwrap(), "設定應保存在檔案內");
    assert_healthy(&conn);
    assert_eq!(pad_hash(&conn), before);
    assert_eq!(pragma_i64(&conn, "user_version"), version);
    // 資料庫的鹽與檔頭都不變，還原資料因此仍然有效
    assert_eq!(pragma_text(&conn, "cipher_salt"), salt);
    assert_eq!(
        std::fs::read(&path).unwrap()[..HEADER_SIZE].to_vec(),
        head_before
    );
    let name: String = conn
        .query_row(
            "SELECT name FROM cases WHERE client_id = 'T-001'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(name, "測試個案");
}

#[test]
fn deleted_space_is_returned_in_small_batches() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("shrink.tndb");
    let password = new_password();
    let conn = tndb::open(&path, &password).unwrap();
    prepare_new_database(&conn).unwrap();
    // 約 30 MB 的假資料
    fill(&conn, 20_000, 1500);
    let full = file_len(&path);
    let page_size = pragma_i64(&conn, "page_size") as u64;

    // 刪除少量：低於門檻，不會開始回收
    conn.execute("DELETE FROM pad WHERE id <= 200", []).unwrap();
    let mut reclaimer = Reclaimer::new();
    let small = reclaimable_bytes(&conn).unwrap();
    assert!(small > 0 && small <= START_THRESHOLD_BYTES);
    assert!(!reclaimer.step(&conn).unwrap());
    assert!(!reclaimer.is_active());
    assert_eq!(reclaimable_bytes(&conn).unwrap(), small);

    // 刪除大部分：檔案不會自己縮小，空頁進入待回收清單
    conn.execute("DELETE FROM pad WHERE id % 4 != 0", [])
        .unwrap();
    let pending = reclaimable_bytes(&conn).unwrap();
    assert!(pending > START_THRESHOLD_BYTES, "待回收 {pending}");
    assert_eq!(file_len(&path), full);
    let remaining = pad_hash(&conn);

    // 交易進行中不回收
    conn.execute_batch("BEGIN").unwrap();
    assert!(!reclaimer.step(&conn).unwrap());
    conn.execute_batch("COMMIT").unwrap();

    // 每批最多回收 BATCH_PAGES 頁，檔案逐步縮小
    let mut batches = 0;
    let mut last = file_len(&path);
    while reclaimer.step(&conn).unwrap() {
        batches += 1;
        let now = file_len(&path);
        assert!(now < last, "每批之後檔案應縮小");
        // 檔尾的指標對照頁會跟著一起釋放，所以偶爾比一批多出幾頁
        assert!(
            last - now <= (u64::from(BATCH_PAGES) + 8) * page_size,
            "第 {batches} 批回收了 {} 頁",
            (last - now) / page_size
        );
        last = now;
        // 批與批之間照常讀寫
        if batches == 3 {
            conn.execute("INSERT INTO pad(body) VALUES(randomblob(1500))", [])
                .unwrap();
            conn.execute("DELETE FROM pad WHERE id = (SELECT max(id) FROM pad)", [])
                .unwrap();
            assert_healthy(&conn);
        }
        assert!(batches < 100_000, "回收沒有結束");
    }
    assert!(batches > 10, "應分成多批，實際 {batches} 批");
    assert!(!reclaimer.is_active());
    assert_eq!(reclaimable_bytes(&conn).unwrap(), 0);

    // 全部回收完：檔案大小等於檔頭加上實際使用的頁數，資料完好
    let pages = pragma_i64(&conn, "page_count") as u64;
    let end = file_len(&path);
    assert_eq!(end, HEADER_SIZE as u64 + pages * page_size);
    assert!(end < full / 2, "{full} -> {end}");
    assert_healthy(&conn);
    assert_eq!(pad_hash(&conn), remaining);
    drop(conn);

    let conn = tndb::open(&path, &password).unwrap();
    assert!(is_incremental(&conn).unwrap());
    assert_healthy(&conn);
    assert_eq!(pad_hash(&conn), remaining);
    println!("{full} -> {end} 位元組，共 {batches} 批");
}

#[test]
fn nothing_happens_on_a_database_without_the_setting() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plain.tndb");
    let conn = tndb::open(&path, &new_password()).unwrap();
    fill(&conn, 12_000, 1500);
    conn.execute("DELETE FROM pad", []).unwrap();
    let size = file_len(&path);
    let mut reclaimer = Reclaimer::new();
    assert!(!reclaimer.step(&conn).unwrap());
    assert_eq!(file_len(&path), size);
}
