//! `.tndb` 單一檔案格式的測試：檔頭、讀寫層，以及強制結束程序後能否完好重開。
//!
//! 強制結束測試會把這支測試程式再執行一次當作子程序，由父程序在中途結束它。
//! 次數可用環境變數 `TNDB_CRASH_ITERS` 調整（預設 6）；要做較徹底的驗證時設成 100 以上。
//! 全部使用隨機產生的假資料。

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use rusqlite::Connection;
use sha2::{Digest, Sha256};
use theranotes_lib::tndb::header::{Header, FORMAT_VERSION, HEADER_SIZE, MAGIC, MAX_PAYLOAD};
use theranotes_lib::tndb::{self, vfs};

const PAGE: u64 = 4096;

// ---------- 共用工具 ----------

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// 檔案最前面 4096 位元組的雜湊
fn header_hash(path: &Path) -> String {
    let mut bytes = [0u8; HEADER_SIZE];
    std::fs::File::open(path)
        .unwrap()
        .read_exact(&mut bytes)
        .unwrap();
    hex(&Sha256::digest(bytes))
}

fn file_hash(path: &Path) -> String {
    hex(&Sha256::digest(std::fs::read(path).unwrap()))
}

/// 以 SQLite 預設讀寫層開啟（v1.6.x 的做法）
fn open_plain(path: &Path, password: &str) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "key", password)?;
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))?;
    Ok(conn)
}

/// `PRAGMA integrity_check` 為 ok，且 SQLCipher 的逐頁驗證沒有任何錯誤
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

/// 在檔頭的第一個槽放一段資料，模擬之後會存放的還原資料
fn put_slot(conn: &Connection, payload: &[u8]) {
    let mut header = vfs::read_header(conn).unwrap();
    header.slots[0] = Some(payload.to_vec());
    vfs::write_header(conn, &header).unwrap();
}

fn journal(path: &Path) -> PathBuf {
    PathBuf::from(format!("{}-journal", path.display()))
}

/// 每次執行都不同的測試密碼，程式裡不放固定的密碼
fn new_password() -> String {
    format!("{:016x}{:016x}", rand_u64(), rand_u64())
}

/// 不需要品質的亂數，只用來產生測試密碼與決定強制結束的時間點
fn rand_u64() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish()
}

// ---------- 檔頭 ----------

#[test]
fn header_round_trips_and_ignores_a_damaged_slot() {
    let mut header = Header::new();
    assert_eq!(header.version, FORMAT_VERSION);
    header.slots[0] = Some(vec![7u8; 89]);
    header.slots[1] = Some(vec![9u8; MAX_PAYLOAD]);
    let mut bytes = header.to_bytes();
    assert_eq!(&bytes[..8], MAGIC);
    assert_eq!(Header::from_bytes(&bytes).unwrap(), header);

    // 第一個槽寫到一半壞掉：檢查碼不符，視為空槽；另一個槽不受影響
    bytes[300] ^= 0xff;
    let damaged = Header::from_bytes(&bytes).unwrap();
    assert_eq!(damaged.slots[0], None);
    assert_eq!(damaged.slots[1], header.slots[1]);
}

#[test]
fn header_rejects_other_files_and_newer_versions() {
    let mut bytes = Header::new().to_bytes();
    bytes[0] = b'X';
    assert!(Header::from_bytes(&bytes).is_err());

    let mut bytes = Header::new().to_bytes();
    bytes[8..10].copy_from_slice(&(FORMAT_VERSION + 1).to_le_bytes());
    assert!(
        Header::from_bytes(&bytes).is_err(),
        "比程式新的格式版本不能硬開"
    );
}

// ---------- 基本操作 ----------

fn count(conn: &Connection) -> i64 {
    conn.query_row("SELECT count(*) FROM notes", [], |row| row.get(0))
        .unwrap()
}

/// 前一萬筆的內容摘要，用來確認資料沒有被改動
fn digest(conn: &Connection) -> String {
    conn.query_row(
        "SELECT total(id) || ':' || total(length(body)) || ':' || group_concat(substr(body,1,2),'')
         FROM (SELECT * FROM notes WHERE id <= 10000 ORDER BY id)",
        [],
        |row| row.get(0),
    )
    .unwrap()
}

