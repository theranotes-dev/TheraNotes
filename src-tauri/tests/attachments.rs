//! 附件存入加密資料庫的測試：存取與核對、大小限制、刪除，舊版附件的移入與原檔清理，
//! 附件內容不會以明文出現在資料庫檔案裡，以及大檔案的寫入、讀取與改密碼。全部使用假資料。

use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::time::Instant;

use rusqlite::Connection;
use theranotes_lib::attachments::{
    self, AttachmentError, LegacySlot, NewAttachment, SlotOutcome, MAX_STORED_BYTES,
};
use theranotes_lib::migrations::run_migrations;
use theranotes_lib::tndb;

fn database() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    run_migrations(&conn).unwrap();
    conn
}

fn add_case(conn: &Connection, name: &str) -> i64 {
    conn.execute(
        "INSERT INTO cases (client_id, name) VALUES (?1, ?2)",
        [format!("T-{name}"), name.to_string()],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn on_case(case_id: i64, file_name: &str) -> NewAttachment<'_> {
    NewAttachment {
        case_id,
        session_id: None,
        file_name,
        source: None,
    }
}

fn slot_value(conn: &Connection, case_id: i64, column: &str) -> Option<String> {
    conn.query_row(
        &format!("SELECT {column} FROM cases WHERE id = ?1"),
        [case_id],
        |row| row.get(0),
    )
    .unwrap()
}

fn set_slot(conn: &Connection, case_id: i64, column: &str, value: &str) {
    conn.execute(
        &format!("UPDATE cases SET {column} = ?1 WHERE id = ?2"),
        rusqlite::params![value, case_id],
    )
    .unwrap();
}

/// 不需要品質的亂數，只用來產生測試密碼與內容
fn rand_u64() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish()
}

fn new_password() -> String {
    format!("{:016x}{:016x}", rand_u64(), rand_u64())
}

/// 可重現的假內容（不是全 0，避免壓縮或稀疏檔造成誤判）
struct Pattern {
    state: u64,
    remaining: u64,
}

impl Read for Pattern {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let count = (buffer.len() as u64).min(self.remaining) as usize;
        for chunk in buffer[..count].chunks_mut(8) {
            self.state = self
                .state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            chunk.copy_from_slice(&self.state.to_le_bytes()[..chunk.len()]);
        }
        self.remaining -= count as u64;
        Ok(count)
    }
}

#[test]
fn references_are_built_and_parsed() {
    assert_eq!(
        attachments::make_ref(12, "報告.pdf"),
        "attachment:12/報告.pdf"
    );
    assert_eq!(attachments::parse_ref("attachment:12/報告.pdf"), Some(12));
    assert!(attachments::is_ref("attachment:12/報告.pdf"));
    for value in [
        "attachments/王小明/報告.pdf",
        "attachment:",
        "attachment:/a.pdf",
        "attachment:0/a.pdf",
        "attachment:-1/a.pdf",
        "attachment:1a/a.pdf",
    ] {
        assert_eq!(attachments::parse_ref(value), None, "{value}");
    }
    assert!(!attachments::is_ref("attachments/王小明/報告.pdf"));
}

#[test]
fn file_names_are_made_safe() {
    assert_eq!(attachments::safe_file_name("報告.pdf"), "報告.pdf");
    assert_eq!(attachments::safe_file_name("../../etc/passwd"), "passwd");
    assert_eq!(attachments::safe_file_name("C:\\x\\a:b?.txt"), "a_b_.txt");
    assert_eq!(attachments::safe_file_name(".."), "attachment");
    assert_eq!(attachments::safe_file_name("  "), "attachment");
    assert_eq!(attachments::safe_file_name("a.txt. "), "a.txt");
}

#[test]
fn an_attachment_can_be_stored_read_listed_and_deleted() {
    let conn = database();
    let case_id = add_case(&conn, "測試甲");
    let content = "第一行\n第二行 🙂".as_bytes();

    let id = attachments::add_bytes(&conn, on_case(case_id, "筆記.txt"), content).unwrap();
    let info = attachments::info(&conn, id).unwrap().unwrap();
    assert_eq!(info.file_name, "筆記.txt");
    assert_eq!(info.mime_type.as_deref(), Some("text/plain"));
    assert_eq!(info.size, content.len() as u64);
    assert_eq!(info.sha256.len(), 64);
    assert_eq!(attachments::read_all(&conn, id).unwrap(), content);
    assert_eq!(attachments::list(&conn, case_id, None).unwrap(), vec![info]);

    assert!(attachments::delete(&conn, id).unwrap());
    assert!(!attachments::delete(&conn, id).unwrap());
    assert!(attachments::info(&conn, id).unwrap().is_none());
}

