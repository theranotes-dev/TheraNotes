//! 從檔案總管或 Finder 開啟 `.tndb`：哪些檔案可以直接使用、哪些要先說明。

use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use theranotes_lib::open_file::{check, from_args, is_same, Refusal};
use theranotes_lib::tndb;
use theranotes_lib::tndb::convert;

fn random_password() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).unwrap();
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn database(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    let conn = tndb::open(&path, &random_password()).unwrap();
    conn.execute_batch("CREATE TABLE cases (id INTEGER); INSERT INTO cases VALUES (1);")
        .unwrap();
    path
}

/// 測試的檔案本來就在暫存資料夾裡，所以另外指定一個不相干的位置
fn elsewhere(dir: &TempDir) -> PathBuf {
    let path = dir.path().join("system-temp");
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn the_file_is_found_in_the_arguments() {
    let cwd = Path::new("/home/someone");
    assert_eq!(from_args(["theranotes"], cwd), None);
    assert_eq!(from_args(["TheraNotes.tndb"], cwd), None);
    assert_eq!(
        from_args(["theranotes", "--flag", "諮商 紀錄.TNDB"], cwd),
        Some(cwd.join("諮商 紀錄.TNDB"))
    );
    assert_eq!(
        from_args(["theranotes", "/data/a.tndb", "/data/b.tndb"], cwd),
        Some(PathBuf::from("/data/a.tndb"))
    );
    // 舊版的 .db 是很多程式共用的副檔名，不接受
    assert_eq!(from_args(["theranotes", "/data/TheraNotes.db"], cwd), None);
}

#[test]
fn a_database_can_be_opened_and_is_left_unchanged() {
    let dir = TempDir::new().unwrap();
    let temp = elsewhere(&dir);
    let path = database(dir.path(), "我的資料庫.tndb");
    let before = fs::read(&path).unwrap();
    assert_eq!(check(&path, &temp), Ok(()));
    assert_eq!(fs::read(&path).unwrap(), before);
    // 測試能不能寫入用的檔案沒有留下
    let mut names: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, ["system-temp", "我的資料庫.tndb"]);
}

#[test]
fn other_files_are_refused() {
    let dir = TempDir::new().unwrap();
    let temp = elsewhere(&dir);
    let missing = dir.path().join("不在.tndb");
    assert_eq!(check(&missing, &temp), Err(Refusal::NotFound));

    let text = dir.path().join("文字.tndb");
    fs::write(&text, "不是資料庫".repeat(2000)).unwrap();
    assert_eq!(check(&text, &temp), Err(Refusal::NotADatabase));
    let empty = dir.path().join("空的.tndb");
    fs::write(&empty, "").unwrap();
    assert_eq!(check(&empty, &temp), Err(Refusal::NotADatabase));
    let folder = dir.path().join("資料夾.tndb");
    fs::create_dir(&folder).unwrap();
    assert_eq!(check(&folder, &temp), Err(Refusal::NotADatabase));

    let good = database(dir.path(), "TheraNotes.tndb");
    let renamed = dir.path().join("TheraNotes.db");
    fs::copy(&good, &renamed).unwrap();
    assert_eq!(check(&renamed, &temp), Err(Refusal::NotADatabase));
    let staged = dir.path().join("TheraNotes.upgrading.tndb");
    fs::copy(&good, &staged).unwrap();
    assert_eq!(check(&staged, &temp), Err(Refusal::UnfinishedUpgrade));
}

#[test]
fn backups_are_recognised_even_when_copied() {
    let dir = TempDir::new().unwrap();
    let temp = elsewhere(&dir);
    let good = database(dir.path(), "TheraNotes.tndb");
    for name in [
        "TheraNotes_backup_20261222_093000.tndb",
        "TheraNotes_backup_20261222_093000 (1).tndb",
        "theranotes_before_restore_20261222_093000.tndb",
        "TheraNotes.before-upgrade-v20.tndb",
    ] {
        let copy = dir.path().join(name);
        fs::copy(&good, &copy).unwrap();
        assert_eq!(check(&copy, &temp), Err(Refusal::Backup), "{name}");
    }
}

#[test]
fn files_that_will_be_cleared_by_the_system_are_refused() {
    let dir = TempDir::new().unwrap();
    let temp = elsewhere(&dir);
    // 直接從壓縮檔開啟時，系統會解到暫存資料夾
    let unzipped = temp.join("Temp1_資料.zip");
    let mail = dir.path().join("INetCache").join("Content.Outlook");
    for folder in [&unzipped, &mail] {
        fs::create_dir_all(folder).unwrap();
        let path = database(folder, "TheraNotes.tndb");
        assert_eq!(check(&path, &temp), Err(Refusal::Temporary));
    }
}