fn check(step: &str, path: &Path, conn: &Connection, expected_header: &str) {
    assert_healthy(conn);
    assert_eq!(header_hash(path), expected_header, "{step}：檔頭被改動");
    let length = std::fs::metadata(path).unwrap().len();
    let pages: i64 = conn
        .query_row("PRAGMA page_count", [], |row| row.get(0))
        .unwrap();
    let pages = pages as u64;
    assert_eq!(
        length,
        HEADER_SIZE as u64 + pages * PAGE,
        "{step}：檔案長度應為檔頭加上頁數乘以頁面大小"
    );
}

#[test]
fn create_write_rekey_and_vacuum() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("TheraNotes.tndb");

    let (old, new, wrong) = (new_password(), new_password(), new_password());

    // 建立
    let conn = tndb::open(&path, &old).unwrap();
    conn.execute_batch(
        "CREATE TABLE notes(id INTEGER PRIMARY KEY, case_id INT, body TEXT);
         CREATE INDEX i_case ON notes(case_id);",
    )
    .unwrap();
    put_slot(&conn, &[0xA5; 89]);
    let header = header_hash(&path);
    let raw = std::fs::read(&path).unwrap();
    assert_eq!(&raw[..8], MAGIC);
    assert_ne!(
        &raw[HEADER_SIZE..HEADER_SIZE + 16],
        b"SQLite format 3\0",
        "資料庫第一頁應為密文"
    );
    assert!(
        !raw.windows(old.len())
            .any(|window| window == old.as_bytes()),
        "檔案內不得出現密碼明文"
    );
    check("建立", &path, &conn, &header);

    // 一萬筆：逐筆交易 2000 筆，加上單一交易 8000 筆
    for i in 0..2000 {
        conn.execute(
            "INSERT INTO notes(case_id, body) VALUES(?1, ?2)",
            (
                i % 50,
                format!("{:02}逐筆紀錄 {i} {}", i % 100, "內容".repeat(40)),
            ),
        )
        .unwrap();
    }
    conn.execute_batch("BEGIN").unwrap();
    for i in 2000..10000 {
        conn.execute(
            "INSERT INTO notes(case_id, body) VALUES(?1, ?2)",
            (
                i % 50,
                format!("{:02}批次紀錄 {i} {}", i % 100, "內容".repeat(40)),
            ),
        )
        .unwrap();
    }
    conn.execute_batch("COMMIT").unwrap();
    assert_eq!(count(&conn), 10000);
    let expected = digest(&conn);
    check("寫入一萬筆", &path, &conn, &header);

    // 關閉重開
    drop(conn);
    let conn = tndb::open(&path, &old).unwrap();
    assert_eq!(digest(&conn), expected);
    check("關閉後重開", &path, &conn, &header);
    assert!(tndb::open(&path, &wrong).is_err(), "錯誤密碼應失敗");

    // 不經這個讀寫層直接開 .tndb 應失敗，而且不得改動檔案
    let before = file_hash(&path);
    assert!(open_plain(&path, &old).is_err());
    assert_eq!(file_hash(&path), before);

    // 改密碼：資料重新加密，檔頭不動
    conn.pragma_update(None, "rekey", &new).unwrap();
    assert_eq!(digest(&conn), expected);
    drop(conn);
    assert!(tndb::open(&path, &old).is_err(), "舊密碼應失效");
    let conn = tndb::open(&path, &new).unwrap();
    assert_eq!(digest(&conn), expected);
    check("改密碼後重開", &path, &conn, &header);

    // 長大再縮小：再寫四萬筆，刪除，VACUUM
    conn.execute_batch("BEGIN").unwrap();
    for i in 10000..50000 {
        conn.execute(
            "INSERT INTO notes(case_id, body) VALUES(?1, ?2)",
            (
                i % 50,
                format!("{:02}大量 {i} {}", i % 100, "內容".repeat(60)),
            ),
        )
        .unwrap();
    }
    conn.execute_batch("COMMIT").unwrap();
    let big = std::fs::metadata(&path).unwrap().len();
    check("長大到五萬筆", &path, &conn, &header);
    conn.execute("DELETE FROM notes WHERE id > 10000", [])
        .unwrap();
    check("刪除四萬筆", &path, &conn, &header);
    conn.execute_batch("VACUUM").unwrap();
    let small = std::fs::metadata(&path).unwrap().len();
    assert!(small < big / 2, "VACUUM 後檔案應縮小（{big} → {small}）");
    assert_eq!(digest(&conn), expected);
    check("VACUUM", &path, &conn, &header);

    // 漸進式回收也會截斷檔案
    conn.execute_batch("PRAGMA auto_vacuum=INCREMENTAL; VACUUM;")
        .unwrap();
    conn.execute_batch("BEGIN").unwrap();
    for i in 0..20000 {
        conn.execute(
            "INSERT INTO notes(case_id, body) VALUES(?1, ?2)",
            (i % 50, "x".repeat(300)),
        )
        .unwrap();
    }
    conn.execute_batch("COMMIT; DELETE FROM notes WHERE id > 10000;")
        .unwrap();
    let before = std::fs::metadata(&path).unwrap().len();
    {
        let mut statement = conn.prepare("PRAGMA incremental_vacuum").unwrap();
        let mut rows = statement.query([]).unwrap();
        while rows.next().unwrap().is_some() {}
    }
    assert!(std::fs::metadata(&path).unwrap().len() < before);
    assert_eq!(digest(&conn), expected);
    check("漸進式回收", &path, &conn, &header);

    // 去掉檔頭後，預設讀寫層可用同一個密碼開啟：檔頭之後就是原樣的 SQLCipher 資料庫
    drop(conn);
    let stripped = dir.path().join("stripped.db");
    std::fs::write(&stripped, &std::fs::read(&path).unwrap()[HEADER_SIZE..]).unwrap();
    let plain = open_plain(&stripped, &new).unwrap();
    assert_eq!(digest(&plain), expected);
    assert_healthy(&plain);
}

