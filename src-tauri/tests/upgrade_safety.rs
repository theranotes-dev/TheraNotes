//! 升級安全網的測試：升級前的備份、失敗時的回復、不需要升級時不留下多餘的檔案。
//!
//! 使用 `tests/fixtures/encrypted_v8.db`（v1.6.x 的加密資料庫，內容全部是假資料）。

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use sha2::{Digest, Sha256};
use theranotes_lib::migrations::{get_db_version, CURRENT_SCHEMA_VERSION};
use theranotes_lib::tndb::{self, convert};
use theranotes_lib::upgrade::{self, UpgradeFailure};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// 測試資料庫的密碼寫在 fixtures/README.md，從那裡讀出來
fn fixture_password() -> String {
    let readme = std::fs::read_to_string(fixture("README.md")).unwrap();
    let marker = "密碼是 `";
    let start = readme.find(marker).expect("README 裡找不到密碼") + marker.len();
    let end = readme[start..].find('`').unwrap() + start;
    readme[start..end].to_string()
}

/// 個案與紀錄的內容雜湊，用來比對升級前後
fn content_hash(conn: &Connection) -> String {
    let mut hasher = Sha256::new();
    for sql in [
        "SELECT id, client_id, name, gender, remarks, case_status, case_tags FROM cases ORDER BY id",
        "SELECT id, case_id, session_date, title, notes, psychologist_notes FROM sessions ORDER BY id",
    ] {
        let mut statement = conn.prepare(sql).unwrap();
        let columns = statement.column_count();
        let mut rows = statement.query([]).unwrap();
        while let Some(row) = rows.next().unwrap() {
            for index in 0..columns {
                let value: rusqlite::types::Value = row.get(index).unwrap();
                hasher.update(format!("{value:?}\x1f"));
            }
            hasher.update("\n");
        }
    }
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// 在暫存資料夾準備一份 v8 的 .tndb
fn v8_tndb(dir: &Path) -> (PathBuf, String) {
    let password = fixture_password();
    let db = dir.join("TheraNotes.db");
    std::fs::copy(fixture("encrypted_v8.db"), &db).unwrap();
    let path = convert::upgrade_legacy(&db, &password).unwrap();
    std::fs::remove_file(&db).unwrap();
    (path, password)
}

fn files_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn a_backup_is_made_before_upgrading_and_matches_the_old_data() {
    let dir = tempfile::tempdir().unwrap();
    let (path, password) = v8_tndb(dir.path());
    let conn = tndb::open(&path, &password).unwrap();
    assert_eq!(upgrade::pending_upgrade(&conn).unwrap(), Some(8));
    let before = content_hash(&conn);

    let backup = upgrade::migrate_with_backup(&conn, &path, true, None)
        .unwrap()
        .expect("應該要有升級前的備份");
    assert_eq!(backup, dir.path().join("TheraNotes.before-upgrade-v8.tndb"));
    assert_eq!(get_db_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);
    assert_eq!(content_hash(&conn), before);
    assert_eq!(upgrade::pending_upgrade(&conn).unwrap(), None);

    // 備份是升級前的樣子：版本 8、同一組密碼、內容相同
    let old = tndb::open(&backup, &password).unwrap();
    assert_eq!(get_db_version(&old).unwrap(), 8);
    assert_eq!(content_hash(&old), before);
    assert_eq!(
        files_in(dir.path()),
        ["TheraNotes.before-upgrade-v8.tndb", "TheraNotes.tndb"]
    );

    // 已是最新版時不再備份，也不改動既有的備份
    let backup_bytes = std::fs::read(&backup).unwrap();
    assert_eq!(
        upgrade::migrate_with_backup(&conn, &path, true, None).unwrap(),
        None
    );
    assert_eq!(std::fs::read(&backup).unwrap(), backup_bytes);
}

#[test]
fn a_failed_upgrade_leaves_the_database_as_it_was_and_keeps_the_backup() {
    let dir = tempfile::tempdir().unwrap();
    let (path, password) = v8_tndb(dir.path());
    let conn = tndb::open(&path, &password).unwrap();
    let before = content_hash(&conn);

    let failure =
        upgrade::migrate_with_backup(&conn, &path, true, Some(CURRENT_SCHEMA_VERSION)).unwrap_err();
    let UpgradeFailure::Migration { backup, .. } = &failure else {
        panic!("預期是升級途中失敗：{failure:?}");
    };
    let backup = backup.clone().expect("失敗時也要留下備份");
    let message = failure.to_string();
    assert!(message.contains("資料已回到升級前的狀態"), "{message}");
    assert!(message.contains("before-upgrade-v8"), "{message}");

    // 資料庫維持升級前的樣子，關閉重開也一樣
    assert_eq!(get_db_version(&conn).unwrap(), 8);
    assert_eq!(content_hash(&conn), before);
    drop(conn);
    let conn = tndb::open(&path, &password).unwrap();
    assert_eq!(get_db_version(&conn).unwrap(), 8);
    assert_eq!(content_hash(&conn), before);
    let integrity: String = conn
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");
    assert_eq!(
        content_hash(&tndb::open(&backup, &password).unwrap()),
        before
    );

    // 之後再試一次可以成功
    upgrade::migrate_with_backup(&conn, &path, true, None).unwrap();
    assert_eq!(get_db_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);
    assert_eq!(content_hash(&conn), before);
}

#[test]
fn nothing_is_upgraded_when_the_backup_cannot_be_made() {
    let dir = tempfile::tempdir().unwrap();
    let (path, password) = v8_tndb(dir.path());
    let conn = tndb::open(&path, &password).unwrap();
    let before = content_hash(&conn);

    // 備份的位置被一個非空的資料夾佔住，無法寫入
    let blocked = upgrade::backup_path(&path, 8);
    std::fs::create_dir(&blocked).unwrap();
    std::fs::write(blocked.join("placeholder"), b"x").unwrap();

    let failure = upgrade::migrate_with_backup(&conn, &path, true, None).unwrap_err();
    assert!(matches!(failure, UpgradeFailure::Backup(_)), "{failure:?}");
    assert!(failure.to_string().contains("尚未升級"));
    assert_eq!(get_db_version(&conn).unwrap(), 8);
    assert_eq!(content_hash(&conn), before);
}

#[test]
fn a_file_just_converted_from_db_needs_no_second_backup() {
    let dir = tempfile::tempdir().unwrap();
    let (path, password) = v8_tndb(dir.path());
    let conn = tndb::open(&path, &password).unwrap();
    assert_eq!(
        upgrade::migrate_with_backup(&conn, &path, false, None).unwrap(),
        None
    );
    assert_eq!(get_db_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);
    assert_eq!(files_in(dir.path()), ["TheraNotes.tndb"]);
}

#[test]
fn a_new_database_is_not_an_upgrade() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("TheraNotes.tndb");
    let password = fixture_password();
    let conn = tndb::open(&path, &password).unwrap();
    assert_eq!(upgrade::pending_upgrade(&conn).unwrap(), None);
    assert_eq!(
        upgrade::migrate_with_backup(&conn, &path, true, None).unwrap(),
        None
    );
    assert_eq!(get_db_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);
    assert_eq!(files_in(dir.path()), ["TheraNotes.tndb"]);
}

#[test]
fn a_database_from_a_newer_version_is_refused_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let (path, password) = v8_tndb(dir.path());
    let conn = tndb::open(&path, &password).unwrap();
    upgrade::migrate_with_backup(&conn, &path, false, None).unwrap();
    conn.pragma_update(None, "user_version", CURRENT_SCHEMA_VERSION + 1)
        .unwrap();
    let before = content_hash(&conn);

    let failure = upgrade::migrate_with_backup(&conn, &path, true, None).unwrap_err();
    assert!(
        matches!(failure, UpgradeFailure::NewerThanApp),
        "{failure:?}"
    );
    assert!(failure.to_string().contains("更新至最新版本"));
    assert_eq!(get_db_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION + 1);
    assert_eq!(content_hash(&conn), before);
    assert_eq!(files_in(dir.path()), ["TheraNotes.tndb"]);
}
