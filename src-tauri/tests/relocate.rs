//! 變更資料庫位置時的複製（#75）

use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use theranotes_lib::migrations::run_migrations;
use theranotes_lib::relocate;
use theranotes_lib::tndb::{self, convert};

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

fn database(dir: &Path) -> std::path::PathBuf {
    let path = dir.join(convert::FILE_NAME);
    let conn = tndb::open(&path, &PASSWORD).unwrap();
    run_migrations(&conn).unwrap();
    path
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    names
}

#[test]
fn copies_the_database_and_its_settings() {
    let dir = tempfile::tempdir().unwrap();
    let (old, new) = (dir.path().join("舊"), dir.path().join("新"));
    fs::create_dir_all(old.join("system")).unwrap();
    fs::create_dir_all(new.join("system")).unwrap();
    let database = database(&old);
    fs::write(old.join("system/backup_settings.json"), "舊的").unwrap();
    fs::write(old.join("system/fields.json"), "舊的").unwrap();
    // 新位置已經有的設定檔不覆蓋
    fs::write(new.join("system/fields.json"), "新的").unwrap();

    let copy = relocate::copy_to(&database, &new).unwrap();

    assert_eq!(copy, new.join(convert::FILE_NAME));
    assert_eq!(fs::read(&copy).unwrap(), fs::read(&database).unwrap());
    assert_eq!(
        fs::read_to_string(new.join("system/backup_settings.json")).unwrap(),
        "舊的"
    );
    assert_eq!(
        fs::read_to_string(new.join("system/fields.json")).unwrap(),
        "新的"
    );
    tndb::open(&copy, &PASSWORD).unwrap();
}

#[test]
fn a_failed_copy_leaves_no_database_behind() {
    let dir = tempfile::tempdir().unwrap();
    let (old, new) = (dir.path().join("舊"), dir.path().join("新"));
    fs::create_dir_all(old.join("system")).unwrap();
    fs::create_dir_all(&new).unwrap();
    let database = database(&old);
    // system 被同名的檔案佔住，設定檔複製不過去
    fs::write(new.join("system"), "").unwrap();

    assert!(relocate::copy_to(&database, &new).is_err());

    assert_eq!(names(&new), ["system"]);
    assert!(database.exists());
}

#[test]
fn never_replaces_a_database_that_is_already_there() {
    let dir = tempfile::tempdir().unwrap();
    let (old, new) = (dir.path().join("舊"), dir.path().join("新"));
    fs::create_dir_all(&old).unwrap();
    fs::create_dir_all(&new).unwrap();
    let database = database(&old);
    fs::write(new.join(convert::FILE_NAME), "原有的資料庫").unwrap();

    assert!(relocate::copy_to(&database, &new).is_err());

    assert_eq!(
        fs::read_to_string(new.join(convert::FILE_NAME)).unwrap(),
        "原有的資料庫"
    );
}
