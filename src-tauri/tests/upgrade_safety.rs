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

/// 升級前的備份放在 `備份` 資料夾
fn upgrade_with_backup(
    conn: &Connection,
    path: &Path,
    fail_after: Option<u32>,
) -> Result<Option<PathBuf>, UpgradeFailure> {
    let folder = backups(path);
    let folders = move || {
        std::fs::create_dir_all(&folder).unwrap();
        vec![folder.clone()]
    };
    upgrade::migrate_with_backup(conn, path, Some(&folders), fail_after)
}

fn backups(path: &Path) -> PathBuf {
    path.with_file_name("備份")
}

/// 在暫存資料夾準備一份 v8 的 .tndb
fn v8_tndb(dir: &Path) -> (PathBuf, String) {
    let password = fixture_password();
    let db = dir.join("TheraNotes.db");
    std::fs::copy(fixture("encrypted_v8.db"), &db).unwrap();
    let path = db.with_extension("tndb");
    convert::convert_legacy(&db, &path, &password).unwrap();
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

    let backup = upgrade_with_backup(&conn, &path, None)
        .unwrap()
        .expect("應該要有升級前的備份");
    assert_eq!(
        backup,
        backups(&path).join("TheraNotes.before-upgrade-v8.tndb")
    );
    assert_eq!(get_db_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);
    assert_eq!(content_hash(&conn), before);
    assert_eq!(upgrade::pending_upgrade(&conn).unwrap(), None);

    // 備份是升級前的樣子：版本 8、同一組密碼、內容相同
    let old = tndb::open(&backup, &password).unwrap();
    assert_eq!(get_db_version(&old).unwrap(), 8);
    assert_eq!(content_hash(&old), before);
    // 資料庫旁邊不留下任何檔案
    assert_eq!(files_in(dir.path()), ["TheraNotes.tndb", "備份"]);
    assert_eq!(
        files_in(&backups(&path)),
        ["TheraNotes.before-upgrade-v8.tndb"]
    );

    // 已是最新版時不再備份，也不改動既有的備份
    let backup_bytes = std::fs::read(&backup).unwrap();
    assert_eq!(upgrade_with_backup(&conn, &path, None).unwrap(), None);
    assert_eq!(std::fs::read(&backup).unwrap(), backup_bytes);
}

#[test]
fn a_failed_upgrade_leaves_the_database_as_it_was_and_keeps_the_backup() {
    let dir = tempfile::tempdir().unwrap();
    let (path, password) = v8_tndb(dir.path());
    let conn = tndb::open(&path, &password).unwrap();
    let before = content_hash(&conn);

    let failure = upgrade_with_backup(&conn, &path, Some(CURRENT_SCHEMA_VERSION)).unwrap_err();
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

    // 之後再試一次可以成功。內容沒有變，沿用上次的備份，不多占一份空間
    assert_eq!(
        upgrade_with_backup(&conn, &path, None).unwrap(),
        Some(backup)
    );
    assert_eq!(get_db_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);
    assert_eq!(content_hash(&conn), before);
    assert_eq!(files_in(&backups(&path)).len(), 1);
}

#[test]
fn an_earlier_backup_with_the_same_name_is_never_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let (path, password) = v8_tndb(dir.path());
    let folder = backups(&path);
    std::fs::create_dir(&folder).unwrap();
    let earlier = folder.join("TheraNotes.before-upgrade-v8.tndb");
    std::fs::write(&earlier, "另一個資料庫升級前的資料").unwrap();

    let conn = tndb::open(&path, &password).unwrap();
    let backup = upgrade_with_backup(&conn, &path, None).unwrap().unwrap();

    assert_eq!(backup, folder.join("TheraNotes.before-upgrade-v8-2.tndb"));
    assert_eq!(
        std::fs::read_to_string(&earlier).unwrap(),
        "另一個資料庫升級前的資料"
    );
}

#[test]
fn the_backup_goes_to_the_next_folder_when_the_first_cannot_be_used() {
    let dir = tempfile::tempdir().unwrap();
    let (path, password) = v8_tndb(dir.path());
    let conn = tndb::open(&path, &password).unwrap();
    let folders = || vec![dir.path().join("不存在"), dir.path().to_path_buf()];

    let backup = upgrade::migrate_with_backup(&conn, &path, Some(&folders), None).unwrap();

    assert_eq!(
        backup,
        Some(dir.path().join("TheraNotes.before-upgrade-v8.tndb"))
    );
    assert!(!dir.path().join("不存在").exists());
}

#[test]
fn nothing_is_upgraded_when_the_backup_cannot_be_made() {
    let dir = tempfile::tempdir().unwrap();
    let (path, password) = v8_tndb(dir.path());
    let conn = tndb::open(&path, &password).unwrap();
    let before = content_hash(&conn);

    // 備份的資料夾建立不了
    let folders = || vec![dir.path().join("不存在")];
    let failure = upgrade::migrate_with_backup(&conn, &path, Some(&folders), None).unwrap_err();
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
        upgrade::migrate_with_backup(&conn, &path, None, None).unwrap(),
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
    assert_eq!(upgrade_with_backup(&conn, &path, None).unwrap(), None);
    assert_eq!(get_db_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);
    assert_eq!(files_in(dir.path()), ["TheraNotes.tndb"]);
}

