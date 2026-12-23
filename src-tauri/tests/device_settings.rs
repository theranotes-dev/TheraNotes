//! 每個資料庫的備份設定存在程式資料夾，以及舊的 system 資料夾如何移轉（beta.3）

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde_json::{json, Value};
use theranotes_lib::backup_settings::{BackupFailure, BackupSettings};
use theranotes_lib::backups::own_folder;
use theranotes_lib::device_settings::{Database, DeviceSettings, FILE_NAME};
use theranotes_lib::legacy_settings::settle;
use theranotes_lib::{migrations, preferences};

const MORNING: &str = "2026-12-22T08:00:00+08:00";

struct Setup {
    dir: tempfile::TempDir,
    device: DeviceSettings,
    conn: Connection,
}

impl Setup {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("資料")).unwrap();
        let conn = Connection::open_in_memory().unwrap();
        migrations::run_migrations(&conn).unwrap();
        Self {
            device: DeviceSettings::new(dir.path().join("程式")),
            dir,
            conn,
        }
    }

    fn folder(&self) -> PathBuf {
        self.dir.path().join("資料")
    }

    /// 內容開頭不同的假資料庫，識別碼就不同
    fn database(&self, name: &str, id: u8) -> Database {
        let path = self.folder().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, [id; 64]).unwrap();
        Database::at(&path)
    }

    fn legacy(&self, name: &str, content: &Value) {
        let system = self.folder().join("system");
        fs::create_dir_all(&system).unwrap();
        fs::write(system.join(name), content.to_string()).unwrap();
    }

    fn settle(&self, database: &Database) {
        let older = self.dir.path().join("程式/field_visibility.json");
        settle(&self.device, &self.conn, database, &older).unwrap();
    }

    fn names(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(self.folder())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        names.sort();
        names
    }
}

fn legacy_backup(last: Option<&str>) -> Value {
    json!({
        "enabled": true, "backup_dir": "E:\\Backup", "frequency": "daily",
        "keep_days": 30, "last_backup_time": last,
    })
}

fn enable(settings: &mut BackupSettings) {
    settings.enabled = true;
    settings.frequency = "daily".into();
    settings.last_backup_time = Some(MORNING.into());
}

#[test]
fn nothing_is_written_beside_the_database() {
    let s = Setup::new();
    let a = s.database("王.tndb", 1);
    s.settle(&a);
    assert_eq!(s.device.backup(&a), BackupSettings::default());
    assert!(!s.dir.path().join("程式").join(FILE_NAME).exists());

    s.device.update_backup(&a, enable).unwrap();
    assert!(s.device.backup(&a).enabled);
    assert_eq!(s.names(), ["王.tndb"]);
}

#[test]
fn each_database_has_its_own_choices_and_records() {
    let s = Setup::new();
    let (a, b) = (s.database("a.tndb", 1), s.database("b.tndb", 2));
    s.device.update_backup(&a, enable).unwrap();
    assert!(!s.device.backup(&b).enabled);

    // 改用另一個資料庫：選擇相同，但還沒有備份過
    s.device.switched(&a, &b).unwrap();
    let other = s.device.backup(&b);
    assert!(other.enabled);
    assert_eq!(other.last_backup_time, None);

    // 之後各自設定，切換回來也不受影響
    s.device
        .update_backup(&b, |settings| {
            settings.frequency = "weekly".into();
            settings.last_failure = Some(BackupFailure {
                at: MORNING.into(),
                detail: "磁碟已滿".into(),
            });
        })
        .unwrap();
    s.device.switched(&b, &a).unwrap();
    let first = s.device.backup(&a);
    assert_eq!(first.frequency, "daily");
    assert_eq!(first.last_backup_time.as_deref(), Some(MORNING));
    assert_eq!(first.last_failure, None);
}

#[test]
fn a_database_moved_or_renamed_keeps_its_settings() {
    let s = Setup::new();
    let a = s.database("a.tndb", 1);
    s.device.update_backup(&a, enable).unwrap();
    fs::rename(&a.path, s.folder().join("改名.tndb")).unwrap();
    let moved = Database::at(&s.folder().join("改名.tndb"));
    s.device.switched(&a, &moved).unwrap();

    let settings = s.device.backup(&moved);
    assert_eq!(settings.last_backup_time.as_deref(), Some(MORNING));
    assert_eq!(settings.copy_of, None);
    assert!(settings.may_prune());
}

