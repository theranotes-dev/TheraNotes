//! 舊版 `.db` 升級為 `.tndb`、匯出為 `.db` 的測試。
//!
//! 確認三件事：轉換前後資料完全相同、去掉檔頭可以轉回、轉換中途強制結束不會留下
//! 不完整的檔案。強制結束測試會把這支測試程式再執行一次當作子程序；次數可用環境變數
//! `TNDB_CRASH_ITERS` 調整（預設 6）。全部使用假資料。

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use rusqlite::Connection;
use sha2::{Digest, Sha256};
use theranotes_lib::migrations::{run_migrations, CURRENT_SCHEMA_VERSION};
use theranotes_lib::tndb::convert::{
    convert_legacy, db_to_tndb, discard_empty_database, has_no_content, has_tndb_extension,
    is_empty_database, is_tndb_file, locate, open_file, sidecars, tndb_to_db, UpgradeError,
    FILE_NAME, LEGACY_FILE_NAME,
};
use theranotes_lib::tndb::header::{Header, HEADER_SIZE};
use theranotes_lib::tndb::{self, recovery};

// ---------- 共用工具 ----------

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn file_hash(path: &Path) -> String {
    hex(&Sha256::digest(std::fs::read(path).unwrap()))
}

/// 不需要品質的亂數，只用來產生測試密碼、填充內容與決定強制結束的時間點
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

/// 以 SQLite 預設讀寫層開啟（v1.6.x 的做法）
fn open_plain(path: &Path, password: &str) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "key", password)?;
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))?;
    Ok(conn)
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

/// 所有資料表的結構與內容（加上 user_version）的雜湊，以及資料筆數。
/// 用來比對轉換前後資料是否完全相同。
fn dump_hash(conn: &Connection) -> (String, u64) {
    let mut hasher = Sha256::new();
    let mut rows = 0u64;
    let mut statement = conn
        .prepare("SELECT type, name, coalesce(sql,'') FROM sqlite_master ORDER BY type, name")
        .unwrap();
    let objects: Vec<(String, String, String)> = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .map(|row| row.unwrap())
        .collect();
    for (kind, name, sql) in &objects {
        hasher.update(format!("{kind}|{name}|{sql}\n"));
        if kind != "table" {
            continue;
        }
        let mut statement = conn
            .prepare(&format!("SELECT * FROM \"{name}\" ORDER BY rowid"))
            .unwrap();
        let columns = statement.column_count();
        let mut query = statement.query([]).unwrap();
        while let Some(row) = query.next().unwrap() {
            rows += 1;
            for i in 0..columns {
                let value: rusqlite::types::Value = row.get(i).unwrap();
                hasher.update(format!("{value:?}\x1f"));
            }
            hasher.update(b"\n");
        }
    }
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    hasher.update(format!("user_version={version}"));
    (hex(&hasher.finalize()), rows)
}

/// 用 v1.6.x 的方式（預設讀寫層加上正式的 migrations）建立一個有資料的舊版資料庫
fn make_legacy_db(path: &Path, password: &str) -> (String, u64) {
    let conn = open_plain(path, password).unwrap();
    run_migrations(&conn).unwrap();
    conn.execute_batch("BEGIN").unwrap();
    for i in 0..120 {
        conn.execute(
            "INSERT INTO cases(client_id, name, gender, birth_date, address)
             VALUES(?1, ?2, '女', '1990-01-01', '（測試資料）某市某區某路 1 號')",
            (format!("T{i:04}"), format!("測試個案 {i}")),
        )
        .unwrap();
    }
    for i in 0..1500 {
        conn.execute(
            "INSERT INTO sessions(case_id, session_date, title, notes, psychologist_notes)
             VALUES(?1, '2026-01-01', ?2, ?3, ?4)",
            (
                i % 120 + 1,
                format!("第 {i} 次晤談"),
                "（測試資料）晤談紀錄內容。".repeat(60),
                "（測試資料）札記。".repeat(15),
            ),
        )
        .unwrap();
    }
    for i in 0..300 {
        conn.execute(
            "INSERT INTO appointments(case_id, appointment_date, appointment_time)
             VALUES(?1, '2026-02-01', '10:00')",
            [i % 120 + 1],
        )
        .unwrap();
    }
    conn.execute_batch("COMMIT").unwrap();
    let version: u32 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, CURRENT_SCHEMA_VERSION);
    dump_hash(&conn)
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

