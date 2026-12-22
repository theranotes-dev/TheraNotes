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

    // 太長時縮短主檔名，副檔名留著才知道是什麼檔案
    let long = attachments::safe_file_name(&format!("{}.pdf", "長".repeat(300)));
    assert_eq!(long.chars().count(), 200);
    assert!(long.ends_with("長.pdf"));
    let odd = attachments::safe_file_name(&format!("a.{}", "b".repeat(300)));
    assert_eq!(odd.chars().count(), 200);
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

    let reference = attachments::make_ref(id, "筆記.txt");
    let nowhere = Path::new("不使用");
    attachments::remove(&conn, nowhere, case_id, &reference).unwrap();
    assert!(matches!(
        attachments::remove(&conn, nowhere, case_id, &reference),
        Err(AttachmentError::NotFound)
    ));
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

fn add_session(conn: &Connection, case_id: i64) -> i64 {
    conn.execute(
        "INSERT INTO sessions (case_id, session_date) VALUES (?1, '2026-01-01')",
        [case_id],
    )
    .unwrap();
    conn.last_insert_rowid()
}

#[test]
fn an_attachment_can_only_move_to_a_session_of_the_same_client() {
    let conn = database();
    let case_id = add_case(&conn, "測試甲");
    let other = add_case(&conn, "測試乙");
    let own = add_session(&conn, case_id);
    let foreign = add_session(&conn, other);
    let id = attachments::add_bytes(&conn, on_case(case_id, "a.png"), b"a").unwrap();
    let owner = || attachments::info(&conn, id).unwrap().unwrap().session_id;

    attachments::assign_session(&conn, id, Some(own)).unwrap();
    assert_eq!(owner(), Some(own));
    assert!(matches!(
        attachments::assign_session(&conn, id, Some(foreign)),
        Err(AttachmentError::NotFound)
    ));
    assert_eq!(owner(), Some(own));
    attachments::assign_session(&conn, id, None).unwrap();
    assert_eq!(owner(), None);
    assert!(matches!(
        attachments::assign_session(&conn, id + 100, None),
        Err(AttachmentError::NotFound)
    ));
}

#[test]
fn removing_an_attachment_clears_only_the_fields_that_point_to_it() {
    let conn = database();
    let case_id = add_case(&conn, "測試甲");
    let other = add_case(&conn, "測試乙");
    let nowhere = Path::new("不使用");
    let first = attachments::add_bytes(&conn, on_case(case_id, "家庭圖.png"), b"a").unwrap();
    // 編號 1 與 1x 的開頭相同，不可一起清掉
    let mut last = first;
    while !last.to_string().starts_with(&first.to_string()) || last == first {
        last = attachments::add_bytes(&conn, on_case(case_id, "b.pdf"), b"b").unwrap();
    }
    let reference = attachments::make_ref(first, "家庭圖.png");
    let kept = attachments::make_ref(last, "b.pdf");
    // 欄位裡的檔名與資料表不同時仍要清空
    set_slot(
        &conn,
        case_id,
        "family_genogram",
        &format!("attachment:{first}/舊檔名.png"),
    );
    set_slot(&conn, case_id, "attachment_1", &kept);

    // 不可透過別的個案刪除
    assert!(matches!(
        attachments::remove(&conn, nowhere, other, &reference),
        Err(AttachmentError::NotFound)
    ));
    assert!(attachments::info(&conn, first).unwrap().is_some());

    attachments::remove(&conn, nowhere, case_id, &reference).unwrap();
    assert!(attachments::info(&conn, first).unwrap().is_none());
    assert_eq!(slot_value(&conn, case_id, "family_genogram"), None);
    assert_eq!(slot_value(&conn, case_id, "attachment_1"), Some(kept));
    assert!(attachments::info(&conn, last).unwrap().is_some());
}

