//! 草稿存入加密資料庫的測試：存取與覆蓋、目標的規則、刪除個案或紀錄時一併清除、
//! 舊版 localStorage 草稿的移入，以及草稿內容不會以明文出現在檔案裡。全部使用假資料。

use rusqlite::Connection;
use theranotes_lib::drafts::{self, DraftError, Target, Unwritten, MAX_CONTENT_BYTES};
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

fn add_session(conn: &Connection, case_id: i64) -> i64 {
    conn.execute(
        "INSERT INTO sessions (case_id, session_date) VALUES (?1, '2026-01-01')",
        [case_id],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn draft_count(conn: &Connection) -> i64 {
    conn.query_row("SELECT count(*) FROM drafts", [], |row| row.get(0))
        .unwrap()
}

fn entry(key: &str, content: &str) -> (String, String) {
    (key.to_string(), content.to_string())
}

/// 不需要品質的亂數，只用來產生測試密碼
fn rand_u64() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish()
}

#[test]
fn a_draft_can_be_saved_read_overwritten_and_discarded() {
    let conn = database();
    let case_id = add_case(&conn, "測試甲");
    let target = Target::new("edit_case", Some(case_id), None);

    assert_eq!(drafts::load(&conn, target).unwrap(), None);

    drafts::save(&conn, target, r#"{"name":"第一版"}"#).unwrap();
    assert_eq!(
        drafts::load(&conn, target).unwrap().as_deref(),
        Some(r#"{"name":"第一版"}"#)
    );

    // 同一個目標再存一次是覆蓋，不會多出一筆
    drafts::save(&conn, target, r#"{"name":"第二版"}"#).unwrap();
    assert_eq!(draft_count(&conn), 1);
    assert_eq!(
        drafts::load(&conn, target).unwrap().as_deref(),
        Some(r#"{"name":"第二版"}"#)
    );

    drafts::discard(&conn, target).unwrap();
    assert_eq!(drafts::load(&conn, target).unwrap(), None);
    // 沒有草稿時再刪一次也算成功
    drafts::discard(&conn, target).unwrap();
}

#[test]
fn each_form_keeps_its_own_draft() {
    let conn = database();
    let first = add_case(&conn, "測試甲");
    let second = add_case(&conn, "測試乙");
    let session = add_session(&conn, first);

    let targets = [
        Target::new("new_case", None, None),
        Target::new("edit_case", Some(first), None),
        Target::new("edit_case", Some(second), None),
        Target::new("new_session", Some(first), None),
        Target::new("new_session", Some(second), None),
        Target::new("new_session", None, None),
        Target::new("edit_session", Some(first), Some(session)),
    ];
    for (index, target) in targets.iter().enumerate() {
        drafts::save(&conn, *target, &format!(r#"{{"n":{index}}}"#)).unwrap();
    }
    assert_eq!(draft_count(&conn), targets.len() as i64);
    for (index, target) in targets.iter().enumerate() {
        assert_eq!(
            drafts::load(&conn, *target).unwrap(),
            Some(format!(r#"{{"n":{index}}}"#)),
            "{target:?}"
        );
    }
}

#[test]
fn targets_that_break_the_rules_are_refused() {
    let conn = database();
    let invalid = [
        Target::new("new_case", Some(1), None),
        Target::new("new_case", None, Some(1)),
        Target::new("edit_case", None, None),
        Target::new("edit_case", Some(1), Some(1)),
        Target::new("new_session", Some(1), Some(1)),
        Target::new("edit_session", Some(1), None),
        Target::new("edit_session", None, Some(1)),
        Target::new("edit_case", Some(0), None),
        Target::new("edit_session", Some(1), Some(-3)),
        Target::new("something_else", None, None),
        Target::new("", None, None),
    ];
    for target in invalid {
        assert!(
            matches!(
                drafts::save(&conn, target, "{}"),
                Err(DraftError::InvalidTarget(_))
            ),
            "{target:?}"
        );
        assert!(drafts::load(&conn, target).is_err(), "{target:?}");
        assert!(drafts::discard(&conn, target).is_err(), "{target:?}");
    }
    assert_eq!(draft_count(&conn), 0);
}

#[test]
fn oversized_content_is_refused_and_the_old_draft_is_kept() {
    let conn = database();
    let target = Target::new("new_case", None, None);
    drafts::save(&conn, target, r#"{"name":"原本的"}"#).unwrap();

    let too_big = "x".repeat(MAX_CONTENT_BYTES + 1);
    assert!(matches!(
        drafts::save(&conn, target, &too_big),
        Err(DraftError::TooLarge)
    ));
    assert_eq!(
        drafts::load(&conn, target).unwrap().as_deref(),
        Some(r#"{"name":"原本的"}"#)
    );
}

#[test]
fn text_with_quotes_newlines_and_emoji_round_trips() {
    let conn = database();
    let target = Target::new("new_case", None, None);
    let content = "{\"notes\":\"第一行\\n'; DROP TABLE drafts; --\\u0000 \u{1F642} \\\"引號\\\"\"}";
    drafts::save(&conn, target, content).unwrap();
    assert_eq!(
        drafts::load(&conn, target).unwrap().as_deref(),
        Some(content)
    );
}

#[test]
fn deleting_a_case_or_session_removes_only_its_drafts() {
    let conn = database();
    let first = add_case(&conn, "測試甲");
    let second = add_case(&conn, "測試乙");
    let first_session = add_session(&conn, first);
    let other_session = add_session(&conn, first);
    let second_session = add_session(&conn, second);

    drafts::save(&conn, Target::new("new_case", None, None), "{}").unwrap();
    drafts::save(&conn, Target::new("edit_case", Some(first), None), "{}").unwrap();
    drafts::save(&conn, Target::new("new_session", Some(first), None), "{}").unwrap();
    drafts::save(
        &conn,
        Target::new("edit_session", Some(first), Some(first_session)),
        "{}",
    )
    .unwrap();
    drafts::save(
        &conn,
        Target::new("edit_session", Some(first), Some(other_session)),
        "{}",
    )
    .unwrap();
    drafts::save(&conn, Target::new("edit_case", Some(second), None), "{}").unwrap();
    drafts::save(
        &conn,
        Target::new("edit_session", Some(second), Some(second_session)),
        "{}",
    )
    .unwrap();
    assert_eq!(draft_count(&conn), 7);

    drafts::discard_for_session(&conn, second_session).unwrap();
    assert_eq!(draft_count(&conn), 6);
    assert!(
        drafts::load(&conn, Target::new("edit_case", Some(second), None))
            .unwrap()
            .is_some()
    );

    drafts::discard_for_case(&conn, first).unwrap();
    assert_eq!(draft_count(&conn), 2);
    assert!(drafts::load(&conn, Target::new("new_case", None, None))
        .unwrap()
        .is_some());
    assert!(
        drafts::load(&conn, Target::new("edit_case", Some(second), None))
            .unwrap()
            .is_some()
    );
}

#[test]
fn legacy_drafts_are_moved_in_under_the_matching_form() {
    let conn = database();
    let case_id = add_case(&conn, "測試甲");
    let session_id = add_session(&conn, case_id);

    let moved = drafts::import_legacy(
        &conn,
        &[
            entry("newCaseForm_autosave", r#"{"name":"新個案"}"#),
            entry(
                &format!("editCaseForm_autosave_{case_id}"),
                r#"{"name":"改過的"}"#,
            ),
            entry("sessionForm_autosave", r#"{"notes":"新紀錄"}"#),
            entry(
                &format!("sessionForm_autosave_{session_id}"),
                r#"{"notes":"改過的紀錄"}"#,
            ),
        ],
    )
    .unwrap();
    assert_eq!(moved, 4);

    assert_eq!(
        drafts::load(&conn, Target::new("new_case", None, None))
            .unwrap()
            .as_deref(),
        Some(r#"{"name":"新個案"}"#)
    );
    assert_eq!(
        drafts::load(&conn, Target::new("edit_case", Some(case_id), None))
            .unwrap()
            .as_deref(),
        Some(r#"{"name":"改過的"}"#)
    );
    assert_eq!(
        drafts::load(&conn, Target::new("new_session", None, None))
            .unwrap()
            .as_deref(),
        Some(r#"{"notes":"新紀錄"}"#)
    );
    assert_eq!(
        drafts::load(
            &conn,
            Target::new("edit_session", Some(case_id), Some(session_id))
        )
        .unwrap()
        .as_deref(),
        Some(r#"{"notes":"改過的紀錄"}"#)
    );
    // 編輯紀錄的草稿會記下所屬個案，刪除個案時才清得到
    let stored_case: i64 = conn
        .query_row(
            "SELECT case_id FROM drafts WHERE kind = 'edit_session'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(stored_case, case_id);
}

#[test]
fn legacy_entries_that_are_not_usable_drafts_are_skipped() {
    let conn = database();
    let case_id = add_case(&conn, "測試甲");

    let moved = drafts::import_legacy(
        &conn,
        &[
            // 不是草稿的設定值
            entry("app-zoom-level", "1.2"),
            entry("tour_completed", "true"),
            // 個案或紀錄已不存在
            entry("editCaseForm_autosave_999", r#"{"name":"找不到"}"#),
            entry("sessionForm_autosave_999", r#"{"notes":"找不到"}"#),
            // 編號不是數字
            entry("editCaseForm_autosave_abc", "{}"),
            entry("editCaseForm_autosave_", "{}"),
            entry("editCaseForm_autosave_-1", "{}"),
            entry("sessionForm_autosave_1 OR 1=1", "{}"),
            // 內容不是 JSON
            entry("newCaseForm_autosave", "不是 JSON"),
            // 內容過大
            entry(
                &format!("editCaseForm_autosave_{case_id}"),
                &format!("\"{}\"", "x".repeat(MAX_CONTENT_BYTES)),
            ),
        ],
    )
    .unwrap();
    assert_eq!(moved, 0);
    assert_eq!(draft_count(&conn), 0);
}

#[test]
fn a_draft_already_in_the_database_is_not_replaced_by_a_legacy_one() {
    let conn = database();
    let target = Target::new("new_case", None, None);
    drafts::save(&conn, target, r#"{"name":"資料庫裡的"}"#).unwrap();

    let moved = drafts::import_legacy(
        &conn,
        &[entry("newCaseForm_autosave", r#"{"name":"舊的"}"#)],
    )
    .unwrap();
    assert_eq!(moved, 0);
    assert_eq!(
        drafts::load(&conn, target).unwrap().as_deref(),
        Some(r#"{"name":"資料庫裡的"}"#)
    );

    // 再移一次同樣的內容也不會重複
    drafts::import_legacy(&conn, &[entry("sessionForm_autosave", r#"{"notes":"一"}"#)]).unwrap();
    drafts::import_legacy(&conn, &[entry("sessionForm_autosave", r#"{"notes":"二"}"#)]).unwrap();
    assert_eq!(draft_count(&conn), 2);
    assert_eq!(
        drafts::load(&conn, Target::new("new_session", None, None))
            .unwrap()
            .as_deref(),
        Some(r#"{"notes":"一"}"#)
    );
}

#[test]
fn a_failed_import_writes_nothing() {
    let conn = database();
    // 用觸發器讓第二筆寫入失敗
    conn.execute_batch(
        "CREATE TRIGGER block_new_session BEFORE INSERT ON drafts
         WHEN NEW.kind = 'new_session'
         BEGIN SELECT RAISE(ABORT, 'blocked'); END;",
    )
    .unwrap();

    let result = drafts::import_legacy(
        &conn,
        &[
            entry("newCaseForm_autosave", r#"{"name":"新個案"}"#),
            entry("sessionForm_autosave", r#"{"notes":"新紀錄"}"#),
        ],
    );
    assert!(matches!(result, Err(DraftError::Database(_))));
    assert_eq!(draft_count(&conn), 0, "失敗時不應留下任何一筆");
    assert!(conn.is_autocommit(), "交易應該已經結束");
}

#[test]
fn draft_text_is_not_readable_in_the_database_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("TheraNotes.tndb");
    let password = format!("{:016x}{:016x}", rand_u64(), rand_u64());
    // 一段不會剛好出現在加密資料裡的標記文字
    let marker = format!("DRAFT-MARKER-{:016x}-草稿內容", rand_u64());

    {
        let conn = tndb::open(&path, &password).unwrap();
        run_migrations(&conn).unwrap();
        drafts::save(
            &conn,
            Target::new("new_case", None, None),
            &format!(r#"{{"remarks":"{marker}"}}"#),
        )
        .unwrap();
    }

    for file in std::fs::read_dir(dir.path()).unwrap() {
        let file = file.unwrap().path();
        let bytes = std::fs::read(&file).unwrap();
        let found = bytes
            .windows(marker.len())
            .any(|window| window == marker.as_bytes());
        assert!(!found, "{} 裡找得到草稿明文", file.display());
    }

    // 用密碼重新開啟才讀得到
    let conn = tndb::open(&path, &password).unwrap();
    let content = drafts::load(&conn, Target::new("new_case", None, None))
        .unwrap()
        .unwrap();
    assert!(content.contains(&marker));
}

#[test]
fn unwritten_drafts_are_saved_when_the_program_ends() {
    let conn = database();
    let case_id = add_case(&conn, "甲");
    let session = Target::new("new_session", Some(case_id), None);
    let form = Target::new("edit_case", Some(case_id), None);
    let unwritten = Unwritten::default();

    // 每個目標只留最新的一份
    unwritten.keep(session, "一".to_string()).unwrap();
    unwritten.keep(session, "一二".to_string()).unwrap();
    unwritten.keep(form, "表單".to_string()).unwrap();
    assert_eq!(draft_count(&conn), 0);

    assert_eq!(unwritten.write_all(&conn), 0);
    assert_eq!(drafts::load(&conn, session).unwrap().unwrap(), "一二");
    assert_eq!(drafts::load(&conn, form).unwrap().unwrap(), "表單");

    // 寫過就不再留著
    drafts::discard(&conn, session).unwrap();
    assert_eq!(unwritten.write_all(&conn), 0);
    assert!(drafts::load(&conn, session).unwrap().is_none());
}

#[test]
fn only_content_that_was_not_written_yet_is_kept() {
    let conn = database();
    let case_id = add_case(&conn, "甲");
    let target = Target::new("new_session", Some(case_id), None);
    let unwritten = Unwritten::default();

    // 寫入「一」的期間又打了「二」：較新的留著
    unwritten.keep(target, "一".to_string()).unwrap();
    unwritten.keep(target, "一二".to_string()).unwrap();
    unwritten.written(target, "一");
    unwritten.write_all(&conn);
    assert_eq!(drafts::load(&conn, target).unwrap().unwrap(), "一二");

    // 已經寫入的、捨棄的、換了資料庫的都不補寫
    drafts::discard(&conn, target).unwrap();
    unwritten.keep(target, "已寫入".to_string()).unwrap();
    unwritten.written(target, "已寫入");
    unwritten.write_all(&conn);
    unwritten.keep(target, "已捨棄".to_string()).unwrap();
    unwritten.forget(target);
    unwritten.write_all(&conn);
    unwritten.keep(target, "另一個資料庫".to_string()).unwrap();
    unwritten.clear();
    unwritten.write_all(&conn);
    assert_eq!(draft_count(&conn), 0);
}

#[test]
fn unwritten_drafts_follow_the_same_rules_and_report_failures() {
    let conn = database();
    let unwritten = Unwritten::default();
    assert!(matches!(
        unwritten.keep(Target::new("edit_case", None, None), String::new()),
        Err(DraftError::InvalidTarget(_))
    ));
    assert!(matches!(
        unwritten.keep(
            Target::new("new_case", None, None),
            "x".repeat(MAX_CONTENT_BYTES + 1)
        ),
        Err(DraftError::TooLarge)
    ));

    unwritten
        .keep(Target::new("new_case", None, None), "一".to_string())
        .unwrap();
    conn.execute_batch("DROP TABLE drafts").unwrap();
    assert_eq!(unwritten.write_all(&conn), 1);
}

#[test]
fn text_that_could_not_be_written_is_offered_again_but_not_to_someone_else() {
    let conn = database();
    let case_id = add_case(&conn, "甲");
    let other = add_case(&conn, "乙");
    let record = Target::new("new_session", Some(case_id), None);
    let edited = Target::new("edit_session", Some(case_id), Some(7));
    let kept = Target::new("new_session", Some(other), None);
    let unwritten = Unwritten::default();
    assert!(unwritten.is_empty());
    assert_eq!(unwritten.latest(record), None);

    // 寫入失敗後回到表單，看到的是最後輸入的內容
    unwritten.keep(record, "較新".to_string()).unwrap();
    unwritten.keep(edited, "編輯".to_string()).unwrap();
    unwritten.keep(kept, "乙的".to_string()).unwrap();
    assert_eq!(unwritten.latest(record).as_deref(), Some("較新"));
    assert!(!unwritten.is_empty());

    // 刪除後編號可能由新的紀錄或個案沿用，不可變成它的草稿
    unwritten.forget_session(7);
    assert_eq!(unwritten.latest(edited), None);
    assert!(unwritten.latest(record).is_some());
    unwritten.forget_case(case_id);
    assert_eq!(unwritten.latest(record), None);
    assert_eq!(unwritten.latest(kept).as_deref(), Some("乙的"));
}
