//! 每個資料庫的備份設定存在程式資料夾，以及舊的 system 資料夾如何移轉（beta.3）

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde_json::{json, Value};
use theranotes_lib::backup_settings::{
    BackupChoices, BackupFailure, BackupSchedule, BackupSettings,
};
use theranotes_lib::backups::own_folder;
use theranotes_lib::device_settings::{Database, DeviceSettings, DAMAGED_FILE_NAME, FILE_NAME};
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

    fn backup(&self, database: &Database) -> BackupSettings {
        self.device.backup(database).unwrap()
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
    assert_eq!(s.backup(&a), BackupSettings::default());
    assert!(!s.dir.path().join("程式").join(FILE_NAME).exists());

    s.device.update_backup(&a, enable).unwrap();
    assert!(s.backup(&a).enabled);
    assert_eq!(s.names(), ["王.tndb"]);
}

#[test]
fn each_database_has_its_own_choices_and_records() {
    let s = Setup::new();
    let (a, b) = (s.database("a.tndb", 1), s.database("b.tndb", 2));
    s.device.update_backup(&a, enable).unwrap();
    assert!(!s.backup(&b).enabled);

    // 改用另一個資料庫：選擇相同，但還沒有備份過
    s.device.switched(&a, &b).unwrap();
    let other = s.backup(&b);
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
    let first = s.backup(&a);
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

    let settings = s.backup(&moved);
    assert_eq!(settings.last_backup_time.as_deref(), Some(MORNING));
    assert_eq!(settings.copy_of, None);
    assert!(!s.device.has_copy(&moved).unwrap());
}

#[test]
fn a_copy_and_the_original_do_not_prune_the_backups_of_each_other() {
    let s = Setup::new();
    let a = s.database("a.tndb", 1);
    s.device.update_backup(&a, enable).unwrap();
    let copy = s.database("舊的/a.tndb", 1);
    s.device.switched(&a, &copy).unwrap();

    let settings = s.backup(&copy);
    assert!(settings.enabled);
    assert_eq!(settings.last_backup_time, None);
    // 兩邊都知道有另一個檔案，備份之後仍然記得
    s.device
        .update_backup(&copy, |settings| {
            settings.last_backup_time = Some(MORNING.into());
        })
        .unwrap();
    assert!(s.device.has_copy(&copy).unwrap());
    assert!(s.device.has_copy(&a).unwrap());

    // 所在的資料夾不見了（例如外接硬碟沒接）：無法確定，仍視為有複本
    fs::rename(s.folder().join("舊的"), s.folder().join("沒接")).unwrap();
    assert!(s.device.has_copy(&a).unwrap());
    fs::rename(s.folder().join("沒接"), s.folder().join("舊的")).unwrap();

    // 複本刪除後恢復清理
    fs::remove_file(&copy.path).unwrap();
    assert!(!s.device.has_copy(&a).unwrap());
}

/// 原檔在外接硬碟，沒接的時候第一次開啟複本
#[test]
fn a_copy_opened_while_the_original_is_away_is_not_taken_for_a_moved_file() {
    let s = Setup::new();
    let a = s.database("外接/a.tndb", 1);
    let made = PathBuf::from("外接的備份.tndb");
    s.device
        .update_backup(&a, |settings| {
            enable(settings);
            settings.add_created(made.clone());
        })
        .unwrap();
    let copy = s.database("a.tndb", 1);
    fs::rename(s.folder().join("外接"), s.folder().join("沒接")).unwrap();

    // 選擇沿用，但不知道原檔的備份是自己的
    s.device
        .update_backup(&copy, |settings| {
            settings.last_backup_time = Some(MORNING.into());
        })
        .unwrap();
    let settings = s.backup(&copy);
    assert!(settings.enabled);
    assert!(settings.created.is_empty());
    assert!(s.device.has_copy(&copy).unwrap());

    // 接回來之後，原檔仍記得自己的設定與備份
    fs::rename(s.folder().join("沒接"), s.folder().join("外接")).unwrap();
    assert_eq!(s.backup(&a).created, [made]);
    assert!(s.device.has_copy(&a).unwrap());
}

#[test]
fn a_database_upgraded_from_1_x_is_not_a_copy_of_the_old_file() {
    let s = Setup::new();
    let old = s.database("a.db", 1);
    s.device.update_backup(&old, enable).unwrap();
    // 升級後原檔留在旁邊
    let new = s.database("a.tndb", 1);
    s.device.switched(&old, &new).unwrap();

    let settings = s.backup(&new);
    assert_eq!(settings.last_backup_time.as_deref(), Some(MORNING));
    assert_eq!(settings.copy_of, None);
    assert!(!s.device.has_copy(&new).unwrap());
    // 檔名不同的就是複本
    let other = s.database("b.tndb", 1);
    s.device.switched(&new, &other).unwrap();
    assert!(s.device.has_copy(&other).unwrap());
}