/// 測試資料說明文件裡記載的加密檔密碼（寫在「密碼是」後面的反引號內）
fn fixture_password() -> String {
    let readme = std::fs::read_to_string(fixture("README.md")).unwrap();
    let after = readme.split("密碼是 `").nth(1).expect("README 應記載密碼");
    after.split('`').next().unwrap().to_string()
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

// ---------- 升級與轉回 ----------

/// 轉換成同資料夾、同檔名的 .tndb
fn convert(db: &Path, password: &str) -> Result<PathBuf, UpgradeError> {
    let tndb = db.with_extension("tndb");
    convert_legacy(db, &tndb, password)?;
    Ok(tndb)
}

#[test]
fn legacy_db_upgrades_with_identical_data_and_converts_back_byte_for_byte() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join(LEGACY_FILE_NAME);
    let pw = new_password();
    let (dump_before, rows_before) = make_legacy_db(&db, &pw);
    let db_hash = file_hash(&db);
    let db_len = std::fs::metadata(&db).unwrap().len();

    let tndb_path = convert(&db, &pw).unwrap();
    assert_eq!(tndb_path, dir.path().join(FILE_NAME));
    assert_eq!(file_hash(&db), db_hash, "原本的 .db 不得被改動");
    assert_eq!(
        names_in(dir.path()),
        [LEGACY_FILE_NAME, FILE_NAME],
        "只應有原檔與新檔，不留暫存檔"
    );
    assert_eq!(
        std::fs::metadata(&tndb_path).unwrap().len(),
        db_len + HEADER_SIZE as u64
    );
    assert!(is_tndb_file(&tndb_path).unwrap());
    assert!(!is_tndb_file(&db).unwrap());

    // 同一組密碼可以開啟，資料逐筆相同，不需要再跑遷移
    let conn = tndb::open(&tndb_path, &pw).unwrap();
    assert_healthy(&conn);
    assert_eq!(dump_hash(&conn), (dump_before, rows_before));
    run_migrations(&conn).unwrap();
    drop(conn);

    // 去掉檔頭轉回：與原檔位元組完全相同
    let back = dir.path().join("back.db");
    tndb_to_db(&tndb_path, &back).unwrap();
    assert_eq!(file_hash(&back), db_hash);
}

#[test]
fn real_v1_fixture_upgrades_with_identical_data() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join(LEGACY_FILE_NAME);
    std::fs::copy(fixture("encrypted_v8.db"), &db).unwrap();
    let pw = fixture_password();
    let db_hash = file_hash(&db);
    let conn = open_plain(&db, &pw).unwrap();
    let before = dump_hash(&conn);
    drop(conn);
    assert!(before.1 > 0, "測試資料庫應該有資料");

    let tndb_path = convert(&db, &pw).unwrap();
    assert_eq!(file_hash(&db), db_hash);
    let conn = tndb::open(&tndb_path, &pw).unwrap();
    assert_healthy(&conn);
    assert_eq!(dump_hash(&conn), before);
    drop(conn);

    let back = dir.path().join("back.db");
    tndb_to_db(&tndb_path, &back).unwrap();
    assert_eq!(file_hash(&back), db_hash);
}

