//! 備份檔的命名、列出、依份數清理與建立（#62）

use std::fs;
use std::path::Path;

use chrono::{NaiveDate, NaiveDateTime};
use theranotes_lib::backups::{self, BackupFile, Summary};

fn at(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(y, mo, d)
        .unwrap()
        .and_hms_opt(h, mi, s)
        .unwrap()
}

fn write(dir: &Path, name: &str, bytes: usize) {
    fs::write(dir.join(name), vec![7u8; bytes]).unwrap();
}

fn names(list: &[BackupFile]) -> Vec<String> {
    list.iter()
        .map(|b| b.path.file_name().unwrap().to_str().unwrap().to_owned())
        .collect()
}

#[test]
fn parse_name_accepts_current_and_legacy_names() {
    assert_eq!(
        backups::parse_name("TheraNotes_backup_20261221_093015.tndb"),
        Some((at(2026, 12, 21, 9, 30, 15), 1))
    );
    // v1.6.x 的備份
    assert_eq!(
        backups::parse_name("TheraNotes_backup_20250102_030405.db"),
        Some((at(2025, 1, 2, 3, 4, 5), 1))
    );
    // 同一秒內的第二份以後
    assert_eq!(
        backups::parse_name("TheraNotes_backup_20261221_093015_3.tndb"),
        Some((at(2026, 12, 21, 9, 30, 15), 3))
    );
}

#[test]
fn parse_name_rejects_other_files() {
    for name in [
        "TheraNotes.tndb",
        "TheraNotes_backup_.tndb",
        "TheraNotes_backup_20261221.tndb",
        "TheraNotes_backup_20261321_093015.tndb", // 13 月
        "TheraNotes_backup_20261221_093015.tndb.tmp",
        "TheraNotes_backup_20261221_093015.txt",
        "TheraNotes_backup_20261221_093015_.tndb",
        "TheraNotes_backup_20261221_093015_1.tndb", // 序號從 2 起
        "TheraNotes_backup_20261221_093015_x.tndb",
        "TheraNotes_backup_20261221_093015-2.tndb",
        "TheraNotes_backup_2026１221_093015.tndb", // 全形數字
        "notes_TheraNotes_backup_20261221_093015.tndb",
    ] {
        assert_eq!(backups::parse_name(name), None, "{name}");
    }
}

#[test]
fn list_is_newest_first_and_skips_other_files() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    write(dir, "TheraNotes_backup_20261201_080000.db", 10);
    write(dir, "TheraNotes_backup_20261220_080000.tndb", 20);
    write(dir, "TheraNotes_backup_20261220_080000_2.tndb", 30);
    write(dir, "TheraNotes_backup_20261210_080000.tndb", 40);
    write(dir, "說明.txt", 50);
    write(dir, "TheraNotes_backup_20261230_080000.tndb.tmp", 60);
    fs::create_dir(dir.join("TheraNotes_backup_20261231_080000.tndb")).unwrap();

    let list = backups::list(dir).unwrap();
    assert_eq!(
        names(&list),
        [
            "TheraNotes_backup_20261220_080000_2.tndb",
            "TheraNotes_backup_20261220_080000.tndb",
            "TheraNotes_backup_20261210_080000.tndb",
            "TheraNotes_backup_20261201_080000.db",
        ]
    );
    assert_eq!(list[0].size, 30);
    assert_eq!(list[0].sequence, 2);

    assert_eq!(
        backups::summary(dir).unwrap(),
        Summary {
            count: 4,
            total_bytes: 100
        }
    );
}

#[test]
fn missing_folder_is_empty() {
    let tmp = tempfile::tempdir().unwrap();
    let missing = tmp.path().join("backups");
    assert!(backups::list(&missing).unwrap().is_empty());
    assert_eq!(backups::summary(&missing).unwrap(), Summary::default());
    assert!(backups::prune(&missing, 3).unwrap().is_empty());
}