#[test]
fn the_list_shows_stored_attachments_then_files_that_never_moved_in() {
    let conn = database();
    let dir = tempfile::tempdir().unwrap();
    let case_id = add_case(&conn, "測試甲");
    let id = attachments::add_bytes(&conn, on_case(case_id, "同意書.pdf"), b"pdf").unwrap();
    set_slot(
        &conn,
        case_id,
        "attachment_1",
        &attachments::make_ref(id, "同意書.pdf"),
    );
    let there = legacy_file(dir.path(), "測試甲", "舊圖.png", b"12345");
    set_slot(&conn, case_id, "attachment_2", &there);
    set_slot(
        &conn,
        case_id,
        "attachment_3",
        "attachments/測試甲/不見了.txt",
    );

    let listed = attachments::list_for_case(&conn, dir.path(), case_id).unwrap();
    let names: Vec<&str> = listed
        .iter()
        .map(|entry| entry.file_name.as_str())
        .collect();
    assert_eq!(names, ["同意書.pdf", "舊圖.png", "不見了.txt"]);
    assert_eq!(listed[0].id, Some(id));
    assert!(listed[0].created_at.is_some());
    assert_eq!((listed[1].id, listed[1].size), (None, Some(5)));
    assert_eq!(listed[1].mime_type.as_deref(), Some("image/png"));
    assert_eq!(listed[2].size, None);
    assert_eq!(attachments::names_for_case(&conn, case_id).unwrap(), names);

    // 刪除尚未移入的檔案：欄位清空，檔案也刪除；檔案早就不見時只清空欄位
    attachments::remove(&conn, dir.path(), case_id, &there).unwrap();
    assert!(!dir.path().join(&there).exists());
    attachments::remove(&conn, dir.path(), case_id, "attachments/測試甲/不見了.txt").unwrap();
    assert_eq!(
        attachments::list_for_case(&conn, dir.path(), case_id)
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn a_file_shared_by_two_clients_is_kept_until_the_last_one_removes_it() {
    let conn = database();
    let dir = tempfile::tempdir().unwrap();
    let first = add_case(&conn, "測試甲");
    let second = add_case(&conn, "測試乙");
    let shared = legacy_file(dir.path(), "共用", "a.pdf", b"a");
    set_slot(&conn, first, "attachment_1", &shared);
    set_slot(&conn, second, "attachment_1", &shared);

    attachments::remove(&conn, dir.path(), first, &shared).unwrap();
    assert!(dir.path().join(&shared).exists());
    attachments::remove(&conn, dir.path(), second, &shared).unwrap();
    assert!(!dir.path().join(&shared).exists());
}

/// 把舊版檔案掛在個案上並移入資料庫，回傳新的參照
fn move_in(conn: &Connection, dir: &Path, case_id: i64, column: &str, path: &str) -> String {
    set_slot(conn, case_id, column, path);
    for slot in attachments::pending_legacy(conn).unwrap() {
        attachments::import_legacy_slot(conn, dir, &slot).unwrap();
    }
    slot_value(conn, case_id, column).unwrap()
}

#[test]
fn originals_left_by_1_x_are_not_touched_by_default() {
    let conn = database();
    let dir = tempfile::tempdir().unwrap();
    let case_id = add_case(&conn, "測試甲");
    let first = legacy_file(dir.path(), "測試甲", "a.pdf", b"a");
    let second = legacy_file(dir.path(), "測試甲", "b.pdf", b"b");
    let first_ref = move_in(&conn, dir.path(), case_id, "attachment_1", &first);
    move_in(&conn, dir.path(), case_id, "attachment_2", &second);

    // 畫面不提原檔，刪除附件或個案時也只刪資料庫裡的
    let listed = attachments::list_for_case(&conn, dir.path(), case_id).unwrap();
    assert_eq!(listed.len(), 2);
    assert!(listed.iter().all(|entry| !entry.original));
    attachments::remove(&conn, dir.path(), case_id, &first_ref).unwrap();
    assert_eq!(
        attachments::delete_for_case(&conn, dir.path(), case_id).unwrap(),
        1
    );
    assert_eq!(fs::read(dir.path().join(&first)).unwrap(), b"a");
    assert_eq!(fs::read(dir.path().join(&second)).unwrap(), b"b");
}

#[test]
fn the_choice_to_delete_originals_can_be_turned_on_and_off() {
    let conn = database();
    assert!(!attachments::deletes_originals(&conn).unwrap());
    attachments::set_deletes_originals(&conn, true).unwrap();
    assert!(attachments::deletes_originals(&conn).unwrap());
    attachments::set_deletes_originals(&conn, false).unwrap();
    assert!(!attachments::deletes_originals(&conn).unwrap());
}

#[test]
fn originals_left_by_1_x_are_removed_with_the_attachment_when_chosen() {
    let conn = database();
    attachments::set_deletes_originals(&conn, true).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let first = add_case(&conn, "測試甲");
    let second = add_case(&conn, "測試乙");
    let own = legacy_file(dir.path(), "測試甲", "a.pdf", b"a");
    let changed = legacy_file(dir.path(), "測試甲", "b.pdf", b"b");
    let shared = legacy_file(dir.path(), "共用", "c.pdf", b"c");
    let own_ref = move_in(&conn, dir.path(), first, "attachment_1", &own);
    let changed_ref = move_in(&conn, dir.path(), first, "attachment_2", &changed);
    let shared_first = move_in(&conn, dir.path(), first, "attachment_3", &shared);
    let shared_second = move_in(&conn, dir.path(), second, "attachment_1", &shared);

    // 清單標出會一併刪除原檔的附件；與其他個案共用的不會刪，所以不標
    let listed = attachments::list_for_case(&conn, dir.path(), first).unwrap();
    let originals: Vec<bool> = listed.iter().map(|entry| entry.original).collect();
    assert_eq!(originals, [true, true, false]);

    attachments::remove(&conn, dir.path(), first, &own_ref).unwrap();
    assert!(!dir.path().join(&own).exists());

    // 移入後被改過的檔案不是原檔，不刪
    fs::write(dir.path().join(&changed), b"changed").unwrap();
    attachments::remove(&conn, dir.path(), first, &changed_ref).unwrap();
    assert!(dir.path().join(&changed).exists());

    // 其他個案的附件也來自同一個檔案時，最後一份刪除時才刪
    attachments::remove(&conn, dir.path(), first, &shared_first).unwrap();
    assert!(dir.path().join(&shared).exists());
    attachments::remove(&conn, dir.path(), second, &shared_second).unwrap();
    assert!(!dir.path().join(&shared).exists());
    assert!(!dir.path().join("attachments/共用").exists());
}

#[test]
fn an_attachment_of_another_client_is_not_removed() {
    let conn = database();
    let dir = tempfile::tempdir().unwrap();
    let first = add_case(&conn, "測試甲");
    let second = add_case(&conn, "測試乙");
    let path = legacy_file(dir.path(), "測試甲", "a.pdf", b"a");
    let reference = move_in(&conn, dir.path(), first, "attachment_1", &path);

    assert!(matches!(
        attachments::remove(&conn, dir.path(), second, &reference),
        Err(AttachmentError::NotFound)
    ));
    assert!(dir.path().join(&path).exists());
    assert_eq!(slot_value(&conn, first, "attachment_1"), Some(reference));
}

#[test]
fn deleting_a_case_also_removes_its_files_left_by_1_x_when_chosen() {
    let conn = database();
    attachments::set_deletes_originals(&conn, true).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let first = add_case(&conn, "測試甲");
    let second = add_case(&conn, "測試乙");
    let imported = legacy_file(dir.path(), "測試甲", "a.pdf", b"a");
    let waiting = legacy_file(dir.path(), "測試甲", "b.pdf", b"b");
    let shared = legacy_file(dir.path(), "共用", "c.pdf", b"c");
    let other = legacy_file(dir.path(), "測試乙", "d.pdf", b"d");
    move_in(&conn, dir.path(), first, "attachment_1", &imported);
    move_in(&conn, dir.path(), first, "attachment_3", &shared);
    // 還沒移入的
    set_slot(&conn, first, "attachment_2", &waiting);
    set_slot(&conn, second, "attachment_1", &other);
    set_slot(&conn, second, "attachment_2", &shared);

    assert_eq!(
        attachments::delete_for_case(&conn, dir.path(), first).unwrap(),
        2
    );
    assert!(!dir.path().join("attachments/測試甲").exists());
    assert!(dir.path().join(&shared).exists());
    assert!(dir.path().join(&other).exists());
}

#[cfg(unix)]
#[test]
fn a_blocked_file_keeps_every_file_and_the_database_unchanged() {
    use std::os::unix::fs::PermissionsExt;

    let conn = database();
    let dir = tempfile::tempdir().unwrap();
    let case_id = add_case(&conn, "測試甲");
    let first = legacy_file(dir.path(), "測試甲", "a.pdf", b"a");
    let blocked = legacy_file(dir.path(), "測試甲/鎖住", "b.pdf", b"b");
    set_slot(&conn, case_id, "attachment_1", &first);
    set_slot(&conn, case_id, "attachment_2", &blocked);
    let folder = dir.path().join("attachments/測試甲/鎖住");
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o500)).unwrap();
    // 以系統管理員執行測試時權限沒有作用，擋不住就不必驗
    let effective = fs::write(folder.join("probe"), b"").is_err();

    let result = attachments::delete_for_case(&conn, dir.path(), case_id);
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
    if effective {
        assert_eq!(result.unwrap_err().code(), "ATTACHMENT_ACCESS");
        assert!(dir.path().join(&first).exists());
        assert!(dir.path().join(&blocked).exists());
        assert_eq!(slot_value(&conn, case_id, "attachment_1"), Some(first));
    }
}

