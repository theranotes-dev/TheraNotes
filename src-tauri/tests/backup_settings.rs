//! 自動備份的選擇與時機判斷（#75）

use chrono::{DateTime, FixedOffset};
use theranotes_lib::backup_settings::{
    BackupChoices, BackupFailure, BackupSettings, UnknownFrequency,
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
fn choices_do_not_touch_the_records() {
    let mut s = settings("weekly", Some("2026-12-20T08:02:00+08:00"));
    s.last_manual_backup_time = Some("2026-12-21T08:02:00+08:00".into());
    s.last_failure = Some(BackupFailure {
        at: "2026-12-22T08:02:00+08:00".into(),
        detail: "磁碟已滿".into(),
    });
    let before = s.clone();

    s.apply(choices("on_exit", 500)).unwrap();
    assert_eq!(
        s,
        BackupSettings {
            frequency: "on_exit".into(),
            keep_count: 100,
            // 使用者在這台電腦決定過了
            chosen: true,
            ..before
        }
    );

    // 換資料夾或停用後，先前的失敗不再相關
    s.apply(BackupChoices {
        backup_dir: None,
        ..choices("on_exit", 7)
    })
    .unwrap();
    assert_eq!(s.last_failure, None);
}

#[test]
fn an_unknown_frequency_changes_nothing() {
    let mut s = settings("daily", None);
    let before = s.clone();
    assert_eq!(
        s.apply(choices("hourly", 3)),
        Err(UnknownFrequency("hourly".into()))
    );
    assert_eq!(s, before);
}

#[test]
fn a_blank_folder_means_the_default_place() {
    let mut s = settings("daily", None);
    assert_eq!(s.chosen_folder(), Some(std::path::Path::new("/backups")));
    for blank in [None, Some("  ".to_owned())] {
        s.backup_dir = blank;
        assert_eq!(s.chosen_folder(), None);
    }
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
