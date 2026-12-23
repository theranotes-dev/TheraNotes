//! 直接修改個案狀態的測試。

use rusqlite::{params, Connection};
use theranotes_lib::case_status::{change, restore, CaseStatusError};

const TODAY: &str = "2026-12-23";

fn db_with_case(close_date: Option<&str>) -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    theranotes_lib::migrations::run_migrations(&conn).unwrap();
    conn.execute(
        "INSERT INTO cases (client_id, name, gender, birth_date, identifier_no, case_status,
                            case_close_date, remarks)
         VALUES ('T001', '測試', '女', '1990-01-01', 'T001', '晤談中', ?1, '備註')",
        params![close_date],
    )
    .unwrap();
    conn
}

fn saved(conn: &Connection) -> (String, Option<String>, String) {
    conn.query_row(
        "SELECT case_status, case_close_date, remarks FROM cases WHERE id = 1",
        [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )
    .unwrap()
}

#[test]
fn closing_fills_in_todays_date_and_can_be_undone() {
    for empty in [None, Some("")] {
        let conn = db_with_case(empty);
        let result = change(&conn, 1, "結案", TODAY).unwrap();
        assert_eq!(result.after.close_date.as_deref(), Some(TODAY));
        assert_eq!(
            saved(&conn),
            ("結案".into(), Some(TODAY.into()), "備註".into())
        );
        restore(&conn, 1, &result.before).unwrap();
        assert_eq!(
            saved(&conn),
            ("晤談中".into(), empty.map(Into::into), "備註".into())
        );
    }
}

#[test]
fn an_existing_date_is_kept() {
    let conn = db_with_case(Some("2026-11-01"));
    change(&conn, 1, "結案", TODAY).unwrap();
    assert_eq!(saved(&conn).1.as_deref(), Some("2026-11-01"));
    // 重新開案也不清掉日期
    change(&conn, 1, "晤談中", TODAY).unwrap();
    assert_eq!(saved(&conn).1.as_deref(), Some("2026-11-01"));
}

#[test]
fn other_statuses_leave_the_date_empty() {
    let conn = db_with_case(None);
    change(&conn, 1, "轉介", TODAY).unwrap();
    assert_eq!(saved(&conn), ("轉介".into(), None, "備註".into()));
}

#[test]
fn problems_are_reported() {
    let conn = db_with_case(None);
    assert!(matches!(
        change(&conn, 1, " ", TODAY),
        Err(CaseStatusError::Invalid)
    ));
    assert!(matches!(
        change(&conn, 9, "結案", TODAY),
        Err(CaseStatusError::NotFound)
    ));
}
