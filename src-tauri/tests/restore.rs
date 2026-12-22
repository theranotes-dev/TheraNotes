//! 從備份檔還原：檢查、讀取內容、準備與換上（#75）

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use chrono::{NaiveDate, NaiveDateTime};
use rusqlite::Connection;
use theranotes_lib::backups;
use theranotes_lib::migrations::run_migrations;
use theranotes_lib::restore::{self, RestoreError};
use theranotes_lib::tndb::{self, convert, recovery};

/// 同一次執行的測試共用一組密碼
static PASSWORD: LazyLock<String> = LazyLock::new(new_password);

/// 每次執行都不同的測試密碼，程式裡不放固定的密碼
fn new_password() -> String {
    use std::hash::{BuildHasher, Hasher};
    let random = || {
        std::collections::hash_map::RandomState::new()
            .build_hasher()
            .finish()
    };
    format!("{:016x}{:016x}", random(), random())
}

fn now() -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 12, 22)
        .unwrap()
        .and_hms_opt(8, 2, 0)
        .unwrap()
}

fn fill(conn: &Connection, cases: usize, sessions: usize) {
    for i in 0..cases {
        conn.execute(
            "INSERT INTO cases(client_id, name) VALUES(?1, ?2)",
            (format!("T{i:04}"), format!("測試個案 {i}")),
        )
        .unwrap();
    }
    for i in 0..sessions {
        conn.execute(
            "INSERT INTO sessions(case_id, session_date, title, notes)
             VALUES(1, '2026-01-01', ?1, '測試內容')",
            [format!("第 {i} 次")],
        )
        .unwrap();
    }
}

fn database(dir: &Path, cases: usize, sessions: usize) -> (PathBuf, Connection) {
    let path = dir.join(convert::FILE_NAME);
    let conn = tndb::open(&path, &PASSWORD).unwrap();
    run_migrations(&conn).unwrap();
    fill(&conn, cases, sessions);
    (path, conn)
}

fn count(conn: &Connection) -> i64 {
    conn.query_row("SELECT COUNT(*) FROM cases", [], |row| row.get(0))
        .unwrap()
}

#[test]
fn check_refuses_files_that_cannot_be_restored() {
    let dir = tempfile::tempdir().unwrap();
    let (current, conn) = database(dir.path(), 2, 1);
    let backup = backups::create(&current, &dir.path().join("backups"), now()).unwrap();
    drop(conn);

    assert!(restore::check(&backup, &current).is_ok());
    assert!(matches!(
        restore::check(&dir.path().join("沒有.tndb"), &current),
        Err(RestoreError::NotFound)
    ));
    assert!(matches!(
        restore::check(dir.path(), &current),
        Err(RestoreError::NotABackup)
    ));
    assert!(matches!(
        restore::check(&current, &current),
        Err(RestoreError::IsCurrent)
    ));

    // 複製到一半的備份
    let bytes = fs::read(&backup).unwrap();
    let partial = dir.path().join("partial.tndb");
    fs::write(&partial, &bytes[..bytes.len() - 1000]).unwrap();
    assert!(matches!(
        restore::check(&partial, &current),
        Err(RestoreError::NotABackup)
    ));
    // 只有檔頭
    fs::write(&partial, &bytes[..4096]).unwrap();
    assert!(restore::check(&partial, &current).is_err());
    // 空檔案、一般文字檔、未加密的 SQLite
    let other = dir.path().join("other.db");
    fs::write(&other, b"").unwrap();
    assert!(restore::check(&other, &current).is_err());
    fs::write(&other, "只是一份文字").unwrap();
    assert!(restore::check(&other, &current).is_err());
    let plain = dir.path().join("plain.db");
    Connection::open(&plain)
        .unwrap()
        .execute_batch("CREATE TABLE t(a)")
        .unwrap();
    assert_eq!(fs::metadata(&plain).unwrap().len() % 4096, 0);
    assert!(restore::check(&plain, &current).is_err());
}

#[test]
fn counts_are_read_with_the_open_connection() {
    let dir = tempfile::tempdir().unwrap();
    let (current, conn) = database(dir.path(), 3, 5);
    let backup = backups::create(&current, &dir.path().join("backups"), now()).unwrap();
    let before = fs::read(&backup).unwrap();
    fill_more(&conn);

    assert_eq!(restore::counts(&conn, &backup).unwrap(), Some((3, 5)));
    // 看過內容不會改動備份檔，也不留其他檔案
    assert_eq!(fs::read(&backup).unwrap(), before);
    assert_eq!(fs::read_dir(backup.parent().unwrap()).unwrap().count(), 1);
    // 可以重複查看，原本的連線不受影響
    assert_eq!(restore::counts(&conn, &backup).unwrap(), Some((3, 5)));
    assert_eq!(count(&conn), 4);
}

