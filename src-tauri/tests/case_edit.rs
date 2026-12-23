//! 點選資料直接修改，以及每位個案的欄位選擇。

use rusqlite::{params, Connection};
use serde_json::{json, Value};
use theranotes_lib::case_edit::{save, CaseEditError, Fields};
use theranotes_lib::case_fields;

fn db() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    theranotes_lib::migrations::run_migrations(&conn).unwrap();
    for (client_id, name) in [("T001", "測試甲"), ("T002", "測試乙")] {
        conn.execute(
            "INSERT INTO cases (client_id, name, gender, birth_date, identifier_no, case_status,
                                phone, remarks, recurr_day_of_week, recurr_start_time)
             VALUES (?1, ?2, '女', '1990-01-01', '', '晤談中', '0900-000-001', '備註', 3, '14:00')",
            params![client_id, name],
        )
        .unwrap();
    }
    conn
}

fn fields(value: Value) -> Fields {
    serde_json::from_value(value).unwrap()
}

/// 個案的每一個欄位
fn row(conn: &Connection, id: i64) -> Vec<rusqlite::types::Value> {
    conn.query_row("SELECT * FROM cases WHERE id = ?1", params![id], |row| {
        (0..row.as_ref().column_count())
            .map(|index| row.get(index))
            .collect()
    })
    .unwrap()
}

#[test]
fn only_the_given_field_changes_and_undo_restores_it() {
    let conn = db();
    let (first, second) = (row(&conn, 1), row(&conn, 2));
    let before = save(&conn, 1, &fields(json!({ "phone": "0900-000-999" }))).unwrap();
    assert_eq!(before, fields(json!({ "phone": "0900-000-001" })));
    let after = row(&conn, 1);
    assert_eq!(first.iter().zip(&after).filter(|(a, b)| a != b).count(), 1);
    assert_eq!(row(&conn, 2), second, "其他個案不變");
    save(&conn, 1, &before).unwrap();
    assert_eq!(row(&conn, 1), first);
}

#[test]
fn the_regular_time_is_saved_and_undone_together() {
    let conn = db();
    let first = row(&conn, 1);
    let change = json!({
        "recurr_day_of_week": null, "recurr_start_time": null, "recurr_interval_weeks": 1,
        "recurr_anchor_date": null, "is_flexible_time": 1
    });
    let before = save(&conn, 1, &fields(change)).unwrap();
    assert_eq!(before["recurr_day_of_week"], json!(3));
    save(&conn, 1, &before).unwrap();
    assert_eq!(row(&conn, 1), first);
}

#[test]
fn emptied_fields_can_still_be_read() {
    let conn = db();
    save(
        &conn,
        1,
        &fields(json!({ "gender": null, "remarks": null })),
    )
    .unwrap();
    let (gender, remarks): (String, Option<String>) = conn
        .query_row(
            "SELECT gender, remarks FROM cases WHERE id = 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!((gender.as_str(), remarks), ("", None));
}

#[test]
fn required_fields_and_taken_codes_are_refused() {
    let conn = db();
    let first = row(&conn, 1);
    let refused = |value: Value| save(&conn, 1, &fields(value)).unwrap_err();
    assert!(matches!(
        refused(json!({ "name": " " })),
        CaseEditError::NameEmpty
    ));
    assert!(matches!(
        refused(json!({ "client_id": "" })),
        CaseEditError::ClientIdEmpty
    ));
    assert!(matches!(
        refused(json!({ "client_id": "T002" })),
        CaseEditError::ClientIdTaken
    ));
    assert_eq!(row(&conn, 1), first);
    // 自己原本的代號可以照存
    save(&conn, 1, &fields(json!({ "client_id": "T001" }))).unwrap();
}

#[test]
fn unknown_fields_and_wrong_types_are_refused() {
    let conn = db();
    let first = row(&conn, 1);
    for value in [
        json!({ "id": 9 }),
        json!({ "case_status": "結案" }),
        json!({ "leave_count": 3 }),
        json!({ "remarks = '' --": "x" }),
        json!({ "is_recorded": "1" }),
        json!({ "recurr_day_of_week": 8 }),
        json!({ "phone": 1 }),
        json!({ "remarks": "改了", "name": null }),
    ] {
        assert!(
            matches!(
                save(&conn, 1, &fields(value.clone())),
                Err(CaseEditError::Invalid(_))
            ),
            "{value}"
        );
    }
    assert_eq!(row(&conn, 1), first);
    assert!(matches!(
        save(&conn, 99, &fields(json!({ "remarks": "x" }))),
        Err(CaseEditError::NotFound)
    ));
}

#[test]
fn field_choices_belong_to_one_client() {
    let conn = db();
    let choices = |pairs: &[(&str, bool)]| -> case_fields::Choices {
        pairs
            .iter()
            .map(|(field, on)| (field.to_string(), *on))
            .collect()
    };
    assert!(case_fields::list(&conn, 1).unwrap().is_empty());
    let first = choices(&[("occupation", true), ("email", false)]);
    assert!(case_fields::save(&conn, 1, &first).unwrap());
    assert_eq!(case_fields::list(&conn, 1).unwrap(), first);
    assert!(case_fields::list(&conn, 2).unwrap().is_empty());

    // 再存一次是整份換掉；空的就是恢復預設
    let second = choices(&[("remarks", false)]);
    case_fields::save(&conn, 1, &second).unwrap();
    assert_eq!(case_fields::list(&conn, 1).unwrap(), second);
    case_fields::save(&conn, 2, &first).unwrap();
    case_fields::forget_case(&conn, 1).unwrap();
    assert!(case_fields::list(&conn, 1).unwrap().is_empty());
    assert_eq!(case_fields::list(&conn, 2).unwrap(), first);

    assert!(!case_fields::save(&conn, 99, &first).unwrap(), "個案不存在");
}

#[test]
fn undo_does_not_bring_back_a_genogram_whose_file_is_gone() {
    let conn = db();
    conn.execute_batch(
        "INSERT INTO attachments (id, case_id, file_name, size, sha256, data)
         VALUES (5, 1, '家庭圖.png', 1, '', x'00')",
    )
    .unwrap();
    let genogram = |text: &str| fields(json!({ "family_genogram": text }));
    save(&conn, 1, &genogram("attachment:5/家庭圖.png")).unwrap();
    let before = save(&conn, 1, &fields(json!({ "family_genogram": null }))).unwrap();
    // 其他個案的附件不能用
    assert!(matches!(
        save(&conn, 2, &before),
        Err(CaseEditError::AttachmentMissing)
    ));
    conn.execute("DELETE FROM attachments", []).unwrap();
    assert!(matches!(
        save(&conn, 1, &before),
        Err(CaseEditError::AttachmentMissing)
    ));
    // 舊版的檔案路徑照舊
    save(&conn, 1, &genogram("attachments/家庭圖.png")).unwrap();
}