#[test]
fn header_is_read_and_written_through_the_open_connection() {
    let dir = tempfile::tempdir().unwrap();
    let pw = new_password();
    let path = dir.path().join("a.tndb");
    let conn = tndb::open(&path, &pw).unwrap();
    conn.execute_batch("CREATE TABLE t(x); INSERT INTO t VALUES(1);")
        .unwrap();

    let fresh = vfs::read_header(&conn).unwrap();
    assert_eq!(fresh, Header::new());

    let mut header = fresh;
    header.slots[1] = Some(b"second slot".to_vec());
    vfs::write_header(&conn, &header).unwrap();
    assert_eq!(vfs::read_header(&conn).unwrap(), header);
    drop(conn);

    // 重開後還在，資料庫內容也沒有受影響
    let conn = tndb::open(&path, &pw).unwrap();
    assert_eq!(vfs::read_header(&conn).unwrap(), header);
    let value: i64 = conn
        .query_row("SELECT x FROM t", [], |row| row.get(0))
        .unwrap();
    assert_eq!(value, 1);
    assert_healthy(&conn);
}

#[test]
fn refuses_files_that_are_not_tndb() {
    let dir = tempfile::tempdir().unwrap();
    let pw = new_password();

    // 一般的 SQLCipher 資料庫（舊版 .db）
    let old = dir.path().join("old.db");
    let conn = open_plain(&old, &pw).unwrap();
    conn.execute_batch("CREATE TABLE t(x); INSERT INTO t VALUES(1);")
        .unwrap();
    drop(conn);
    let before = file_hash(&old);
    assert!(tndb::open(&old, &pw).is_err(), "舊版 .db 不能當成 .tndb 開");
    assert_eq!(file_hash(&old), before, "開啟失敗時不得改動檔案");

    // 比檔頭還短的檔案
    let short = dir.path().join("short.tndb");
    std::fs::File::create(&short)
        .unwrap()
        .write_all(b"TNDB\r\n\x1a\n")
        .unwrap();
    assert!(tndb::open(&short, &pw).is_err());
    assert_eq!(std::fs::read(&short).unwrap(), b"TNDB\r\n\x1a\n");
}

