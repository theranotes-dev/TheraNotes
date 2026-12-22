//! 自動備份的設定檔與時機判斷（#75）

use std::fs;

use chrono::{DateTime, FixedOffset};
use theranotes_lib::backup_settings::{
    apply_choices, claim_records, load, mark_copy, update, BackupChoices, BackupFailure,
    BackupSettings, FILE_NAME,
};

fn time(text: &str) -> DateTime<FixedOffset> {
    DateTime::parse_from_rfc3339(text).unwrap()
}

fn settings(frequency: &str, last: Option<&str>) -> BackupSettings {
    BackupSettings {
        enabled: true,
        backup_dir: Some("/backups".into()),
        frequency: frequency.into(),
        last_backup_time: last.map(String::from),
        ..BackupSettings::default()
    }
}

fn choices(frequency: &str, keep_count: u32) -> BackupChoices {
    BackupChoices {
        enabled: true,
        backup_dir: Some("/backups".into()),
        frequency: frequency.into(),
        keep_count,
    }
}

#[test]
fn reads_settings_written_by_1_6() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join(FILE_NAME),
        r#"{"enabled":true,"backup_dir":"E:\\Backup","frequency":"daily","keep_days":30,
            "last_backup_time":"2026-12-20T08:02:00+08:00"}"#,
    )
    .unwrap();
    let loaded = load(dir.path(), None);
    assert!(loaded.enabled);
    assert_eq!(loaded.backup_dir.as_deref(), Some("E:\\Backup"));
    assert_eq!(loaded.frequency, "daily");
    assert_eq!(loaded.keep_count, 7);
    assert_eq!(loaded.last_manual_backup_time, None);
    assert_eq!(loaded.last_failure, None);
}

#[test]
fn missing_or_broken_file_means_not_enabled() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(load(dir.path(), None), BackupSettings::default());
    fs::write(dir.path().join(FILE_NAME), "{\"enabled\":").unwrap();
    assert!(!load(dir.path(), None).enabled);
}