#[test]
fn export_after_writing_opens_with_the_old_reader() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join(LEGACY_FILE_NAME);
    let pw = new_password();
    make_legacy_db(&db, &pw);
    let tndb_path = convert(&db, &pw).unwrap();

    // 在 .tndb 上新增、修改、刪除，並在檔頭放資料
    let conn = open_file(&tndb_path).unwrap();
    conn.pragma_update(None, "key", &pw).unwrap();
    conn.execute(
        "INSERT INTO cases(client_id, name) VALUES('NEW1', '升級後新增')",
        [],
    )
    .unwrap();
    conn.execute(
        "UPDATE sessions SET notes = notes || '（補充）' WHERE id % 10 = 0",
        [],
    )
    .unwrap();
    conn.execute("DELETE FROM appointments WHERE id % 4 = 0", [])
        .unwrap();
    let mut header = tndb::vfs::read_header(&conn).unwrap();
    header.slots[0] = Some(b"placeholder".to_vec());
    tndb::vfs::write_header(&conn, &header).unwrap();
    let after = dump_hash(&conn);
    drop(conn);

    let exported = dir.path().join("exported.db");
    tndb_to_db(&tndb_path, &exported).unwrap();
    assert!(!is_tndb_file(&exported).unwrap());
    let conn = open_plain(&exported, &pw).unwrap();
    assert_healthy(&conn);
    assert_eq!(dump_hash(&conn), after);
    drop(conn);

    // 匯出的 .db 可以再升級回來，資料仍然相同
    let again = dir.path().join("again.tndb");
    db_to_tndb(&exported, &again).unwrap();
    let conn = tndb::open(&again, &pw).unwrap();
    assert_eq!(dump_hash(&conn), after);
}

// ---------- 拒絕與失敗 ----------

#[test]
fn wrong_password_stops_before_converting() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join(LEGACY_FILE_NAME);
    let pw = new_password();
    make_legacy_db(&db, &pw);
    let db_hash = file_hash(&db);

    let error = convert(&db, &new_password()).unwrap_err();
    assert!(
        matches!(error, UpgradeError::WrongPasswordOrCorrupt),
        "{error:?}"
    );
    assert_eq!(names_in(dir.path()), [LEGACY_FILE_NAME]);
    assert_eq!(file_hash(&db), db_hash);
}

#[test]
fn conversion_refuses_unsuitable_sources() {
    let dir = tempfile::tempdir().unwrap();
    let pw = new_password();
    let db = dir.path().join(LEGACY_FILE_NAME);
    make_legacy_db(&db, &pw);
    let tndb_path = dir.path().join(FILE_NAME);
    db_to_tndb(&db, &tndb_path).unwrap();

    // 已經是 .tndb 的檔案不可以再加一層檔頭
    let twice = dir.path().join("twice.tndb");
    assert!(db_to_tndb(&tndb_path, &twice).is_err());
    assert!(!twice.exists());

    // 不是 .tndb 的檔案不可以當成 .tndb 去掉檔頭
    let wrong = dir.path().join("wrong.db");
    assert!(tndb_to_db(&db, &wrong).is_err());
    assert!(!wrong.exists());
    let short = dir.path().join("short.tndb");
    std::fs::write(&short, b"TNDB").unwrap();
    assert!(tndb_to_db(&short, &wrong).is_err());
    assert!(!wrong.exists());

    // 空檔
    let empty = dir.path().join("empty.db");
    std::fs::write(&empty, b"").unwrap();
    let out = dir.path().join("out.tndb");
    assert!(db_to_tndb(&empty, &out).is_err());
    assert!(!out.exists());

    // 旁邊留有未完成寫入的日誌檔
    let journal = dir.path().join(format!("{LEGACY_FILE_NAME}-journal"));
    std::fs::write(&journal, b"pending").unwrap();
    assert!(db_to_tndb(&db, &out).is_err());
    assert!(!out.exists());
    std::fs::remove_file(&journal).unwrap();

    // 目的地無法寫入：回報錯誤，不留暫存檔
    let missing = dir.path().join("no-such-dir").join(FILE_NAME);
    assert!(db_to_tndb(&db, &missing).is_err());
    assert!(names_in(dir.path()).iter().all(|n| !n.ends_with(".tmp")));
}

#[test]
fn locate_prefers_tndb_then_legacy_then_a_new_tndb() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(locate(dir.path()), dir.path().join(FILE_NAME));

    std::fs::write(dir.path().join(LEGACY_FILE_NAME), b"x").unwrap();
    assert_eq!(locate(dir.path()), dir.path().join(LEGACY_FILE_NAME));

    std::fs::write(dir.path().join(FILE_NAME), b"x").unwrap();
    assert_eq!(locate(dir.path()), dir.path().join(FILE_NAME));

    assert!(has_tndb_extension(Path::new("a/TheraNotes.tndb")));
    assert!(has_tndb_extension(Path::new("a/TheraNotes.TNDB")));
    assert!(!has_tndb_extension(Path::new("a/TheraNotes.db")));
    assert!(!has_tndb_extension(Path::new("a/tndb")));
}

