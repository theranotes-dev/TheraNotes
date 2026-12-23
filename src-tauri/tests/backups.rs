//! 備份檔的命名、列出、依份數清理與建立（#62）

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use chrono::{NaiveDate, NaiveDateTime};
use theranotes_lib::backups::{self, BackupFile, Summary};
use theranotes_lib::tndb::{self, header::Header};

fn at(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(y, mo, d)
        .unwrap()
        .and_hms_opt(h, mi, s)
        .unwrap()
}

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
    assert!(backups::prune(&missing, 3, Path::new(""), None)
        .unwrap()
        .is_empty());
}

/// 內容只有識別碼的假備份：`database` 相同的視為同一個資料庫
fn write_backup(dir: &Path, name: &str, database: u8) -> PathBuf {
    let path = dir.join(name);
    let mut content = Vec::new();
    if name.ends_with(".tndb") {
        content.extend(Header::new().to_bytes());
    }
    content.extend([database; 64]);
    fs::write(&path, content).unwrap();
    path
}

#[test]
fn prune_keeps_newest_copies_only() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    for day in 1..=10 {
        write_backup(
            dir,
            &format!("TheraNotes_backup_202612{day:02}_120000.tndb"),
            1,
        );
    }
    write_backup(dir, "TheraNotes_backup_20261101_120000.db", 1);
    write_backup(dir, "其他檔案.tndb", 1);
    let newest = dir.join("TheraNotes_backup_20261210_120000.tndb");

    let removed = backups::prune(dir, 7, &newest, None).unwrap();
    assert_eq!(removed.len(), 4);
    let kept = names(&backups::list(dir).unwrap());
    assert_eq!(kept.len(), 7);
    assert_eq!(kept[0], "TheraNotes_backup_20261210_120000.tndb");
    assert_eq!(kept[6], "TheraNotes_backup_20261204_120000.tndb");
    // 不是備份檔的檔案不受影響
    assert!(dir.join("其他檔案.tndb").exists());

    // 份數已在範圍內時不刪
    assert!(backups::prune(dir, 7, &newest, None).unwrap().is_empty());
}

#[test]
fn prune_leaves_backups_of_other_databases() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let other = write_backup(dir, "TheraNotes_backup_20261201_120000.tndb", 2);
    write_backup(dir, "TheraNotes_backup_20261202_120000.tndb", 1);
    write_backup(dir, "TheraNotes_backup_20261203_120000.db", 1);
    let newest = write_backup(dir, "TheraNotes_backup_20261204_120000.tndb", 1);
    // 損毀到分辨不出是哪個資料庫的，也不刪
    write(dir, "TheraNotes_backup_20261130_120000.tndb", 3);

    let removed = backups::prune(dir, 1, &newest, None).unwrap();
    assert_eq!(removed.len(), 2);
    assert!(other.exists());
    assert_eq!(
        names(&backups::list(dir).unwrap()),
        [
            "TheraNotes_backup_20261204_120000.tndb",
            "TheraNotes_backup_20261201_120000.tndb",
            "TheraNotes_backup_20261130_120000.tndb",
        ]
    );

    // 剛完成的那一份讀不到時什麼都不刪
    let missing = dir.join("TheraNotes_backup_20261205_120000.tndb");
    assert!(backups::prune(dir, 1, &missing, None).unwrap().is_empty());
}

#[test]
fn prune_never_removes_every_copy() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    write_backup(dir, "TheraNotes_backup_20261220_080000.tndb", 1);
    let newest = write_backup(dir, "TheraNotes_backup_20261221_080000.tndb", 1);

    backups::prune(dir, 0, &newest, None).unwrap();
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
    let chosen = tmp.path().join("選的資料夾");
    fs::create_dir(&chosen).unwrap();
    let backups_dir = chosen.join(backups::SUBDIR);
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

/// 外接磁碟沒接時，不在本機另建一個同名的資料夾
#[test]
fn create_fails_when_the_chosen_folder_is_missing() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("TheraNotes.tndb");
    fs::write(&db, b"data").unwrap();
    let chosen = tmp.path().join("沒接上的磁碟");
    let backups_dir = chosen.join(backups::SUBDIR);
    let now = at(2026, 12, 21, 11, 30, 0);
    for error in [
        backups::create(&db, &backups_dir, now).unwrap_err(),
        backups::create_before_restore(&db, &backups_dir, now).unwrap_err(),
    ] {
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    }
    assert!(!chosen.exists());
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

