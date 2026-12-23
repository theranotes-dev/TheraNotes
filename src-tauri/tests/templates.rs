//! 紀錄範本的測試。

use rusqlite::{params, Connection};
use theranotes_lib::templates::{
    add, delete, list, restore, set_default, update, TemplateError, TemplateInput,
    TEMPLATE_NAME_MAX,
};

fn db() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    theranotes_lib::migrations::run_migrations(&conn).unwrap();
    conn
}

fn input(name: &str) -> TemplateInput {
    TemplateInput {
        name: name.into(),
        notes: format!("{name}的紀錄\n\n後續計畫："),
        psychologist_notes: String::new(),
    }
}

fn names(conn: &Connection) -> Vec<String> {
    list(conn)
        .unwrap()
        .templates
        .into_iter()
        .map(|template| template.name)
        .collect()
}

#[test]
fn a_new_database_starts_from_a_blank_record() {
    let saved = list(&db()).unwrap();
    assert!(saved.templates.is_empty());
    assert_eq!(saved.default_id, None);
}

#[test]
fn templates_keep_their_order_and_text() {
    let conn = db();
    let first = add(&conn, &input("一般晤談")).unwrap();
    add(&conn, &input("  初談  ")).unwrap();
    assert_eq!(names(&conn), vec!["一般晤談", "初談"]);
    // 內文原樣保存，包含換行與前後的空白
    let mut changed = input("一般晤談");
    changed.notes = "  第一行\n第二行\n".into();
    changed.psychologist_notes = "想法：".into();
    let saved = update(&conn, first.id, &changed).unwrap();
    assert_eq!(saved.notes, "  第一行\n第二行\n");
    assert_eq!(saved.psychologist_notes, "想法：");
    assert_eq!(names(&conn), vec!["一般晤談", "初談"]);
}

#[test]
fn names_are_required_and_unique() {
    let conn = db();
    let first = add(&conn, &input("初談")).unwrap();
    assert!(matches!(
        add(&conn, &input("   ")),
        Err(TemplateError::NameEmpty)
    ));
    assert!(matches!(
        add(&conn, &input(" 初談 ")),
        Err(TemplateError::NameTaken)
    ));
    assert!(matches!(
        add(&conn, &input(&"長".repeat(TEMPLATE_NAME_MAX + 1))),
        Err(TemplateError::NameTooLong)
    ));
    // 沿用自己的名稱可以儲存
    assert!(update(&conn, first.id, &input("初談")).is_ok());
    assert!(matches!(
        update(&conn, 99, &input("結案")),
        Err(TemplateError::NotFound)
    ));
}

#[test]
fn deleting_the_default_goes_back_to_blank_and_can_be_undone() {
    let conn = db();
    add(&conn, &input("甲")).unwrap();
    let second = add(&conn, &input("乙")).unwrap();
    add(&conn, &input("丙")).unwrap();
    set_default(&conn, Some(second.id)).unwrap();
    assert_eq!(list(&conn).unwrap().default_id, Some(second.id));

    let deleted = delete(&conn, second.id).unwrap();
    assert!(deleted.was_default);
    assert_eq!(names(&conn), vec!["甲", "丙"]);
    assert_eq!(list(&conn).unwrap().default_id, None);

    restore(&conn, &deleted).unwrap();
    assert_eq!(names(&conn), vec!["甲", "乙", "丙"]);
    let saved = list(&conn).unwrap();
    assert_eq!(saved.default_id, Some(second.id));
    assert_eq!(saved.templates[1], second);
}

#[test]
fn undoing_keeps_a_default_chosen_in_the_meantime() {
    let conn = db();
    let first = add(&conn, &input("甲")).unwrap();
    let second = add(&conn, &input("乙")).unwrap();
    set_default(&conn, Some(second.id)).unwrap();
    let deleted = delete(&conn, second.id).unwrap();
    set_default(&conn, Some(first.id)).unwrap();
    restore(&conn, &deleted).unwrap();
    assert_eq!(list(&conn).unwrap().default_id, Some(first.id));
}

#[test]
fn undoing_is_refused_when_the_name_is_used_again() {
    let conn = db();
    let first = add(&conn, &input("甲")).unwrap();
    let deleted = delete(&conn, first.id).unwrap();
    add(&conn, &input("甲")).unwrap();
    assert!(matches!(
        restore(&conn, &deleted),
        Err(TemplateError::NameTaken)
    ));
    assert_eq!(names(&conn), vec!["甲"]);
}

#[test]
fn a_default_that_no_longer_exists_is_ignored() {
    let conn = db();
    assert!(matches!(
        set_default(&conn, Some(5)),
        Err(TemplateError::NotFound)
    ));
    conn.execute(
        "INSERT INTO app_meta (key, value) VALUES (?1, '5')",
        params![theranotes_lib::templates::DEFAULT_TEMPLATE_KEY],
    )
    .unwrap();
    assert_eq!(list(&conn).unwrap().default_id, None);
    set_default(&conn, None).unwrap();
    assert_eq!(list(&conn).unwrap().default_id, None);
}