#[test]
fn an_empty_file_can_be_stored() {
    let conn = database();
    let case_id = add_case(&conn, "測試甲");
    let id = attachments::add_bytes(&conn, on_case(case_id, "空白.txt"), b"").unwrap();
    assert_eq!(attachments::read_all(&conn, id).unwrap(), b"");
}

#[test]
fn attachments_can_belong_to_a_session_and_survive_its_deletion() {
    let conn = database();
    let case_id = add_case(&conn, "測試甲");
    conn.execute(
        "INSERT INTO sessions (case_id, session_date) VALUES (?1, '2026-01-01')",
        [case_id],
    )
    .unwrap();
    let session_id = conn.last_insert_rowid();

    let on_session = NewAttachment {
        session_id: Some(session_id),
        ..on_case(case_id, "晤談.png")
    };
    let first = attachments::add_bytes(&conn, on_session, b"a").unwrap();
    let second = attachments::add_bytes(&conn, on_session, b"b").unwrap();
    attachments::add_bytes(&conn, on_case(case_id, "個案.pdf"), b"c").unwrap();

    let listed: Vec<i64> = attachments::list(&conn, case_id, Some(session_id))
        .unwrap()
        .iter()
        .map(|info| info.id)
        .collect();
    assert_eq!(listed, [first, second]);
    assert_eq!(attachments::list(&conn, case_id, None).unwrap().len(), 3);

    // 刪除紀錄後，附件仍屬於個案
    assert_eq!(attachments::detach_session(&conn, session_id).unwrap(), 2);
    assert!(attachments::list(&conn, case_id, Some(session_id))
        .unwrap()
        .is_empty());
    assert_eq!(attachments::list(&conn, case_id, None).unwrap().len(), 3);
}

#[test]
fn deleting_a_case_removes_only_its_attachments() {
    let conn = database();
    let first = add_case(&conn, "測試甲");
    let second = add_case(&conn, "測試乙");
    attachments::add_bytes(&conn, on_case(first, "a.txt"), b"a").unwrap();
    attachments::add_bytes(&conn, on_case(first, "b.txt"), b"b").unwrap();
    let kept = attachments::add_bytes(&conn, on_case(second, "c.txt"), b"c").unwrap();

    assert_eq!(attachments::delete_for_case(&conn, first).unwrap(), 2);
    assert!(attachments::info(&conn, kept).unwrap().is_some());
}

#[test]
fn a_reader_that_gives_a_different_size_stores_nothing() {
    let conn = database();
    let case_id = add_case(&conn, "測試甲");

    let short = attachments::add_from_reader(&conn, on_case(case_id, "a.txt"), &mut &b"abc"[..], 5);
    assert!(matches!(short, Err(AttachmentError::SizeMismatch { .. })));
    let long =
        attachments::add_from_reader(&conn, on_case(case_id, "a.txt"), &mut &b"abcdef"[..], 5);
    assert!(matches!(long, Err(AttachmentError::SizeMismatch { .. })));

    let count: i64 = conn
        .query_row("SELECT count(*) FROM attachments", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 0);
    assert!(conn.is_autocommit());
}

#[test]
fn files_over_the_limit_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("大.pdf");
    fs::write(&path, vec![1u8; 2048]).unwrap();
    let conn = database();
    let case_id = add_case(&conn, "測試甲");

    let result = attachments::add_file(&conn, on_case(case_id, "大.pdf"), &path, 1024);
    assert!(matches!(result, Err(AttachmentError::TooLarge { .. })));
    let declared = attachments::add_from_reader(
        &conn,
        on_case(case_id, "大.pdf"),
        &mut &b""[..],
        MAX_STORED_BYTES + 1,
    );
    assert!(matches!(declared, Err(AttachmentError::TooLarge { .. })));
}

#[test]
fn damaged_content_is_reported_when_read() {
    let conn = database();
    let case_id = add_case(&conn, "測試甲");
    let id = attachments::add_bytes(&conn, on_case(case_id, "a.txt"), b"original").unwrap();
    conn.execute(
        "UPDATE attachments SET data = CAST('tampered' AS BLOB) WHERE id = ?1",
        [id],
    )
    .unwrap();
    assert!(matches!(
        attachments::read_all(&conn, id),
        Err(AttachmentError::Corrupted)
    ));
}