// ---------- 強制結束 ----------

const CHILD_ENV: &str = "TNDB_CONVERT_CHILD";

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

/// 子程序的進入點：不停地把同一個來源轉成 out_N.tndb，直到被父程序結束。
/// 一般執行測試時沒有設定環境變數，什麼都不做。
#[test]
fn convert_child_entry() {
    let Ok(spec) = std::env::var(CHILD_ENV) else {
        return;
    };
    // 測試框架會先印出「test 名稱 ... 」而不換行；先換行，之後的訊息才會各自成行
    say("");
    let (source, dir) = spec.split_once('\u{1f}').unwrap();
    say("READY");
    for i in 0..u32::MAX {
        db_to_tndb(
            Path::new(source),
            &Path::new(dir).join(format!("out_{i}.tndb")),
        )
        .unwrap();
    }
}

#[test]
fn killing_a_conversion_never_leaves_a_partial_file() {
    let dir = tempfile::tempdir().unwrap();
    // 轉換不看資料庫內容，用一個夠大的檔案讓強制結束有機會落在複製途中
    let source = dir.path().join("source.db");
    let mut bytes = vec![0u8; 24 * 1024 * 1024];
    for chunk in bytes.chunks_mut(8) {
        chunk.copy_from_slice(&rand_u64().to_le_bytes()[..chunk.len()]);
    }
    std::fs::write(&source, &bytes).unwrap();
    let source_hash = hex(&Sha256::digest(&bytes));
    let expected_len = (bytes.len() + HEADER_SIZE) as u64;

    let mut completed = 0usize;
    let mut interrupted = 0usize;
    for round in 0..iterations() {
        let out_dir = dir.path().join(format!("round_{round}"));
        std::fs::create_dir(&out_dir).unwrap();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "convert_child_entry",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(
                CHILD_ENV,
                format!("{}\u{1f}{}", source.display(), out_dir.display()),
            )
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        loop {
            line.clear();
            assert!(out.read_line(&mut line).unwrap() > 0, "子程序沒有就緒");
            if line.trim() == "READY" {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(20 + rand_u64() % 400));
        child.kill().unwrap();
        child.wait().unwrap();

        for name in names_in(&out_dir) {
            let path = out_dir.join(&name);
            if name.ends_with(".tmp") {
                // 被中斷的那一次只會留下暫存檔，正式檔名不會出現
                interrupted += 1;
                continue;
            }
            assert!(name.ends_with(".tndb"), "非預期的檔案 {name}");
            let content = std::fs::read(&path).unwrap();
            assert_eq!(content.len() as u64, expected_len, "{name} 不完整");
            let head: [u8; HEADER_SIZE] = content[..HEADER_SIZE].try_into().unwrap();
            Header::from_bytes(&head).unwrap();
            assert_eq!(
                hex(&Sha256::digest(&content[HEADER_SIZE..])),
                source_hash,
                "{name} 的內容與來源不同"
            );
            completed += 1;
        }
        std::fs::remove_dir_all(&out_dir).unwrap();
    }
    assert_eq!(
        hex(&Sha256::digest(std::fs::read(&source).unwrap())),
        source_hash
    );
    println!("完成的轉換 {completed} 次，被中斷的 {interrupted} 次");
    assert!(completed + interrupted > 0);
}

/// 0 位元組的檔案會被 SQLite 當成新的資料庫，任何密碼都能開啟，所以登入前要先認出來
#[test]
fn files_without_a_database_are_recognised() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE_NAME);

    std::fs::write(&path, b"").unwrap();
    assert!(is_empty_database(&path).unwrap());

    // 開啟過一次就會補上檔頭，仍然沒有內容
    drop(tndb::open(&path, &new_password()).unwrap());
    assert_eq!(std::fs::metadata(&path).unwrap().len(), HEADER_SIZE as u64);
    assert!(is_empty_database(&path).unwrap());

    let password = new_password();
    let conn = tndb::open(&path, &password).unwrap();
    run_migrations(&conn).unwrap();
    drop(conn);
    assert!(!is_empty_database(&path).unwrap());

    let legacy = dir.path().join(LEGACY_FILE_NAME);
    std::fs::write(&legacy, b"").unwrap();
    assert!(is_empty_database(&legacy).unwrap());
    // 舊版資料庫只有一頁時，大小剛好與檔頭相同
    let conn = open_plain(&legacy, &password).unwrap();
    conn.pragma_update(None, "user_version", 1).unwrap();
    drop(conn);
    assert_eq!(
        std::fs::metadata(&legacy).unwrap().len(),
        HEADER_SIZE as u64
    );
    assert!(!is_empty_database(&legacy).unwrap());

    assert!(is_empty_database(&dir.path().join("沒有.tndb")).is_err());
}