#[test]
fn a_read_only_file_is_refused() {
    let dir = TempDir::new().unwrap();
    let temp = elsewhere(&dir);
    let path = database(dir.path(), "TheraNotes.tndb");
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions).unwrap();
    // 以系統管理員身分執行測試時不受唯讀限制，沒有東西可以驗證
    if fs::OpenOptions::new().write(true).open(&path).is_ok() {
        return;
    }
    assert_eq!(check(&path, &temp), Err(Refusal::NotWritable));
}

#[test]
fn the_same_file_is_recognised_by_another_path() {
    let dir = TempDir::new().unwrap();
    let path = database(dir.path(), "TheraNotes.tndb");
    fs::create_dir(dir.path().join("子資料夾")).unwrap();
    let detour = dir
        .path()
        .join("子資料夾")
        .join("..")
        .join("TheraNotes.tndb");
    assert!(is_same(&path, &detour));
    assert!(!is_same(&path, &dir.path().join("不在.tndb")));
}

#[test]
fn a_chosen_name_is_kept_even_while_the_file_is_away() {
    let dir = TempDir::new().unwrap();
    let named = dir.path().join("工作用.tndb");
    assert_eq!(convert::locate_named(dir.path(), "工作用.tndb"), named);
    // 舊版的檔案升級後，改用旁邊的 .tndb
    let legacy = dir.path().join("工作用.db");
    assert_eq!(convert::locate_named(dir.path(), "工作用.db"), legacy);
    fs::write(&named, "").unwrap();
    assert_eq!(convert::locate_named(dir.path(), "工作用.db"), named);
}

#[test]
fn a_chosen_folder_that_is_away_is_never_replaced_by_the_default_one() {
    let dir = TempDir::new().unwrap();
    let default_dir = dir.path().join("預設");
    let usb = dir.path().join("外接硬碟");
    fs::create_dir(&default_dir).unwrap();
    // 1.x 搬移資料庫時，舊的一份會留在預設的資料夾
    fs::write(default_dir.join("TheraNotes.db"), "舊資料").unwrap();
    let usb_name = usb.to_str();

    // 1.x 的設定只有資料夾，沒有檔名
    let saved = convert::saved_path(usb_name, None, &default_dir);
    assert!(saved.starts_with(&usb) && !saved.exists());
    let saved = convert::saved_path(usb_name, Some("工作用.tndb"), &default_dir);
    assert_eq!(saved, usb.join("工作用.tndb"));

    // 接回來之後用那裡的檔案
    fs::create_dir(&usb).unwrap();
    fs::write(usb.join("TheraNotes.db"), "目前的資料").unwrap();
    assert_eq!(
        convert::saved_path(usb_name, None, &default_dir),
        usb.join("TheraNotes.db")
    );
    // 沒有選過資料夾時用預設的位置
    assert_eq!(
        convert::saved_path(None, None, &default_dir),
        default_dir.join("TheraNotes.db")
    );
}

#[test]
fn an_upgraded_file_that_is_away_is_not_replaced_by_the_old_db() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("工作用.db"), "升級前的資料").unwrap();
    // 登入後記的是升級後的檔名，.tndb 不在時要說明找不到，不可再用舊的 .db
    let saved = convert::saved_path(dir.path().to_str(), Some("工作用.tndb"), dir.path());
    assert_eq!(saved, dir.path().join("工作用.tndb"));
}

#[test]
fn a_database_keeps_its_id_in_copies_and_after_a_password_change() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("TheraNotes.tndb");
    let password = random_password();
    let conn = tndb::open(&path, &password).unwrap();
    conn.execute_batch("CREATE TABLE cases (id INTEGER); INSERT INTO cases VALUES (1);")
        .unwrap();
    let id = convert::database_id(&path).unwrap();
    assert_eq!(id.len(), 32);
    conn.pragma_update(None, "rekey", random_password())
        .unwrap();
    conn.execute_batch("VACUUM").unwrap();
    drop(conn);
    assert_eq!(convert::database_id(&path), Some(id.clone()));

    let as_db = dir.path().join("匯出.db");
    convert::tndb_to_db(&path, &as_db).unwrap();
    assert_eq!(convert::database_id(&as_db), Some(id.clone()));

    // 另一個資料庫不同；讀不到或沒有加密的檔案沒有識別碼
    let other = database(dir.path(), "另一個.tndb");
    assert_ne!(convert::database_id(&other), Some(id));
    assert_eq!(convert::database_id(&dir.path().join("不存在.tndb")), None);
    let plain = dir.path().join("沒有加密.db");
    fs::write(
        &plain,
        [b"SQLite format 3\0".as_slice(), &[0; 100]].concat(),
    )
    .unwrap();
    assert_eq!(convert::database_id(&plain), None);
}

#[test]
fn the_top_of_a_drive_keeps_its_separator() {
    assert_eq!(convert::folder_path("E:"), "E:\\");
    assert_eq!(convert::folder_path(" e: "), "e:\\");
    for unchanged in ["E:\\", "E:\\資料", "/data", "", "資料:"] {
        assert_eq!(convert::folder_path(unchanged), unchanged);
    }
}