#[test]
fn a_copy_is_backed_up_at_once_and_does_not_prune_the_backups_of_the_original() {
    let s = Setup::new();
    let a = s.database("a.tndb", 1);
    s.device.update_backup(&a, enable).unwrap();
    let copy = s.database("舊的/a.tndb", 1);
    s.device.switched(&a, &copy).unwrap();

    let settings = s.device.backup(&copy);
    assert!(settings.enabled);
    assert_eq!(settings.last_backup_time, None);
    assert!(!settings.may_prune());
    // 備份之後仍然記得；原本的那一個不受影響
    s.device
        .update_backup(&copy, |settings| {
            settings.last_backup_time = Some(MORNING.into());
        })
        .unwrap();
    assert!(!s.device.backup(&copy).may_prune());
    assert!(s.device.backup(&a).may_prune());

    // 原本的檔案刪除後恢復清理
    fs::remove_file(&a.path).unwrap();
    assert!(s.device.backup(&copy).may_prune());
}

#[test]
fn a_database_moved_by_the_program_keeps_its_records() {
    let s = Setup::new();
    let a = s.database("a.tndb", 1);
    s.device.update_backup(&a, enable).unwrap();
    let new = s.database("新的位置/a.tndb", 1);
    s.device.moved(&a, &new.path).unwrap();

    let settings = s.device.backup(&new);
    assert_eq!(settings.last_backup_time.as_deref(), Some(MORNING));
    assert!(settings.may_prune());
    // 原位置的檔案之後又被開啟時，就是複本
    s.device.switched(&new, &a).unwrap();
    assert!(!s.device.backup(&a).may_prune());
}

#[test]
fn restoring_another_database_keeps_the_choices() {
    let s = Setup::new();
    let a = s.database("a.tndb", 1);
    s.device.update_backup(&a, enable).unwrap();
    // 還原後同一個位置是另一個資料庫
    let restored = s.database("a.tndb", 2);
    let settings = s.device.backup(&restored);
    assert!(settings.enabled);
    assert_eq!(settings.last_backup_time, None);
    assert_eq!(settings.copy_of, None);
}

#[test]
fn a_missing_file_is_still_recognised_by_its_place() {
    let s = Setup::new();
    let a = s.database("a.tndb", 1);
    s.device.update_backup(&a, enable).unwrap();
    fs::remove_file(&a.path).unwrap();
    assert_eq!(s.device.known_id(&a.path), a.id);
    assert!(s.device.backup(&Database::at(&a.path)).enabled);
}

#[test]
fn old_settings_are_moved_and_the_folder_removed() {
    let s = Setup::new();
    let a = s.database("a.tndb", 1);
    let fields = json!({"show_phone": true});
    s.legacy("backup_settings.json", &legacy_backup(Some(MORNING)));
    s.legacy("field_visibility.json", &fields);
    s.legacy("ui_state.json", &json!({"view_mode": "list"}));
    // 登入前就讀得到
    assert!(s.device.backup(&a).enabled);

    s.settle(&a);

    assert_eq!(s.names(), ["a.tndb"]);
    let settings = s.device.backup(&a);
    assert_eq!(settings.backup_dir.as_deref(), Some("E:\\Backup"));
    assert_eq!(settings.frequency, "daily");
    assert_eq!(settings.keep_count, 7);
    assert_eq!(settings.last_backup_time.as_deref(), Some(MORNING));
    assert_eq!(preferences::load_form_fields(&s.conn), Some(fields.clone()));

    // 之後改的設定不會被舊的蓋回去
    let changed = json!({"show_phone": false});
    preferences::save_form_fields(&s.conn, &changed).unwrap();
    s.settle(&a);
    assert_eq!(preferences::load_form_fields(&s.conn), Some(changed));

    // 還原成還沒有這項設定的舊備份時，再用一次移轉前的設定
    s.conn.execute("DELETE FROM app_meta", []).unwrap();
    s.settle(&a);
    assert_eq!(preferences::load_form_fields(&s.conn), Some(fields));
}

#[test]
fn the_folder_of_the_database_becomes_the_default_place() {
    let s = Setup::new();
    let a = s.database("a.tndb", 1);
    let mut old = legacy_backup(None);
    old["backup_dir"] = json!(s.folder().to_string_lossy());
    s.legacy("backup_settings.json", &old);
    s.settle(&a);
    let settings = s.device.backup(&a);
    assert!(settings.enabled);
    assert_eq!(settings.backup_dir, None);
}

#[test]
fn databases_that_shared_the_old_settings_all_get_them() {
    let s = Setup::new();
    let (a, b) = (s.database("a.tndb", 1), s.database("b.tndb", 2));
    let fields = json!({"show_phone": true});
    let mut old = legacy_backup(None);
    old["databases"] = json!({"02".repeat(16): {"last_backup_time": MORNING}});
    s.legacy("backup_settings.json", &old);
    s.legacy("field_visibility.json", &fields);

    s.settle(&a);

    assert_eq!(s.names(), ["a.tndb", "b.tndb"]);
    assert_eq!(s.device.backup(&a).last_backup_time, None);
    let other = s.device.backup(&b);
    assert!(other.enabled);
    assert_eq!(other.last_backup_time.as_deref(), Some(MORNING));

    // 第二個資料庫登入時，表單欄位設定也還在
    s.conn.execute("DELETE FROM app_meta", []).unwrap();
    s.settle(&b);
    assert_eq!(preferences::load_form_fields(&s.conn), Some(fields));
}