#[test]
fn prune_keeps_newest_copies_only() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    for day in 1..=10 {
        write(
            dir,
            &format!("TheraNotes_backup_202612{day:02}_120000.tndb"),
            1,
        );
    }
    write(dir, "TheraNotes_backup_20261101_120000.db", 1);
    write(dir, "其他檔案.tndb", 1);

    let removed = backups::prune(dir, 7).unwrap();
    assert_eq!(removed.len(), 4);
    let kept = names(&backups::list(dir).unwrap());
    assert_eq!(kept.len(), 7);
    assert_eq!(kept[0], "TheraNotes_backup_20261210_120000.tndb");
    assert_eq!(kept[6], "TheraNotes_backup_20261204_120000.tndb");
    // 不是備份檔的檔案不受影響
    assert!(dir.join("其他檔案.tndb").exists());

    // 份數已在範圍內時不刪
    assert!(backups::prune(dir, 7).unwrap().is_empty());
}

#[test]
fn prune_never_removes_every_copy() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    write(dir, "TheraNotes_backup_20261220_080000.tndb", 1);
    write(dir, "TheraNotes_backup_20261221_080000.tndb", 1);

    backups::prune(dir, 0).unwrap();
    assert_eq!(
        names(&backups::list(dir).unwrap()),
        ["TheraNotes_backup_20261221_080000.tndb"]
    );
}

#[test]
fn keep_count_is_clamped() {
    assert_eq!(backups::clamp_keep_count(0), backups::MIN_KEEP_COUNT);
    assert_eq!(backups::clamp_keep_count(7), 7);
    assert_eq!(backups::clamp_keep_count(10_000), backups::MAX_KEEP_COUNT);
}

#[test]
fn create_copies_database_and_adds_suffix_within_same_second() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("TheraNotes.tndb");
    let content: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
    fs::write(&db, &content).unwrap();
    let backups_dir = tmp.path().join("選的資料夾").join(backups::SUBDIR);
    let now = at(2026, 12, 21, 11, 30, 0);

    let first = backups::create(&db, &backups_dir, now).unwrap();
    let second = backups::create(&db, &backups_dir, now).unwrap();
    let third = backups::create(&db, &backups_dir, now).unwrap();

    assert_eq!(
        first.file_name().unwrap(),
        "TheraNotes_backup_20261221_113000.tndb"
    );
    assert_eq!(
        second.file_name().unwrap(),
        "TheraNotes_backup_20261221_113000_2.tndb"
    );
    assert_eq!(
        third.file_name().unwrap(),
        "TheraNotes_backup_20261221_113000_3.tndb"
    );
    for path in [&first, &second, &third] {
        assert_eq!(fs::read(path).unwrap(), content);
    }
    // 不留暫存檔
    assert_eq!(fs::read_dir(&backups_dir).unwrap().count(), 3);
    // 同一秒的三份依序號排，最後建的在最前
    assert_eq!(backups::list(&backups_dir).unwrap()[0].path, third);
}

#[test]
fn create_keeps_legacy_extension_for_unconverted_database() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("TheraNotes.db");
    fs::write(&db, b"legacy database bytes").unwrap();
    let backups_dir = tmp.path().join(backups::SUBDIR);

    let path = backups::create(&db, &backups_dir, at(2026, 1, 2, 3, 4, 5)).unwrap();
    assert_eq!(
        path.file_name().unwrap(),
        "TheraNotes_backup_20260102_030405.db"
    );
    assert_eq!(fs::read(path).unwrap(), b"legacy database bytes");
}

#[test]
fn create_fails_cleanly_when_database_is_missing() {
    let tmp = tempfile::tempdir().unwrap();
    let backups_dir = tmp.path().join(backups::SUBDIR);
    let result = backups::create(
        &tmp.path().join("不存在.tndb"),
        &backups_dir,
        at(2026, 12, 21, 0, 0, 0),
    );
    assert!(result.is_err());
    assert!(backups::list(&backups_dir).unwrap().is_empty());
    // 失敗時也沒有殘留的暫存檔
    let leftovers = fs::read_dir(&backups_dir)
        .map(|entries| entries.count())
        .unwrap_or(0);
    assert_eq!(leftovers, 0);
}