fn fill_more(conn: &Connection) {
    conn.execute(
        "INSERT INTO cases(client_id, name) VALUES('X1', '新的')",
        [],
    )
    .unwrap();
}

#[test]
fn counts_are_unknown_when_the_key_is_different() {
    let dir = tempfile::tempdir().unwrap();
    let (current, conn) = database(dir.path(), 3, 5);
    let backup = backups::create(&current, &dir.path().join("backups"), now()).unwrap();

    // 備份之後改過密碼
    recovery::change_password(&conn, &new_password()).unwrap();
    assert_eq!(restore::counts(&conn, &backup).unwrap(), None);
    // 讀不到之後，原本的連線仍可讀寫
    fill_more(&conn);
    assert_eq!(count(&conn), 4);
    // 改密碼之後的備份讀得到
    let later = backups::create(&current, &dir.path().join("later"), now()).unwrap();
    assert_eq!(restore::counts(&conn, &later).unwrap(), Some((4, 5)));

    // 另一個資料庫，密碼相同但金鑰不同
    let elsewhere = dir.path().join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    let (other, _other_conn) = database(&elsewhere, 1, 1);
    assert_eq!(restore::counts(&conn, &other).unwrap(), None);
    assert_eq!(count(&conn), 4);
}

/// 升級前的 1.6.x 備份與升級後的資料庫內容、金鑰都相同
#[test]
fn counts_are_read_from_a_1_6_backup_with_the_same_password() {
    let dir = tempfile::tempdir().unwrap();
    let (current, conn) = database(dir.path(), 3, 5);
    // 在網址裡有特殊意義的字元也要能開啟
    let folder = dir.path().join("備份 100% #1");
    fs::create_dir(&folder).unwrap();
    let legacy = folder.join("TheraNotes_backup_20250102_030405.db");
    convert::tndb_to_db(&current, &legacy).unwrap();
    let same_place = folder.join("TheraNotes_backup_20250102_030405.tndb");
    fs::copy(&current, &same_place).unwrap();
    fill_more(&conn);

    assert_eq!(restore::counts(&conn, &legacy).unwrap(), Some((3, 5)));
    assert_eq!(restore::counts(&conn, &same_place).unwrap(), Some((3, 5)));
    assert_eq!(count(&conn), 4);
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
}

#[test]
fn restores_a_backup_and_keeps_the_current_data() {
    let dir = tempfile::tempdir().unwrap();
    let (current, conn) = database(dir.path(), 3, 5);
    let backups_dir = dir.path().join("backups");
    let backup = backups::create(&current, &backups_dir, now()).unwrap();
    fill_more(&conn);

    let staged = restore::stage(&backup, &current).unwrap();
    // 準備好的時候還沒有動到目前的資料庫
    assert_eq!(count(&conn), 4);
    let safety = backups::create_before_restore(&current, &backups_dir, now()).unwrap();
    drop(conn);
    restore::commit(&staged, &current).unwrap();

    assert_eq!(fs::read(&current).unwrap(), fs::read(&backup).unwrap());
    let restored = tndb::open(&current, &PASSWORD).unwrap();
    assert_eq!(count(&restored), 3);
    // 還原前的資料另外保留，不算在一般備份裡，而且可以再還原回來
    assert_eq!(backups::list(&backups_dir).unwrap().len(), 1);
    assert_eq!(restore::created_at(&safety), Some(now()));
    assert_eq!(restore::counts(&restored, &safety).unwrap(), Some((4, 5)));
    drop(restored);
    let staged = restore::stage(&safety, &current).unwrap();
    restore::commit(&staged, &current).unwrap();
    assert_eq!(count(&tndb::open(&current, &PASSWORD).unwrap()), 4);
    // 資料夾內只有資料庫與備份，沒有暫存檔
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
}

#[test]
fn restores_a_1_6_backup() {
    let dir = tempfile::tempdir().unwrap();
    let (current, conn) = database(dir.path(), 3, 5);
    drop(conn);
    let legacy = dir.path().join("TheraNotes_backup_20250102_030405.db");
    let old = Connection::open(&legacy).unwrap();
    old.pragma_update(None, "key", PASSWORD.as_str()).unwrap();
    run_migrations(&old).unwrap();
    fill(&old, 1, 2);
    drop(old);

    restore::check(&legacy, &current).unwrap();
    let staged = restore::stage(&legacy, &current).unwrap();
    restore::commit(&staged, &current).unwrap();
    assert!(convert::is_tndb_file(&current).unwrap());
    assert_eq!(count(&tndb::open(&current, &PASSWORD).unwrap()), 1);
}