#[test]
fn a_file_is_read_with_its_name_before_it_is_stored() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("報告.pdf");
    fs::write(&path, b"pdf").unwrap();
    assert_eq!(
        attachments::read_upload(&path).unwrap(),
        ("報告.pdf".to_string(), b"pdf".to_vec())
    );

    let large = dir.path().join("大.pdf");
    fs::File::create(&large)
        .unwrap()
        .set_len(attachments::MAX_UPLOAD_BYTES + 1)
        .unwrap();
    assert!(matches!(
        attachments::read_upload(&large),
        Err(AttachmentError::TooLarge { .. })
    ));
    assert!(matches!(
        attachments::read_upload(&dir.path().join("沒有.pdf")),
        Err(AttachmentError::NotFound)
    ));
    // 資料夾的名稱看起來像檔案
    fs::create_dir(dir.path().join("資料夾.pdf")).unwrap();
    assert!(attachments::read_upload(&dir.path().join("資料夾.pdf")).is_err());
    assert!(matches!(
        attachments::read_upload(&dir.path().join("程式.exe")),
        Err(AttachmentError::UnsupportedType)
    ));
}

#[test]
fn blocked_files_have_their_own_code() {
    let error = AttachmentError::Io(std::io::ErrorKind::PermissionDenied.into());
    assert_eq!(error.code(), "ATTACHMENT_ACCESS");
}