#[test]
fn invalid_owners_are_refused() {
    let conn = database();
    for (case_id, session_id) in [(0, None), (-1, None), (1, Some(0))] {
        let attachment = NewAttachment {
            case_id,
            session_id,
            file_name: "a.txt",
            source: None,
        };
        assert!(matches!(
            attachments::add_bytes(&conn, attachment, b"a"),
            Err(AttachmentError::Invalid(_))
        ));
    }
}

// --- 舊版附件 ---------------------------------------------------------------

/// 在暫存資料夾放一份 1.6.x 樣式的附件，回傳相對路徑
fn legacy_file(db_dir: &Path, case_name: &str, file_name: &str, content: &[u8]) -> String {
    let dir = db_dir.join("attachments").join(case_name);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(file_name), content).unwrap();
    format!("attachments/{case_name}/{file_name}")
}

#[test]
fn legacy_paths_outside_the_attachment_folder_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("attachments/甲")).unwrap();
    fs::write(dir.path().join("TheraNotes.tndb"), b"x").unwrap();
    for path in [
        "attachments/../TheraNotes.tndb",
        "attachments/甲/../../TheraNotes.tndb",
        "TheraNotes.tndb",
        "/etc/passwd",
        "attachments",
        "attachments/",
        "other/甲/a.txt",
    ] {
        assert_eq!(
            attachments::resolve_legacy_path(dir.path(), path),
            None,
            "{path}"
        );
    }
    assert!(attachments::resolve_legacy_path(dir.path(), "attachments/甲/a.txt").is_some());
}

#[cfg(unix)]
#[test]
fn a_legacy_link_pointing_outside_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret.txt"), b"secret").unwrap();
    fs::create_dir_all(dir.path().join("attachments/甲")).unwrap();
    std::os::unix::fs::symlink(
        outside.path().join("secret.txt"),
        dir.path().join("attachments/甲/link.txt"),
    )
    .unwrap();
    assert_eq!(
        attachments::resolve_legacy_path(dir.path(), "attachments/甲/link.txt"),
        None
    );
}

#[test]
fn legacy_attachments_move_in_and_the_case_points_to_them() {
    let dir = tempfile::tempdir().unwrap();
    let conn = database();
    let case_id = add_case(&conn, "王小明");
    let other = add_case(&conn, "測試乙");

    let report = legacy_file(dir.path(), "王小明", "報告.pdf", b"%PDF-1.4 fake");
    let genogram = legacy_file(dir.path(), "王小明", "家系圖.png", b"\x89PNG fake");
    set_slot(&conn, case_id, "attachment_1", &report);
    set_slot(&conn, case_id, "family_genogram", &genogram);
    set_slot(
        &conn,
        other,
        "attachment_2",
        "attachments/測試乙/不存在.txt",
    );
    set_slot(
        &conn,
        other,
        "attachment_3",
        "attachments/../TheraNotes.tndb",
    );

    let pending = attachments::pending_legacy(&conn).unwrap();
    assert_eq!(pending.len(), 4);

    let outcomes: Vec<SlotOutcome> = pending
        .iter()
        .map(|slot| attachments::import_legacy_slot(&conn, dir.path(), slot).unwrap())
        .collect();
    assert!(matches!(outcomes[0], SlotOutcome::Imported(_)));
    assert!(matches!(outcomes[1], SlotOutcome::Imported(_)));
    assert_eq!(outcomes[2], SlotOutcome::Missing);
    assert_eq!(outcomes[3], SlotOutcome::Unsafe);

    let reference = slot_value(&conn, case_id, "attachment_1").unwrap();
    let id = attachments::parse_ref(&reference).unwrap();
    assert!(reference.ends_with("/報告.pdf"));
    assert_eq!(attachments::read_all(&conn, id).unwrap(), b"%PDF-1.4 fake");
    let info = attachments::info(&conn, id).unwrap().unwrap();
    assert_eq!(info.case_id, case_id);
    assert_eq!(info.source.as_deref(), Some(report.as_str()));

    // 找不到與不安全的欄位維持原樣，下次仍列為待移入
    assert_eq!(
        slot_value(&conn, other, "attachment_2").as_deref(),
        Some("attachments/測試乙/不存在.txt")
    );
    assert_eq!(attachments::pending_legacy(&conn).unwrap().len(), 2);

    // 原檔還在，要等使用者同意才刪
    assert!(dir.path().join("attachments/王小明/報告.pdf").exists());
}