#[test]
fn settings_that_cannot_be_read_are_not_overwritten() {
    let s = Setup::new();
    let a = s.database("a.tndb", 1);
    let folder = s.dir.path().join("程式");
    // 讀不到：不當成沒有設定，也不寫入
    fs::create_dir_all(folder.join(FILE_NAME)).unwrap();
    assert!(s.device.backup(&a).is_err());
    assert!(s.device.update_backup(&a, enable).is_err());
    assert!(s.device.has_copy(&a).is_err());
    assert!(s.device.switched(&a, &s.database("b.tndb", 2)).is_err());
    assert_eq!(s.device.known_id(&a.path), None);
    fs::remove_dir(folder.join(FILE_NAME)).unwrap();

    // 內容讀不懂：留一份再重新開始
    fs::write(folder.join(FILE_NAME), "{\"databases\": [").unwrap();
    assert_eq!(s.backup(&a), BackupSettings::default());
    s.device.update_backup(&a, enable).unwrap();
    assert!(s.backup(&a).enabled);
    let kept = fs::read_to_string(folder.join(DAMAGED_FILE_NAME)).unwrap();
    assert_eq!(kept, "{\"databases\": [");
}

fn choose(enabled: bool) -> BackupChoices {
    BackupChoices {
        enabled,
        backup_dir: None,
        frequency: "daily".into(),
        keep_count: 5,
    }
}

#[test]
fn a_computer_that_has_not_decided_is_told_apart_from_one_that_declined() {
    let s = Setup::new();
    let (a, b) = (s.database("a.tndb", 1), s.database("b.tndb", 2));
    // 換了電腦：沒有任何設定
    assert!(s.backup(&a).undecided());

    // 決定不在這台電腦備份
    let decline = |settings: &mut BackupSettings| settings.apply(choose(false)).unwrap();
    s.device.update_backup(&a, decline).unwrap();
    assert!(!s.backup(&a).undecided());
    // 決定只適用於那一個資料庫
    s.device.switched(&a, &b).unwrap();
    assert!(s.backup(&b).undecided());

    // 啟用後記得頻率與份數
    let saved = s
        .device
        .update_backup(&b, |settings| settings.apply(choose(true)).unwrap())
        .unwrap();
    assert!(!saved.undecided());
    let schedule = saved.schedule().unwrap();
    assert_eq!(
        (schedule.frequency.as_str(), schedule.keep_count),
        ("daily", 5)
    );
}

#[test]
fn the_database_remembers_that_automatic_backups_are_on() {
    let s = Setup::new();
    assert_eq!(preferences::load_backup_schedule(&s.conn), None);
    let schedule = BackupSchedule {
        frequency: "daily".into(),
        keep_count: 5,
    };
    preferences::save_backup_schedule(&s.conn, Some(&schedule)).unwrap();
    assert_eq!(
        preferences::load_backup_schedule(&s.conn),
        Some(schedule.clone())
    );
    preferences::save_backup_schedule(&s.conn, None).unwrap();
    assert_eq!(preferences::load_backup_schedule(&s.conn), None);

    // 較新的版本寫入、這一版不認得的頻率，視為沒有
    let unknown = BackupSchedule {
        frequency: "hourly".into(),
        ..schedule
    };
    preferences::save_backup_schedule(&s.conn, Some(&unknown)).unwrap();
    assert_eq!(preferences::load_backup_schedule(&s.conn), None);
}

#[test]
fn only_the_latest_created_backups_are_remembered() {
    let mut settings = BackupSettings::default();
    for number in 0..250 {
        settings.add_created(PathBuf::from(format!("{number}.tndb")));
    }
    assert_eq!(settings.created.len(), 200);
    assert_eq!(settings.created[0], Path::new("50.tndb"));
    assert!(settings.without_records().created.is_empty());
}

#[test]
fn a_database_moved_by_the_program_keeps_its_records() {
    let s = Setup::new();
    let a = s.database("a.tndb", 1);
    s.device.update_backup(&a, enable).unwrap();
    let new = s.database("新的位置/a.tndb", 1);
    s.device.moved(&a, &new.path).unwrap();

    let settings = s.backup(&new);
    assert_eq!(settings.last_backup_time.as_deref(), Some(MORNING));
    assert!(!s.device.has_copy(&new).unwrap());
    // 原位置的檔案之後又被開啟時，就是複本
    s.device.switched(&new, &a).unwrap();
    assert!(s.device.has_copy(&a).unwrap());
}

#[test]
fn restoring_another_database_keeps_the_choices() {
    let s = Setup::new();
    let a = s.database("a.tndb", 1);
    s.device.update_backup(&a, enable).unwrap();
    // 還原後同一個位置是另一個資料庫
    let restored = s.database("a.tndb", 2);
    let settings = s.backup(&restored);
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
    assert!(s.backup(&Database::at(&a.path)).enabled);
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
    assert!(s.backup(&a).enabled);

    s.settle(&a);

    assert_eq!(s.names(), ["a.tndb"]);
    let settings = s.backup(&a);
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
    let settings = s.backup(&a);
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
    assert_eq!(s.backup(&a).last_backup_time, None);
    let other = s.backup(&b);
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
        let settings = s.backup(database);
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
    let settings = s.backup(&a);
    assert!(settings.enabled);
    assert!(!s.device.has_copy(&a).unwrap());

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
    assert!(s.backup(&a).enabled);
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