#[test]
fn locking_still_works_between_two_connections() {
    let dir = tempfile::tempdir().unwrap();
    let pw = new_password();
    let path = dir.path().join("a.tndb");
    let a = tndb::open(&path, &pw).unwrap();
    a.execute_batch("CREATE TABLE t(x); INSERT INTO t VALUES(1);")
        .unwrap();
    let b = tndb::open(&path, &pw).unwrap();
    b.busy_timeout(Duration::from_millis(100)).unwrap();

    a.execute_batch("BEGIN IMMEDIATE; INSERT INTO t VALUES(2);")
        .unwrap();
    let error = b.execute("INSERT INTO t VALUES(3)", []).unwrap_err();
    assert!(
        error.to_string().contains("locked"),
        "第二個連線寫入應被鎖擋下：{error}"
    );
    a.execute_batch("COMMIT").unwrap();
    b.execute("INSERT INTO t VALUES(3)", []).unwrap();

    // 交易中寫檔頭之後鎖仍然有效（檔頭走 SQLite 自己開啟的檔案）
    a.execute_batch("BEGIN IMMEDIATE; INSERT INTO t VALUES(4);")
        .unwrap();
    put_slot(&a, b"written inside a transaction");
    assert!(
        b.execute("INSERT INTO t VALUES(5)", []).is_err(),
        "寫檔頭後鎖不應消失"
    );
    a.execute_batch("COMMIT").unwrap();
    let total: i64 = a
        .query_row("SELECT count(*) FROM t", [], |row| row.get(0))
        .unwrap();
    assert_eq!(total, 4);
    assert_healthy(&a);
}

// ---------- 強制結束 ----------

const TOTAL_BALANCE: i64 = 100 * 1000;
const CHILD_ENV: &str = "TNDB_TEST_CHILD";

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

/// 子程序的進入點。一般執行測試時沒有設定環境變數，什麼都不做。
#[test]
fn crash_child_entry() {
    let Ok(spec) = std::env::var(CHILD_ENV) else {
        return;
    };
    // 測試框架會先印出「test 名稱 ... 」而不換行；先換行，之後的訊息才會各自成行
    say("");
    let parts: Vec<&str> = spec.split('\u{1f}').collect();
    let (path, mode, pw, rekeyed) = (Path::new(parts[0]), parts[1], parts[2], parts[3]);
    let conn = tndb::open(path, pw).unwrap();
    match mode {
        // 一個很大的未提交交易：快取刻意調小，髒頁會提前寫進主檔，留下待回復的日誌
        "txn" => {
            conn.execute_batch("PRAGMA cache_size=20; BEGIN;").unwrap();
            for i in 0..20000 {
                conn.execute(
                    "INSERT INTO log(n, pad) VALUES(?1, randomblob(400))",
                    [1_000_000 + i],
                )
                .unwrap();
            }
            conn.execute("UPDATE acct SET bal = bal + 12345", [])
                .unwrap();
            say("READY");
            std::thread::sleep(Duration::from_secs(120));
        }
        // 連續的小交易（轉帳，總額不變），穿插大範圍更新
        "bank" => {
            conn.execute_batch("PRAGMA cache_size=50;").unwrap();
            let mut n: i64 = conn
                .query_row("SELECT coalesce(max(n),0) FROM log", [], |row| row.get(0))
                .unwrap();
            loop {
                n += 1;
                let r = rand_u64();
                let (from, to, amount) = (
                    (r % 100) as i64,
                    ((r >> 8) % 100) as i64,
                    ((r >> 16) % 50) as i64,
                );
                conn.execute_batch("BEGIN").unwrap();
                conn.execute(
                    "UPDATE acct SET bal = bal - ?2 WHERE id = ?1",
                    [from, amount],
                )
                .unwrap();
                if n % 7 == 0 {
                    conn.execute(
                        "UPDATE pad SET b = randomblob(1500) WHERE id % 3 = ?1",
                        [n % 3],
                    )
                    .unwrap();
                }
                conn.execute("UPDATE acct SET bal = bal + ?2 WHERE id = ?1", [to, amount])
                    .unwrap();
                conn.execute("INSERT INTO log(n, pad) VALUES(?1, randomblob(200))", [n])
                    .unwrap();
                conn.execute_batch("COMMIT").unwrap();
                say(&format!("C {n}"));
            }
        }
        "rekey" => {
            say("READY");
            conn.pragma_update(None, "rekey", rekeyed).unwrap();
            say("DONE");
        }
        "vacuum" => {
            conn.execute("DELETE FROM pad WHERE id % 2 = 0", [])
                .unwrap();
            say("READY");
            conn.execute_batch("VACUUM").unwrap();
            say("DONE");
        }
        other => panic!("未知的模式 {other}"),
    }
}