#[test]
fn create_removes_leftovers_of_interrupted_backups() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("TheraNotes.tndb");
    fs::write(&db, b"database bytes").unwrap();
    let dir = tmp.path().join(backups::SUBDIR);
    fs::create_dir(&dir).unwrap();
    let two_hours_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
    let touch = |name: &str, old: bool| {
        let file = fs::File::create(dir.join(name)).unwrap();
        if old {
            file.set_modified(two_hours_ago).unwrap();
        }
    };
    touch("TheraNotes_backup_20261220_080200.tndb.tmp", true);
    touch("TheraNotes_backup_20261222_080200.tndb.tmp", false); // 可能還在寫
    touch("別的檔案.tmp", true);
    touch("TheraNotes_backup_20261219_080200.tndb", true); // 正常的備份

    backups::create(&db, &dir, at(2026, 12, 22, 9, 0, 0)).unwrap();

    let mut left: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    left.sort();
    assert_eq!(
        left,
        [
            "TheraNotes_backup_20261219_080200.tndb",
            "TheraNotes_backup_20261222_080200.tndb.tmp",
            "TheraNotes_backup_20261222_090000.tndb",
            "別的檔案.tmp",
        ]
    );
}

#[test]
fn progress_goes_from_start_to_the_whole_size() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("TheraNotes.tndb");
    fs::write(&db, vec![3u8; 3_000_000]).unwrap();
    let mut seen = Vec::new();
    backups::create_while_open(
        &db,
        &tmp.path().join(backups::SUBDIR),
        at(2026, 12, 22, 9, 0, 0),
        &|action| action(),
        &mut |done, total| seen.push((done, total)),
    )
    .unwrap();
    // 寫入與比對各算一半
    assert!(seen.iter().all(|(_, total)| *total == 6_000_000));
    assert!(seen.windows(2).all(|pair| pair[0].0 < pair[1].0));
    assert_eq!(seen.last(), Some(&(6_000_000, 6_000_000)));
}

/// 電腦的時間調整過時，剛完成的備份不能因為檔名較早而被清掉
#[test]
fn prune_always_keeps_the_backup_just_made() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    for name in [
        "TheraNotes_backup_20270101_080000.tndb",
        "TheraNotes_backup_20261230_080000.tndb",
        "TheraNotes_backup_20261222_080000.tndb",
    ] {
        write_backup(dir, name, 1);
    }
    let created = dir.join("TheraNotes_backup_20261222_080000.tndb");

    backups::prune(dir, 2, &created, None).unwrap();
    assert_eq!(
        names(&backups::list(dir).unwrap()),
        [
            "TheraNotes_backup_20270101_080000.tndb",
            "TheraNotes_backup_20261222_080000.tndb"
        ]
    );
    backups::prune(dir, 1, &created, None).unwrap();
    assert_eq!(
        names(&backups::list(dir).unwrap()),
        ["TheraNotes_backup_20261222_080000.tndb"]
    );
}

/// 還原前保留的資料是反悔的唯一依據，不隨保留份數清掉
#[test]
fn data_kept_before_a_restore_is_never_pruned() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("TheraNotes.tndb");
    write_backup(tmp.path(), "TheraNotes.tndb", 1);
    let current = fs::read(&db).unwrap();
    let dir = tmp.path().join(backups::SUBDIR);

    let kept = backups::create_before_restore(&db, &dir, at(2026, 12, 1, 8, 0, 0)).unwrap();
    assert_eq!(
        kept.file_name().unwrap(),
        "TheraNotes_before_restore_20261201_080000.tndb"
    );
    assert_eq!(
        backups::time_in_name("TheraNotes_before_restore_20261201_080000.tndb"),
        Some(at(2026, 12, 1, 8, 0, 0))
    );
    for day in 2..6 {
        let created = backups::create(&db, &dir, at(2026, 12, day, 8, 0, 0)).unwrap();
        backups::prune(&dir, 1, &created, None).unwrap();
    }
    assert_eq!(fs::read(&kept).unwrap(), current);
    assert_eq!(backups::summary(&dir).unwrap().count, 1);
}