#[test]
fn a_journal_left_by_a_crash_does_not_reach_the_restored_database() {
    let dir = tempfile::tempdir().unwrap();
    let (current, conn) = database(dir.path(), 3, 5);
    let backups_dir = dir.path().join("backups");
    let backup = backups::create(&current, &backups_dir, now()).unwrap();
    drop(conn);
    let journal = dir.path().join("TheraNotes.tndb-journal");
    fs::write(&journal, vec![9u8; 5000]).unwrap();

    // 一般備份會拒絕，還原前的備份連同日誌檔一起保留
    assert!(backups::create(&current, &backups_dir, now()).is_err());
    let staged = restore::stage(&backup, &current).unwrap();
    let safety = backups::create_before_restore(&current, &backups_dir, now()).unwrap();
    let mut kept = safety.clone().into_os_string();
    kept.push("-journal");
    assert_eq!(fs::read(PathBuf::from(kept)).unwrap(), vec![9u8; 5000]);

    restore::commit(&staged, &current).unwrap();
    assert!(!journal.exists());
    assert_eq!(count(&tndb::open(&current, &PASSWORD).unwrap()), 3);
}

#[test]
fn a_failed_stage_leaves_the_database_alone() {
    let dir = tempfile::tempdir().unwrap();
    let (current, conn) = database(dir.path(), 3, 5);
    drop(conn);
    let before = fs::read(&current).unwrap();
    assert!(restore::stage(&dir.path().join("沒有.tndb"), &current).is_err());
    assert_eq!(fs::read(&current).unwrap(), before);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn time_comes_from_the_name_or_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let named = dir.path().join("TheraNotes_backup_20261222_080200_2.tndb");
    fs::write(&named, b"x").unwrap();
    assert_eq!(restore::created_at(&named), Some(now()));
    let renamed = dir.path().join("我的備份.tndb");
    fs::write(&renamed, b"x").unwrap();
    assert!(restore::created_at(&renamed).is_some());
    assert_eq!(restore::created_at(&dir.path().join("沒有.tndb")), None);
}

#[test]
fn a_damaged_backup_is_refused_when_the_key_matches() {
    let dir = tempfile::tempdir().unwrap();
    let (current, conn) = database(dir.path(), 3, 200);
    let backup = backups::create(&current, &dir.path().join("backups"), now()).unwrap();
    // 下載到一半，長度剛好是整頁
    let half = fs::metadata(&backup).unwrap().len() / 2 / 4096 * 4096;
    let file = fs::OpenOptions::new().write(true).open(&backup).unwrap();
    file.set_len(half).unwrap();
    drop(file);

    assert!(restore::check(&backup, &current).is_ok());
    assert!(matches!(
        restore::counts(&conn, &backup),
        Err(RestoreError::NotABackup)
    ));
    // 原本的連線不受影響
    assert_eq!(count(&conn), 3);
}

/// 換不上新檔案時，目前的資料庫與它的日誌檔都要留在原處
#[test]
fn a_failed_commit_keeps_the_journal() {
    let dir = tempfile::tempdir().unwrap();
    let (current, conn) = database(dir.path(), 2, 1);
    drop(conn);
    let journal = dir.path().join("TheraNotes.tndb-journal");
    fs::write(&journal, "日誌").unwrap();
    let before = fs::read(&current).unwrap();

    let missing = dir.path().join("沒有準備好的檔案");
    assert!(restore::commit(&missing, &current).is_err());

    assert_eq!(fs::read(&current).unwrap(), before);
    assert_eq!(fs::read_to_string(&journal).unwrap(), "日誌");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
}

/// 外接硬碟損壞、原本的資料夾不在時，仍要能由備份還原
#[test]
fn a_restore_goes_to_the_default_folder_when_the_original_one_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    let default_dir = dir.path().join("預設");
    fs::create_dir(&default_dir).unwrap();
    let gone = dir.path().join("外接硬碟").join("工作用.tndb");
    let default_file = default_dir.join("TheraNotes.tndb");

    assert_eq!(
        restore::destination(&gone, false, &default_dir).unwrap(),
        default_file
    );
    // 登入中才不見的，目前的資料還沒有備份
    let refused = restore::destination(&gone, true, &default_dir).unwrap_err();
    assert_eq!(refused.code(), "DATABASE_FOLDER_MISSING");
    // 預設的資料夾已有資料庫時不取代
    fs::write(default_dir.join("TheraNotes.db"), "其他資料").unwrap();
    let refused = restore::destination(&gone, false, &default_dir).unwrap_err();
    assert_eq!(refused.code(), "DATABASE_FOLDER_MISSING");

    // 資料夾還在時就是原本的位置，舊版的 .db 還原後是 .tndb
    fs::create_dir(gone.parent().unwrap()).unwrap();
    assert_eq!(
        restore::destination(&gone, false, &default_dir).unwrap(),
        gone
    );
    assert_eq!(
        restore::destination(&gone.with_extension("db"), true, &default_dir).unwrap(),
        gone
    );
}