#[test]
fn a_database_from_a_newer_version_is_refused_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let (path, password) = v8_tndb(dir.path());
    let conn = tndb::open(&path, &password).unwrap();
    upgrade::migrate_with_backup(&conn, &path, None, None).unwrap();
    conn.pragma_update(None, "user_version", CURRENT_SCHEMA_VERSION + 1)
        .unwrap();
    let before = content_hash(&conn);

    let failure = upgrade_with_backup(&conn, &path, None).unwrap_err();
    assert!(
        matches!(failure, UpgradeFailure::NewerThanApp),
        "{failure:?}"
    );
    assert!(failure.to_string().contains("更新至最新版本"));
    assert_eq!(get_db_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION + 1);
    assert_eq!(content_hash(&conn), before);
    assert_eq!(files_in(dir.path()), ["TheraNotes.tndb"]);
}

/// 在暫存資料夾準備一份 v1.6.x 的 .db
fn v1_db(dir: &Path) -> (PathBuf, String) {
    let original = dir.join("TheraNotes.db");
    std::fs::copy(fixture("encrypted_v8.db"), &original).unwrap();
    (original, fixture_password())
}

/// 以舊版的方式開啟 .db，把所有個案的備註改成 `remarks`
fn write_in_old_version(original: &Path, password: &str, remarks: &str) {
    let old = Connection::open(original).unwrap();
    old.pragma_update(None, "key", password).unwrap();
    old.execute("UPDATE cases SET remarks = ?1", [remarks])
        .unwrap();
}

fn cases_without(conn: &Connection, remarks: &str) -> i64 {
    conn.query_row(
        "SELECT COUNT(*) FROM cases WHERE remarks IS NOT ?1",
        [remarks],
        |row| row.get(0),
    )
    .unwrap()
}

#[test]
fn a_db_from_1_x_is_upgraded_completely_before_it_gets_its_name() {
    let dir = tempfile::tempdir().unwrap();
    let (original, password) = v1_db(dir.path());
    let original_bytes = std::fs::read(&original).unwrap();
    let old = Connection::open(&original).unwrap();
    old.pragma_update(None, "key", &password).unwrap();
    let before = content_hash(&old);
    drop(old);

    // 改名之前：升級已全部完成，但開啟程式時使用的仍是原本的 .db
    let staged = upgrade::staging_path(&original);
    upgrade::build_staged(&original, &staged, &password, None).unwrap();
    assert_eq!(
        files_in(dir.path()),
        ["TheraNotes.db", "TheraNotes.upgrading.tndb"]
    );
    assert_eq!(convert::locate(dir.path()), original);
    let conn = tndb::open_existing(&staged, &password).unwrap();
    assert_eq!(get_db_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);
    drop(conn);

    let path = upgrade::upgrade_legacy(&original, &password, None).unwrap();
    assert_eq!(path, dir.path().join("TheraNotes.tndb"));
    assert_eq!(files_in(dir.path()), ["TheraNotes.db", "TheraNotes.tndb"]);
    assert_eq!(std::fs::read(&original).unwrap(), original_bytes);
    assert_eq!(convert::locate(dir.path()), path);
    let conn = tndb::open(&path, &password).unwrap();
    assert_eq!(get_db_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);
    assert_eq!(content_hash(&conn), before);
    // 升級後仍是同一個資料庫，1.x 的備份才會一起算在保留份數內
    assert!(convert::database_id(&path).is_some());
    assert_eq!(convert::database_id(&path), convert::database_id(&original));
}

#[test]
fn a_failed_upgrade_from_db_leaves_only_the_original_file() {
    let dir = tempfile::tempdir().unwrap();
    let (original, password) = v1_db(dir.path());
    let original_bytes = std::fs::read(&original).unwrap();

    let failure =
        upgrade::upgrade_legacy(&original, &password, Some(CURRENT_SCHEMA_VERSION)).unwrap_err();
    assert_eq!(failure.code(), upgrade::UPGRADE_FAILED);
    assert_eq!(failure.kept(), Some(original.as_path()));
    assert!(failure.detail().is_some());
    assert_eq!(files_in(dir.path()), ["TheraNotes.db"]);
    assert_eq!(std::fs::read(&original).unwrap(), original_bytes);

    // 回到舊版改了資料，再升級時要包含這些變動
    write_in_old_version(&original, &password, "失敗後於舊版新增");
    let path = upgrade::upgrade_legacy(&original, &password, None).unwrap();
    let conn = tndb::open(&path, &password).unwrap();
    assert_eq!(cases_without(&conn, "失敗後於舊版新增"), 0);
}