#[test]
fn unclear_records_mean_a_backup_is_due() {
    let s = Setup::new();
    let (a, b) = (s.database("a.tndb", 1), s.database("b.tndb", 2));
    // 只有一份紀錄，分不出是哪一個資料庫的
    s.legacy("backup_settings.json", &legacy_backup(Some(MORNING)));
    s.settle(&a);
    for database in [&a, &b] {
        let settings = s.device.backup(database);
        assert!(settings.enabled);
        assert_eq!(settings.last_backup_time, None);
    }
}

#[test]
fn old_settings_stay_while_an_older_version_may_still_use_them() {
    let s = Setup::new();
    let a = s.database("TheraNotes.tndb", 1);
    let old_db = s.database("TheraNotes.db", 1);
    s.legacy("backup_settings.json", &legacy_backup(Some(MORNING)));

    s.settle(&a);
    assert_eq!(s.names(), ["TheraNotes.db", "TheraNotes.tndb", "system"]);
    let settings = s.device.backup(&a);
    assert!(settings.enabled);
    assert!(settings.may_prune());

    fs::remove_file(old_db.path).unwrap();
    s.settle(&a);
    assert_eq!(s.names(), ["TheraNotes.tndb"]);
}

#[test]
fn files_the_program_did_not_make_are_left_alone() {
    let s = Setup::new();
    let a = s.database("a.tndb", 1);
    s.legacy("ui_state.json", &json!({}));
    s.legacy("我的筆記.txt", &json!("不是程式建立的"));
    fs::create_dir(s.folder().join("backups")).unwrap();
    s.settle(&a);
    assert_eq!(s.names(), ["a.tndb", "backups", "system"]);
    let left: Vec<_> = fs::read_dir(s.folder().join("system"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(left, ["我的筆記.txt"]);
}

#[test]
fn nothing_is_removed_when_the_settings_cannot_be_kept() {
    let s = Setup::new();
    let a = s.database("a.tndb", 1);
    s.legacy("backup_settings.json", &legacy_backup(Some(MORNING)));
    s.legacy("field_visibility.json", &json!({"show_phone": true}));
    // 程式資料夾的位置被一個檔案占住，寫不進去
    fs::write(s.dir.path().join("程式"), "").unwrap();
    assert!(settle(&s.device, &s.conn, &a, Path::new("")).is_err());

    // 資料庫寫不進去
    let s = Setup::new();
    let a = s.database("a.tndb", 1);
    s.legacy("field_visibility.json", &json!({"show_phone": true}));
    s.conn.execute("DROP TABLE app_meta", []).unwrap();
    assert!(settle(&s.device, &s.conn, &a, Path::new("")).is_err());
    assert_eq!(s.names(), ["a.tndb", "system"]);
}

#[test]
fn settings_from_before_1_6_are_found() {
    let s = Setup::new();
    let a = s.database("a.tndb", 1);
    fs::write(
        s.folder().join("backup_settings.json"),
        legacy_backup(None).to_string(),
    )
    .unwrap();
    fs::create_dir(s.dir.path().join("程式")).unwrap();
    fs::write(
        s.dir.path().join("程式/field_visibility.json"),
        r#"{"show_phone":true}"#,
    )
    .unwrap();
    s.settle(&a);
    assert!(s.device.backup(&a).enabled);
    assert_eq!(
        preferences::load_form_fields(&s.conn),
        Some(json!({"show_phone": true}))
    );
}

#[test]
fn backups_of_each_database_have_their_own_folder() {
    let s = Setup::new();
    let root = s.dir.path().join("備份");
    let (a, b) = (s.database("王.tndb", 1), s.database("林.tndb", 2));
    let folder = own_folder(&root, &a);
    assert_eq!(folder, root.join("王-01010101"));
    assert_eq!(own_folder(&root, &b), root.join("林-02020202"));

    // 改名之後仍用原本的資料夾
    fs::create_dir_all(&folder).unwrap();
    let renamed = s.database("改名.tndb", 1);
    assert_eq!(own_folder(&root, &renamed), folder);

    // 檔案不在、認不出是哪一個時，回傳上一層讓使用者自己找
    let missing = Database::at(&s.folder().join("不存在.tndb"));
    assert_eq!(own_folder(&root, &missing), root);
}