#[test]
fn a_slot_changed_during_import_is_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let conn = database();
    let case_id = add_case(&conn, "測試甲");
    let path = legacy_file(dir.path(), "測試甲", "a.txt", b"a");
    let slot = LegacySlot {
        case_id,
        column: "attachment_1",
        path: path.clone(),
    };
    // 欄位已不是這個路徑
    set_slot(&conn, case_id, "attachment_1", "attachments/測試甲/b.txt");

    assert_eq!(
        attachments::import_legacy_slot(&conn, dir.path(), &slot).unwrap(),
        SlotOutcome::Changed
    );
    let count: i64 = conn
        .query_row("SELECT count(*) FROM attachments", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 0, "放棄的移入不應留下附件");
}

#[test]
fn unknown_columns_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let conn = database();
    let slot = LegacySlot {
        case_id: 1,
        column: "name",
        path: "attachments/a/b.txt".to_string(),
    };
    assert!(matches!(
        attachments::import_legacy_slot(&conn, dir.path(), &slot),
        Err(AttachmentError::Invalid(_))
    ));
}

#[test]
fn only_unchanged_originals_are_deleted_and_empty_folders_removed() {
    let dir = tempfile::tempdir().unwrap();
    let conn = database();
    let first = add_case(&conn, "王小明");
    let second = add_case(&conn, "測試乙");

    let a = legacy_file(dir.path(), "王小明", "a.txt", b"a");
    let b = legacy_file(dir.path(), "測試乙", "b.txt", b"b");
    // 沒有對應到任何個案的檔案
    legacy_file(dir.path(), "測試乙", "unrelated.txt", b"x");
    set_slot(&conn, first, "attachment_1", &a);
    set_slot(&conn, second, "attachment_1", &b);
    for slot in attachments::pending_legacy(&conn).unwrap() {
        attachments::import_legacy_slot(&conn, dir.path(), &slot).unwrap();
    }

    // 移入後被換掉內容的原檔不算
    fs::write(dir.path().join("attachments/測試乙/b.txt"), b"changed").unwrap();

    let originals = attachments::legacy_originals(&conn, dir.path()).unwrap();
    assert_eq!(originals, vec![dir.path().join("attachments/王小明/a.txt")]);

    assert_eq!(
        attachments::delete_legacy_originals(&conn, dir.path()).unwrap(),
        1
    );
    assert!(!dir.path().join("attachments/王小明").exists());
    assert!(dir.path().join("attachments/測試乙/b.txt").exists());
    assert!(dir.path().join("attachments/測試乙/unrelated.txt").exists());
    assert!(attachments::legacy_originals(&conn, dir.path())
        .unwrap()
        .is_empty());

    // 資料庫裡的附件不受影響
    let id = attachments::parse_ref(&slot_value(&conn, first, "attachment_1").unwrap()).unwrap();
    assert_eq!(attachments::read_all(&conn, id).unwrap(), b"a");
}

#[test]
fn the_attachment_folder_is_removed_once_empty() {
    let dir = tempfile::tempdir().unwrap();
    let conn = database();
    let case_id = add_case(&conn, "王小明");
    let path = legacy_file(dir.path(), "王小明", "a.txt", b"a");
    set_slot(&conn, case_id, "attachment_1", &path);
    for slot in attachments::pending_legacy(&conn).unwrap() {
        attachments::import_legacy_slot(&conn, dir.path(), &slot).unwrap();
    }
    attachments::delete_legacy_originals(&conn, dir.path()).unwrap();
    assert!(!dir.path().join("attachments").exists());
}

#[test]
fn app_meta_values_can_be_set_and_replaced() {
    let conn = database();
    assert_eq!(attachments::meta_get(&conn, "x").unwrap(), None);
    attachments::meta_set(&conn, "x", "1").unwrap();
    attachments::meta_set(&conn, "x", "2").unwrap();
    assert_eq!(
        attachments::meta_get(&conn, "x").unwrap().as_deref(),
        Some("2")
    );
}

// --- 加密與大檔案 -------------------------------------------------------------