#[test]
fn only_known_types_can_be_added() {
    for name in ["a.JPG", "b.webp", "c.pdf", "d.txt", "e.doc", "f.docx"] {
        assert!(attachments::check_type(name).is_ok(), "{name}");
    }
    for name in ["a.exe", "b.html", "沒有副檔名", ".pdf", "c.pdf.lnk"] {
        assert!(
            matches!(
                attachments::check_type(name),
                Err(AttachmentError::UnsupportedType)
            ),
            "{name}"
        );
    }
}

#[test]
fn saving_a_copy_replaces_the_target_only_when_complete() {
    let conn = database();
    let dir = tempfile::tempdir().unwrap();
    let case_id = add_case(&conn, "測試甲");
    let id = attachments::add_bytes(&conn, on_case(case_id, "a.txt"), b"new").unwrap();
    let target = dir.path().join("a.txt");
    fs::write(&target, "原本的").unwrap();
    let files = || fs::read_dir(dir.path()).unwrap().count();

    // 內容損壞時，原本同名的檔案不受影響，也不留下暫存檔
    let bad = attachments::add_bytes(&conn, on_case(case_id, "b.txt"), b"bad").unwrap();
    conn.execute("UPDATE attachments SET sha256 = 'x' WHERE id = ?1", [bad])
        .unwrap();
    let result = attachments::save_as(&target, |writer| attachments::write_to(&conn, bad, writer));
    assert!(matches!(result, Err(AttachmentError::Corrupted)));
    assert_eq!(fs::read_to_string(&target).unwrap(), "原本的");
    assert_eq!(files(), 1);

    attachments::save_as(&target, |writer| attachments::write_to(&conn, id, writer)).unwrap();
    assert_eq!(fs::read_to_string(&target).unwrap(), "new");
    assert_eq!(files(), 1);
}

#[test]
fn files_taken_out_for_viewing_are_read_only_and_can_be_cleared() {
    let conn = database();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("opened");
    let case_id = add_case(&conn, "測試甲");
    let id = attachments::add_bytes(&conn, on_case(case_id, "轉介單.docx"), b"word").unwrap();

    let first = attachments::extract_read_only(&conn, id, &root.join("1")).unwrap();
    let second = attachments::extract_read_only(&conn, id, &root.join("2")).unwrap();
    assert_eq!(first.file_name().unwrap(), "轉介單.docx");
    assert_eq!(fs::read(&second).unwrap(), b"word");
    assert!(fs::metadata(&first).unwrap().permissions().readonly());

    attachments::clear_extracted(&root);
    assert!(!root.exists());
    // 沒有東西可清時不出錯
    attachments::clear_extracted(&root);
}

#[test]
fn deleting_a_case_removes_only_its_attachments() {
    let conn = database();
    let dir = tempfile::tempdir().unwrap();
    let first = add_case(&conn, "測試甲");
    let second = add_case(&conn, "測試乙");
    attachments::add_bytes(&conn, on_case(first, "a.txt"), b"a").unwrap();
    attachments::add_bytes(&conn, on_case(first, "b.txt"), b"b").unwrap();
    let kept = attachments::add_bytes(&conn, on_case(second, "c.txt"), b"c").unwrap();

    assert_eq!(
        attachments::delete_for_case(&conn, dir.path(), first).unwrap(),
        2
    );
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

#[test]
fn unmoved_files_are_reported_once_until_there_are_more() {
    let conn = database();
    assert!(!attachments::note_unmoved(&conn, 0).unwrap());
    assert!(attachments::note_unmoved(&conn, 2).unwrap());
    assert!(!attachments::note_unmoved(&conn, 2).unwrap());
    // 補回一個後不必再說；之後又少一個時再說一次
    assert!(!attachments::note_unmoved(&conn, 1).unwrap());
    assert!(attachments::note_unmoved(&conn, 2).unwrap());
}