#[test]
fn choices_do_not_touch_the_records() {
    let dir = tempfile::tempdir().unwrap();
    update(dir.path(), None, |s| {
        s.backup_dir = Some("/backups".into());
        s.last_backup_time = Some("2026-12-20T08:02:00+08:00".into());
        s.last_manual_backup_time = Some("2026-12-21T08:02:00+08:00".into());
        s.last_failure = Some(BackupFailure {
            at: "2026-12-22T08:02:00+08:00".into(),
            detail: "磁碟已滿".into(),
        });
    })
    .unwrap();

    let saved = apply_choices(dir.path(), None, choices("on_exit", 500)).unwrap();
    assert_eq!(saved, load(dir.path(), None));
    assert_eq!(saved.keep_count, 100);
    assert_eq!(
        saved.last_backup_time.as_deref(),
        Some("2026-12-20T08:02:00+08:00")
    );
    assert_eq!(
        saved.last_manual_backup_time.as_deref(),
        Some("2026-12-21T08:02:00+08:00")
    );
    assert!(saved.last_failure.is_some());

    // 換資料夾或停用後，先前的失敗不再相關
    let moved = BackupChoices {
        backup_dir: Some("/other".into()),
        ..choices("on_exit", 7)
    };
    assert_eq!(
        apply_choices(dir.path(), None, moved).unwrap().last_failure,
        None
    );
    // 不留暫存檔
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn unknown_frequency_is_not_saved() {
    let dir = tempfile::tempdir().unwrap();
    apply_choices(dir.path(), None, choices("daily", 7)).unwrap();
    assert!(apply_choices(dir.path(), None, choices("hourly", 7)).is_err());
    assert_eq!(load(dir.path(), None).frequency, "daily");
}

#[test]
fn never_due_when_turned_off() {
    for frequency in ["on_startup", "on_exit", "daily", "weekly"] {
        let mut s = settings(frequency, None);
        s.enabled = false;
        assert!(!s.due_on_startup(time("2026-12-22T09:00:00+08:00")));
        assert!(!s.due_on_exit());
    }
}

#[test]
fn first_backup_runs_whatever_the_frequency() {
    let now = time("2026-12-22T09:00:00+08:00");
    for last in [None, Some("看不懂的時間")] {
        for frequency in ["on_startup", "on_exit", "daily", "weekly"] {
            assert!(settings(frequency, last).due_on_startup(now), "{frequency}");
        }
    }
}

#[test]
fn daily_and_weekly_count_by_date() {
    let now = time("2026-12-22T08:00:00+08:00");
    let cases = [
        // 昨天傍晚備份過，不到 24 小時，仍是新的一天
        ("daily", "2026-12-21T18:00:00+08:00", true),
        ("daily", "2026-12-22T00:10:00+08:00", false),
        // 以本地日期計算：UTC 的 21 日 23:00 是台北的 22 日 07:00
        ("daily", "2026-12-21T23:00:00Z", false),
        ("weekly", "2026-12-16T09:00:00+08:00", false),
        ("weekly", "2026-12-15T09:00:00+08:00", true),
        // 時鐘曾經不準，上次的時間在未來
        ("daily", "2030-01-01T09:00:00+08:00", true),
        ("weekly", "2030-01-01T09:00:00+08:00", true),
        ("on_startup", "2026-12-22T07:59:00+08:00", true),
        ("on_exit", "2026-12-01T09:00:00+08:00", false),
    ];
    for (frequency, last, due) in cases {
        assert_eq!(
            settings(frequency, Some(last)).due_on_startup(now),
            due,
            "{frequency} {last}"
        );
    }
}

#[test]
fn only_on_exit_backs_up_when_closing() {
    assert!(settings("on_exit", None).due_on_exit());
    for frequency in ["on_startup", "daily", "weekly"] {
        assert!(!settings(frequency, None).due_on_exit());
    }
}

#[test]
fn folder_falls_back_to_the_database_folder() {
    let mut s = settings("daily", None);
    let database = std::path::Path::new("/data");
    assert_eq!(s.folder_or(database), std::path::Path::new("/backups"));
    s.backup_dir = Some("  ".into());
    assert_eq!(s.folder_or(database), database);
    s.backup_dir = None;
    assert_eq!(s.folder_or(database), database);
}

#[test]
fn databases_in_one_folder_keep_their_own_records() {
    let dir = tempfile::tempdir().unwrap();
    let morning = "2026-12-22T08:00:00+08:00";
    // 2.0 以前的設定檔只有一份紀錄，屬於原本的資料庫
    fs::write(
        dir.path().join(FILE_NAME),
        serde_json::to_string(&settings("daily", Some(morning))).unwrap(),
    )
    .unwrap();
    assert_eq!(
        load(dir.path(), Some("a")).last_backup_time.as_deref(),
        Some(morning)
    );

    // 改用另一個資料庫：選擇相同，但還沒有備份過，所以現在就該備份
    claim_records(dir.path(), "a").unwrap();
    let other = load(dir.path(), Some("b"));
    assert!(other.enabled);
    assert_eq!(other.last_backup_time, None);
    assert!(other.due_on_startup(time("2026-12-22T09:00:00+08:00")));

    // 各自記錄，不互相影響；回傳給畫面的內容不含其他資料庫的紀錄
    let saved = update(dir.path(), Some("b"), |s| {
        s.last_failure = Some(BackupFailure {
            at: "2026-12-22T09:00:00+08:00".into(),
            detail: "磁碟已滿".into(),
        });
    })
    .unwrap();
    assert!(saved.databases.is_empty());
    let first = load(dir.path(), Some("a"));
    assert_eq!(first.last_backup_time.as_deref(), Some(morning));
    assert_eq!(first.last_failure, None);
    assert!(load(dir.path(), Some("b")).last_failure.is_some());

    // 改設定時兩者的紀錄都還在
    apply_choices(dir.path(), Some("b"), choices("weekly", 3)).unwrap();
    let first = load(dir.path(), Some("a"));
    assert_eq!(first.frequency, "weekly");
    assert_eq!(first.last_backup_time.as_deref(), Some(morning));
    assert!(load(dir.path(), Some("b")).last_failure.is_some());

    // 已經分開記之後不再認領
    claim_records(dir.path(), "c").unwrap();
    assert_eq!(load(dir.path(), Some("c")).last_backup_time, None);
}

#[test]
fn claiming_records_does_not_create_a_settings_file() {
    let dir = tempfile::tempdir().unwrap();
    claim_records(dir.path(), "a").unwrap();
    assert!(!dir.path().join(FILE_NAME).exists());
}

#[test]
fn a_copy_of_a_database_does_not_prune_the_backups_of_the_original() {
    let dir = tempfile::tempdir().unwrap();
    let original = dir.path().join("TheraNotes.tndb");
    fs::write(&original, "原本的資料庫").unwrap();

    // 沒有設定檔時自動備份本來就沒有開，不建立
    mark_copy(dir.path(), "a", &original).unwrap();
    assert!(!dir.path().join(FILE_NAME).exists());

    update(dir.path(), Some("a"), |s| {
        s.enabled = true;
        s.last_backup_time = Some("2026-12-22T08:00:00+08:00".into());
    })
    .unwrap();
    assert!(load(dir.path(), Some("a")).may_prune());

    // 開啟了複本：現在就該備份，但原本的檔案還在時不清理
    mark_copy(dir.path(), "a", &original).unwrap();
    let copy = load(dir.path(), Some("a"));
    assert!(copy.due_on_startup(time("2026-12-22T09:00:00+08:00")));
    assert!(!copy.may_prune());
    // 備份之後仍然記得，其他資料庫不受影響
    update(dir.path(), Some("a"), |s| {
        s.last_backup_time = Some("2026-12-22T09:00:00+08:00".into())
    })
    .unwrap();
    assert!(!load(dir.path(), Some("a")).may_prune());
    assert!(load(dir.path(), Some("b")).may_prune());

    // 原本的檔案刪除後恢復清理；所在的硬碟沒接時無法確定，不清理
    fs::remove_file(&original).unwrap();
    assert!(load(dir.path(), Some("a")).may_prune());
    let away = dir.path().join("外接硬碟").join("TheraNotes.tndb");
    mark_copy(dir.path(), "a", &away).unwrap();
    assert!(!load(dir.path(), Some("a")).may_prune());
}