/// 第一次建立到一半就中斷：檔案有大小，開啟後退回成沒有內容，任何密碼都能開啟
#[test]
fn a_database_interrupted_while_being_created_has_no_content() {
    let dir = tempfile::tempdir().unwrap();
    let half = dir.path().join("half.tndb");
    let path = dir.path().join(FILE_NAME);
    let [journal, ..] = sidecars(&half);

    let conn = tndb::open(&half, &new_password()).unwrap();
    conn.pragma_update(None, "cache_size", 5).unwrap();
    conn.execute_batch(
        "BEGIN; CREATE TABLE t(x);
         WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 500)
         INSERT INTO t SELECT randomblob(1000) FROM n;",
    )
    .unwrap();
    // 交易還沒完成時的檔案，就是強制結束後留下的樣子
    std::fs::copy(&half, &path).unwrap();
    std::fs::copy(&journal, &sidecars(&path)[0]).unwrap();
    drop(conn);
    assert!(!is_empty_database(&path).unwrap());

    let password = new_password();
    let conn = tndb::open(&path, &password).unwrap();
    assert!(has_no_content(&conn).unwrap());
    run_migrations(&conn).unwrap();
    assert!(!has_no_content(&conn).unwrap());
}

#[test]
fn only_empty_files_are_discarded_before_creating_a_database() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE_NAME);
    assert!(!discard_empty_database(&path).unwrap());

    // 檔頭還留著以前的還原資料：不能帶進新的資料庫
    let password = new_password();
    let conn = tndb::open(&path, &password).unwrap();
    run_migrations(&conn).unwrap();
    recovery::issue(&conn, &password).unwrap();
    drop(conn);
    assert!(!discard_empty_database(&path).unwrap());
    let whole = std::fs::read(&path).unwrap();
    assert!(whole.len() > HEADER_SIZE);

    std::fs::write(&path, &whole[..HEADER_SIZE]).unwrap();
    for file in sidecars(&path) {
        std::fs::write(file, b"old").unwrap();
    }
    assert!(discard_empty_database(&path).unwrap());
    assert!(!path.exists());
    assert!(sidecars(&path).iter().all(|file| !file.exists()));

    let conn = tndb::open(&path, &new_password()).unwrap();
    run_migrations(&conn).unwrap();
    assert!(!recovery::has_recovery_data(&conn).unwrap());
}

/// 比對到一半時 SQLite 收回空間、檔案變短，也算是有人寫入，要重新複製
#[test]
fn a_file_that_shrinks_while_it_is_compared_is_copied_again() {
    let dir = tempfile::tempdir().unwrap();
    let (source, copy) = (dir.path().join("來源.db"), dir.path().join("複本.db"));
    std::fs::write(&source, vec![7u8; 1 << 20]).unwrap();
    let mut shrunk = false;

    tndb::convert::copy_open_database(&source, &copy, &|action| action(), &mut |done, total| {
        if !shrunk && done > total / 2 {
            shrunk = true;
            let file = std::fs::OpenOptions::new()
                .write(true)
                .open(&source)
                .unwrap();
            file.set_len(1 << 19).unwrap();
        }
    })
    .unwrap();

    assert!(shrunk);
    assert_eq!(
        std::fs::read(&copy).unwrap(),
        std::fs::read(&source).unwrap()
    );
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
}