#[test]
fn files_left_by_an_interrupted_upgrade_are_never_used() {
    let dir = tempfile::tempdir().unwrap();
    let (original, password) = v1_db(dir.path());
    // 升級到一半被強制關閉：留下轉換過、還沒升級的檔案與日誌檔
    let staged = upgrade::staging_path(&original);
    convert::convert_legacy(&original, &staged, &password).unwrap();
    for sidecar in convert::sidecars(&staged) {
        std::fs::write(sidecar, b"leftover from an interrupted upgrade").unwrap();
    }
    assert_eq!(convert::locate(dir.path()), original);

    write_in_old_version(&original, &password, "中斷後於舊版新增");
    let path = upgrade::upgrade_legacy(&original, &password, None).unwrap();
    assert_eq!(files_in(dir.path()), ["TheraNotes.db", "TheraNotes.tndb"]);
    let conn = tndb::open(&path, &password).unwrap();
    assert_eq!(get_db_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);
    assert_eq!(cases_without(&conn, "中斷後於舊版新增"), 0);
}

#[test]
fn a_journal_without_its_database_is_removed_before_the_new_file_takes_the_name() {
    let dir = tempfile::tempdir().unwrap();
    let (original, password) = v1_db(dir.path());
    // 以前的 .tndb 已被刪除，只留下日誌檔
    let sidecars = convert::sidecars(&original.with_extension("tndb"));
    for sidecar in &sidecars {
        std::fs::write(sidecar, b"leftover").unwrap();
    }
    let path = upgrade::upgrade_legacy(&original, &password, None).unwrap();
    assert!(sidecars.iter().all(|sidecar| !sidecar.exists()));
    let conn = tndb::open_existing(&path, &password).unwrap();
    assert_eq!(get_db_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);
}

#[test]
fn unfinished_files_are_recognised_and_missing_files_are_not_created() {
    let dir = tempfile::tempdir().unwrap();
    let (original, password) = v1_db(dir.path());
    assert!(upgrade::is_staging_file(&upgrade::staging_path(&original)));
    assert!(!upgrade::is_staging_file(&original));
    assert!(!upgrade::is_staging_file(&original.with_extension("tndb")));

    let missing = dir.path().join("missing.tndb");
    assert!(tndb::open_existing(&missing, &password).is_err());
    assert!(!missing.exists());
}

#[test]
fn a_leftover_that_cannot_be_removed_stops_the_upgrade() {
    let dir = tempfile::tempdir().unwrap();
    let (original, password) = v1_db(dir.path());
    // 以資料夾模擬移除不了的檔案
    std::fs::create_dir(upgrade::staging_path(&original)).unwrap();

    let failure = upgrade::upgrade_legacy(&original, &password, None).unwrap_err();
    assert_eq!(failure.code(), upgrade::UPGRADE_FAILED);
    assert_eq!(failure.kept(), Some(original.as_path()));
    assert_eq!(convert::locate(dir.path()), original);
}

#[test]
fn an_upgraded_database_is_not_overwritten_by_the_old_one() {
    let dir = tempfile::tempdir().unwrap();
    let (original, password) = v1_db(dir.path());
    let path = upgrade::upgrade_legacy(&original, &password, None).unwrap();
    let conn = tndb::open(&path, &password).unwrap();
    conn.execute("UPDATE cases SET remarks = '升級後的變動'", [])
        .unwrap();
    drop(conn);

    // 舊檔還在；再次升級不可以拿舊檔蓋掉已經在用的新檔
    assert_eq!(
        upgrade::upgrade_legacy(&original, &password, None).unwrap(),
        path
    );
    let conn = tndb::open(&path, &password).unwrap();
    assert_eq!(cases_without(&conn, "升級後的變動"), 0);
}

#[test]
fn a_wrong_password_stops_before_anything_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let (original, password) = v1_db(dir.path());
    let wrong: String = password.chars().rev().collect();
    let failure = upgrade::upgrade_legacy(&original, &wrong, None).unwrap_err();
    assert_eq!(failure.code(), upgrade::WRONG_PASSWORD);
    assert_eq!(files_in(dir.path()), ["TheraNotes.db"]);
}

#[test]
fn failures_have_a_code_for_the_interface() {
    use std::io::{Error, ErrorKind};
    use theranotes_lib::migrations::MigrationError;

    let full = UpgradeFailure::Backup(Error::from(ErrorKind::StorageFull));
    assert_eq!(full.code(), upgrade::UPGRADE_DISK_FULL);
    assert_eq!(full.kept(), None);
    let denied = UpgradeFailure::Backup(Error::from(ErrorKind::PermissionDenied));
    assert_eq!(denied.code(), upgrade::UPGRADE_FAILED);
    let migration_full = UpgradeFailure::Migration {
        error: MigrationError::DatabaseError(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL),
            None,
        )),
        backup: None,
    };
    assert_eq!(migration_full.code(), upgrade::UPGRADE_DISK_FULL);
    assert_eq!(UpgradeFailure::NewerThanApp.code(), upgrade::NEWER_THAN_APP);
    assert_eq!(UpgradeFailure::NewerThanApp.detail(), None);
}
