//! 密碼與還原碼的日期紀錄、還原碼檔案預設位置的測試。

use std::path::PathBuf;

use rusqlite::Connection;
use theranotes_lib::security::{
    default_code_dir, is_text_file_path, record, record_today, recorded, today,
    PASSWORD_CHANGED_KEY, RECOVERY_ISSUED_KEY,
};

fn meta_db() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    theranotes_lib::migrations::run_migrations(&conn).unwrap();
    conn
}

#[test]
fn dates_are_empty_until_recorded() {
    let conn = meta_db();
    assert_eq!(recorded(&conn, PASSWORD_CHANGED_KEY), None);
    assert_eq!(recorded(&conn, RECOVERY_ISSUED_KEY), None);
}

#[test]
fn recording_overwrites_the_previous_date() {
    let conn = meta_db();
    record(&conn, RECOVERY_ISSUED_KEY, "2026-09-02").unwrap();
    assert_eq!(
        recorded(&conn, RECOVERY_ISSUED_KEY).as_deref(),
        Some("2026-09-02")
    );
    record_today(&conn, RECOVERY_ISSUED_KEY).unwrap();
    assert_eq!(recorded(&conn, RECOVERY_ISSUED_KEY), Some(today()));
    // 另一個鍵不受影響
    assert_eq!(recorded(&conn, PASSWORD_CHANGED_KEY), None);
}

#[test]
fn missing_table_reads_as_no_record() {
    // 尚未升級的資料庫沒有 app_meta：讀取不報錯，當作沒有紀錄
    let conn = Connection::open_in_memory().unwrap();
    assert_eq!(recorded(&conn, PASSWORD_CHANGED_KEY), None);
    assert!(record_today(&conn, PASSWORD_CHANGED_KEY).is_err());
}

#[test]
fn default_code_dir_avoids_the_database_folder() {
    let root = tempfile::tempdir().unwrap();
    let documents = root.path().join("Documents");
    let desktop = root.path().join("Desktop");
    std::fs::create_dir_all(documents.join("TheraNotes")).unwrap();
    std::fs::create_dir_all(&desktop).unwrap();
    let candidates = [documents.clone(), desktop.clone()];

    // 資料庫在別處：用文件資料夾
    let elsewhere = root.path().join("data");
    std::fs::create_dir_all(&elsewhere).unwrap();
    assert_eq!(
        default_code_dir(&elsewhere, &candidates),
        Some(documents.clone())
    );

    // 資料庫就在文件資料夾：改用桌面
    assert_eq!(
        default_code_dir(&documents, &candidates),
        Some(desktop.clone())
    );

    // 資料庫在文件資料夾底下的子資料夾：文件資料夾本身不是資料庫資料夾，可以用
    assert_eq!(
        default_code_dir(&documents.join("TheraNotes"), &candidates),
        Some(documents.clone())
    );

    // 資料庫資料夾包住所有候選位置：不給預設
    assert_eq!(default_code_dir(root.path(), &candidates), None);

    // 不存在的候選位置會跳過
    let missing: PathBuf = root.path().join("nope");
    assert_eq!(
        default_code_dir(&elsewhere, &[missing, desktop.clone()]),
        Some(desktop)
    );
}

#[test]
fn only_text_files_are_accepted() {
    assert!(is_text_file_path(&PathBuf::from(
        "/tmp/TheraNotes-還原碼.txt"
    )));
    assert!(is_text_file_path(&PathBuf::from("C:\\x\\code.TXT")));
    assert!(!is_text_file_path(&PathBuf::from("/tmp/code")));
    assert!(!is_text_file_path(&PathBuf::from("/tmp/run.sh")));
}