fn spawn(path: &Path, mode: &str, pw: &str, rekeyed: &str) -> (Child, BufReader<ChildStdout>) {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "crash_child_entry",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(
            CHILD_ENV,
            format!("{}\u{1f}{mode}\u{1f}{pw}\u{1f}{rekeyed}", path.display()),
        )
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let out = BufReader::new(child.stdout.take().unwrap());
    (child, out)
}

/// 啟動子程序並等它印出 READY（資料庫已開啟、即將開始工作）
fn spawn_ready(
    path: &Path,
    mode: &str,
    pw: &str,
    rekeyed: &str,
) -> (Child, BufReader<ChildStdout>) {
    let (child, mut out) = spawn(path, mode, pw, rekeyed);
    let mut line = String::new();
    loop {
        line.clear();
        assert!(out.read_line(&mut line).unwrap() > 0, "子程序沒有就緒");
        if line.trim() == "READY" {
            return (child, out);
        }
    }
}

fn wait_done(mut child: Child, mut out: BufReader<ChildStdout>) {
    let mut rest = String::new();
    out.read_to_string(&mut rest).unwrap();
    assert!(rest.contains("DONE"), "子程序沒有完成：{rest}");
    assert!(child.wait().unwrap().success());
}

/// 建立基準資料庫：100 個帳戶（總額固定）、填充資料、空的紀錄表
fn make_base(path: &Path, pw: &str, pad_rows: i64) -> String {
    let conn = tndb::open(path, pw).unwrap();
    conn.execute_batch(
        "CREATE TABLE acct(id INTEGER PRIMARY KEY, bal INT);
         CREATE TABLE pad(id INTEGER PRIMARY KEY, b BLOB);
         CREATE TABLE log(n INTEGER PRIMARY KEY, pad BLOB);
         BEGIN;",
    )
    .unwrap();
    for i in 0..100 {
        conn.execute("INSERT INTO acct VALUES(?1, 1000)", [i])
            .unwrap();
    }
    for i in 0..pad_rows {
        conn.execute("INSERT INTO pad VALUES(?1, randomblob(1500))", [i])
            .unwrap();
    }
    conn.execute_batch("COMMIT").unwrap();
    put_slot(&conn, &[0x5A; 89]);
    header_hash(path)
}

