//! 自動備份的設定檔與時機判斷（#75）

use std::fs;

use chrono::{DateTime, FixedOffset};
use theranotes_lib::backup_settings::{
    apply_choices, load, update, BackupChoices, BackupFailure, BackupSettings, FILE_NAME,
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
    let loaded = load(dir.path());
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
    assert_eq!(load(dir.path()), BackupSettings::default());
    fs::write(dir.path().join(FILE_NAME), "{\"enabled\":").unwrap();
    assert!(!load(dir.path()).enabled);
}

#[test]
fn choices_do_not_touch_the_records() {
    let dir = tempfile::tempdir().unwrap();
    update(dir.path(), |s| {
        s.backup_dir = Some("/backups".into());
        s.last_backup_time = Some("2026-12-20T08:02:00+08:00".into());
        s.last_manual_backup_time = Some("2026-12-21T08:02:00+08:00".into());
        s.last_failure = Some(BackupFailure {
            at: "2026-12-22T08:02:00+08:00".into(),
            detail: "磁碟已滿".into(),
        });
    })
    .unwrap();

    let saved = apply_choices(dir.path(), choices("on_exit", 500)).unwrap();
    assert_eq!(saved, load(dir.path()));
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
    assert_eq!(apply_choices(dir.path(), moved).unwrap().last_failure, None);
    // 不留暫存檔
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn unknown_frequency_is_not_saved() {
    let dir = tempfile::tempdir().unwrap();
    apply_choices(dir.path(), choices("daily", 7)).unwrap();
    assert!(apply_choices(dir.path(), choices("hourly", 7)).is_err());
    assert_eq!(load(dir.path()).frequency, "daily");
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