/// 比對期間有人寫入時重新複製，得到寫入後的內容
#[test]
fn a_write_during_the_backup_is_noticed_and_copied_again() {
    // 只寫入一次：第二次就完成。一直有人寫入：試過三次後擋住寫入再複製
    for (writes, expected_idle_calls) in [(1, 4), (100, 7)] {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("TheraNotes.tndb");
        fs::write(&db, vec![0u8; 3_000_000]).unwrap();
        let mut written = 0u8;
        let idle = std::cell::Cell::new(false);
        let idle_calls = std::cell::Cell::new(0);

        let path = backups::create_while_open(
            &db,
            &tmp.path().join(backups::SUBDIR),
            at(2026, 12, 22, 9, 0, 0),
            &|action| {
                idle_calls.set(idle_calls.get() + 1);
                idle.set(true);
                action();
                idle.set(false);
            },
            &mut |done, total| {
                if !idle.get() && done > total / 2 && written < writes {
                    written += 1;
                    fs::write(&db, vec![written; 3_100_000]).unwrap();
                }
            },
        )
        .unwrap();

        assert!(written > 0);
        assert_eq!(fs::read(&path).unwrap(), fs::read(&db).unwrap());
        // 沒有擋住寫入的每一次各取得兩次（複製完的檢查、關閉檔案）
        assert_eq!(idle_calls.get(), expected_idle_calls);
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    }
}

/// 一邊備份一邊寫入真正的資料庫：每一份備份都要能開啟，而且是某個時間點的完整內容
#[test]
fn backups_taken_while_writing_are_consistent() {
    let password = new_password();
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("TheraNotes.tndb");
    let conn = tndb::open(&db, &password).unwrap();
    conn.execute_batch("CREATE TABLE a(n INTEGER, pad BLOB); CREATE TABLE b(n INTEGER, pad BLOB);")
        .unwrap();
    for _ in 0..60 {
        conn.execute("INSERT INTO a VALUES(0, randomblob(50000))", [])
            .unwrap();
    }
    let conn = Mutex::new(conn);
    let stop = AtomicBool::new(false);
    let dir = tmp.path().join(backups::SUBDIR);

    std::thread::scope(|scope| {
        scope.spawn(|| {
            let mut n = 1;
            while !stop.load(Ordering::SeqCst) {
                {
                    // 兩張表在同一次交易裡各加一筆，任何時間點兩邊的最大值都相同
                    let mut conn = conn.lock().unwrap();
                    let change = conn.transaction().unwrap();
                    for table in ["a", "b"] {
                        change
                            .execute(
                                &format!("INSERT INTO {table} VALUES(?1, randomblob(9000))"),
                                [n],
                            )
                            .unwrap();
                    }
                    change.commit().unwrap();
                }
                n += 1;
                std::thread::sleep(std::time::Duration::from_millis(3));
            }
        });
        for i in 0..12 {
            backups::create_while_open(
                &db,
                &dir,
                at(2026, 12, 22, 9, 0, i),
                &|action| {
                    let _no_writes = conn.lock().unwrap();
                    action();
                },
                &mut |_, _| {},
            )
            .unwrap();
        }
        stop.store(true, Ordering::SeqCst);
    });

    let made = backups::list(&dir).unwrap();
    assert_eq!(made.len(), 12);
    for backup in made {
        let copy = tndb::open(&backup.path, &password).unwrap();
        let check: String = copy
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .unwrap();
        assert_eq!(check, "ok");
        let (a, b): (i64, i64) = copy
            .query_row(
                "SELECT (SELECT MAX(n) FROM a), (SELECT COALESCE(MAX(n), 0) FROM b)",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(a, b);
    }
}

/// 有複本的資料庫，兩邊的備份放在同一個資料夾時互不清理
#[test]
fn prune_with_a_list_of_its_own_leaves_the_rest_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let name = |day: u32| format!("TheraNotes_backup_202612{day:02}_080000.tndb");
    for day in 1..=6 {
        write_backup(dir, &name(day), 1);
    }
    // 2、4、6 是這個檔案建立的，1、3、5 是另一個檔案的
    let own = [2, 4].map(|day| dir.join(name(day)));
    let created = dir.join(name(6));

    let removed = backups::prune(dir, 2, &created, Some(&own)).unwrap();
    assert_eq!(removed, [dir.join(name(2))]);
    assert_eq!(
        names(&backups::list(dir).unwrap()),
        [6, 5, 4, 3, 1].map(name)
    );
    // 還沒有記下任何一份時，只算剛完成的
    assert!(backups::prune(dir, 1, &created, Some(&[]))
        .unwrap()
        .is_empty());
}