#[test]
fn attachment_content_is_not_readable_in_the_database_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("TheraNotes.tndb");
    let password = new_password();
    let marker = format!("ATTACHMENT-MARKER-{:016x}-附件內容", rand_u64());

    let id = {
        let conn = tndb::open(&path, &password).unwrap();
        run_migrations(&conn).unwrap();
        let case_id = add_case(&conn, "測試甲");
        attachments::add_bytes(&conn, on_case(case_id, "a.txt"), marker.as_bytes()).unwrap()
    };

    for file in fs::read_dir(dir.path()).unwrap() {
        let file = file.unwrap().path();
        let bytes = fs::read(&file).unwrap();
        assert!(
            !bytes
                .windows(marker.len())
                .any(|window| window == marker.as_bytes()),
            "{} 裡找得到附件明文",
            file.display()
        );
    }

    let conn = tndb::open(&path, &password).unwrap();
    assert_eq!(attachments::read_all(&conn, id).unwrap(), marker.as_bytes());
}

/// 寫入多個大附件、讀回核對、改密碼後再讀一次，並印出各步驟耗時。
/// 預設總量 256 MB（每個 32 MB），`THERANOTES_ATTACHMENT_TEST_MB` 可調整總量。
/// 另存一個 80 MB 的附件，走串流寫入的路徑。
#[test]
fn large_attachments_survive_writing_reading_and_a_password_change() {
    let total_mb: u64 = std::env::var("THERANOTES_ATTACHMENT_TEST_MB")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(256);
    let file_mb: u64 = 32.min(total_mb.max(1));
    let count = (total_mb / file_mb).max(1);
    let file_size = file_mb * 1024 * 1024;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("TheraNotes.tndb");
    let password = new_password();
    let conn = tndb::open(&path, &password).unwrap();
    run_migrations(&conn).unwrap();
    let case_id = add_case(&conn, "測試甲");

    let started = Instant::now();
    let mut ids = Vec::new();
    for index in 0..count {
        let mut reader = Pattern {
            state: index,
            remaining: file_size,
        };
        let name = format!("大檔案{index}.pdf");
        ids.push(
            attachments::add_from_reader(&conn, on_case(case_id, &name), &mut reader, file_size)
                .unwrap(),
        );
    }
    // 超過一次寫入上限的附件改用串流寫入
    let streamed_size = 80 * 1024 * 1024;
    let streamed = attachments::add_from_reader(
        &conn,
        on_case(case_id, "串流.pdf"),
        &mut Pattern {
            state: 99,
            remaining: streamed_size,
        },
        streamed_size,
    )
    .unwrap();
    let write_time = started.elapsed();

    let read_back = |conn: &Connection| {
        for id in &ids {
            let mut sink = std::io::sink();
            assert_eq!(
                attachments::write_to(conn, *id, &mut sink).unwrap(),
                file_size
            );
        }
        let mut sink = std::io::sink();
        assert_eq!(
            attachments::write_to(conn, streamed, &mut sink).unwrap(),
            streamed_size
        );
    };
    let started = Instant::now();
    read_back(&conn);
    let read_time = started.elapsed();

    // 內容逐位元組與原本一致（只核對第一個，其餘已由雜湊值核對）
    let mut expected = Vec::new();
    Pattern {
        state: 0,
        remaining: file_size,
    }
    .read_to_end(&mut expected)
    .unwrap();
    let mut actual = Vec::new();
    attachments::write_to(&conn, ids[0], &mut actual).unwrap();
    assert!(expected == actual, "第一個附件內容不一致");
    drop((expected, actual));

    let new = new_password();
    let started = Instant::now();
    conn.pragma_update(None, "rekey", &new).unwrap();
    let rekey_time = started.elapsed();
    drop(conn);

    let conn = tndb::open(&path, &new).unwrap();
    read_back(&conn);
    assert!(tndb::open(&path, &password)
        .and_then(
            |c| c.query_row("SELECT count(*) FROM attachments", [], |r| r
                .get::<_, i64>(0))
        )
        .is_err());

    let mut out = std::io::stderr();
    writeln!(
        out,
        "附件 {count} 個 × {file_mb} MB 加 80 MB 一個：寫入 {write_time:.1?}、讀取 {read_time:.1?}、改密碼 {rekey_time:.1?}，檔案 {} MB",
        fs::metadata(&path).unwrap().len() / 1024 / 1024
    )
    .unwrap();
}