fn verify(path: &Path, password: &str, header: &str) -> Connection {
    let conn =
        tndb::open(path, password).unwrap_or_else(|error| panic!("強制結束後無法開啟：{error}"));
    assert_healthy(&conn);
    let total: i64 = conn
        .query_row("SELECT sum(bal) FROM acct", [], |row| row.get(0))
        .unwrap();
    assert_eq!(total, TOTAL_BALANCE, "帳戶總額不符，交易沒有完整回復");
    let (rows, max): (i64, i64) = conn
        .query_row("SELECT count(*), coalesce(max(n),0) FROM log", [], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .unwrap();
    assert_eq!(rows, max, "紀錄表有缺號");
    assert_eq!(header_hash(path), header, "檔頭被改動");
    conn
}

#[test]
fn survives_a_kill_during_a_large_uncommitted_transaction() {
    let dir = tempfile::tempdir().unwrap();
    let pw = new_password();
    let path = dir.path().join("a.tndb");
    let header = make_base(&path, &pw, 200);
    let size = std::fs::metadata(&path).unwrap().len();
    for _ in 0..3 {
        let (mut child, _out) = spawn_ready(&path, "txn", &pw, "");
        assert!(journal(&path).exists(), "應有回復日誌");
        assert!(
            std::fs::metadata(&path).unwrap().len() > size,
            "未提交的資料應已寫進主檔"
        );
        child.kill().unwrap();
        child.wait().unwrap();

        let conn = verify(&path, &pw, &header);
        let rows: i64 = conn
            .query_row("SELECT count(*) FROM log", [], |row| row.get(0))
            .unwrap();
        assert_eq!(rows, 0, "未提交的資料應被回復");
        drop(conn);
        assert_eq!(
            std::fs::metadata(&path).unwrap().len(),
            size,
            "回復後檔案應縮回原大小"
        );
    }
}

#[test]
fn survives_kills_at_random_points_between_transactions() {
    let dir = tempfile::tempdir().unwrap();
    let pw = new_password();
    let path = dir.path().join("b.tndb");
    let header = make_base(&path, &pw, 600);
    // 同一個檔案反覆使用，損壞會累積
    for _ in 0..iterations() {
        let (mut child, out) = spawn(&path, "bank", &pw, "");
        let (sender, receiver) = std::sync::mpsc::channel();
        let reader = std::thread::spawn(move || {
            let mut last = 0i64;
            for line in out.lines().map_while(Result::ok) {
                if let Some(value) = line.strip_prefix("C ") {
                    last = value.parse().unwrap();
                    let _ = sender.send(());
                }
            }
            last
        });
        // 等子程序完成第一筆交易才開始計時，避免結束在開啟資料庫之前
        receiver
            .recv_timeout(Duration::from_secs(120))
            .expect("子程序沒有開始寫入");
        std::thread::sleep(Duration::from_millis(rand_u64() % 250));
        child.kill().unwrap();
        child.wait().unwrap();
        let acknowledged = reader.join().unwrap();

        let conn = verify(&path, &pw, &header);
        let max: i64 = conn
            .query_row("SELECT coalesce(max(n),0) FROM log", [], |row| row.get(0))
            .unwrap();
        assert!(
            max >= acknowledged,
            "已回報提交的交易 {acknowledged} 遺失（資料庫只到 {max}）"
        );
    }
}

#[test]
fn survives_a_kill_during_rekey_and_vacuum() {
    let dir = tempfile::tempdir().unwrap();
    let pw = new_password();
    let rekeyed = new_password();
    let base = dir.path().join("base.tndb");
    let header = make_base(&base, &pw, 6000); // 約 10 MB
    let path = dir.path().join("c.tndb");
    let n = iterations();
    let reset = || {
        std::fs::copy(&base, &path).unwrap();
        let _ = std::fs::remove_file(journal(&path));
    };

    // 改密碼：先量完整做一次要多久，再在不同進度強制結束
    reset();
    let (child, out) = spawn_ready(&path, "rekey", &pw, &rekeyed);
    let started = Instant::now();
    wait_done(child, out);
    let full = started.elapsed();
    drop(verify(&path, &rekeyed, &header));
    for i in 0..n {
        reset();
        let (mut child, _out) = spawn_ready(&path, "rekey", &pw, &rekeyed);
        let fraction = (i as f64 + (rand_u64() % 100) as f64 / 100.0) / n as f64;
        std::thread::sleep(full.mul_f64(fraction * 1.1));
        let _ = child.kill();
        child.wait().unwrap();
        // 不是停在舊密碼，就是已換成新密碼；不能兩個都打不開
        match tndb::open(&path, &pw) {
            Ok(conn) => {
                drop(conn);
                drop(verify(&path, &pw, &header));
                assert!(tndb::open(&path, &rekeyed).is_err());
            }
            Err(_) => drop(verify(&path, &rekeyed, &header)),
        }
    }

    // VACUUM
    reset();
    let (child, out) = spawn_ready(&path, "vacuum", &pw, "");
    let started = Instant::now();
    wait_done(child, out);
    let full = started.elapsed();
    for i in 0..n {
        reset();
        let (mut child, _out) = spawn_ready(&path, "vacuum", &pw, "");
        let fraction = (i as f64 + (rand_u64() % 100) as f64 / 100.0) / n as f64;
        std::thread::sleep(full.mul_f64(fraction * 1.1));
        let _ = child.kill();
        child.wait().unwrap();
        let conn = verify(&path, &pw, &header);
        let rows: i64 = conn
            .query_row("SELECT count(*) FROM pad", [], |row| row.get(0))
            .unwrap();
        assert!(rows == 6000 || rows == 3000, "pad 筆數異常 {rows}");
    }
}
