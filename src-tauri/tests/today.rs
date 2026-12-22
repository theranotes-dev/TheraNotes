//! 今日頁資料查詢的測試。

use rusqlite::{params, Connection};
use theranotes_lib::today::{dismiss, forget_case, load, restore};

fn db() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    theranotes_lib::migrations::run_migrations(&conn).unwrap();
    conn
}

fn add_case(conn: &Connection, client_id: &str) -> i64 {
    conn.execute(
        "INSERT INTO cases (client_id, name, gender, birth_date, identifier_no, case_status)
         VALUES (?1, ?1, '女', '1990-01-01', ?1, '進行中')",
        params![client_id],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn add_session(conn: &Connection, case_id: i64, date: &str, time: Option<&str>) {
    conn.execute(
        "INSERT INTO sessions (case_id, session_date, session_time) VALUES (?1, ?2, ?3)",
        params![case_id, date, time],
    )
    .unwrap();
}

#[test]
fn sessions_are_limited_to_the_range_and_ordered() {
    let conn = db();
    let a = add_case(&conn, "T001");
    let b = add_case(&conn, "T002");
    add_session(&conn, a, "2026-12-06", Some("09:00")); // 範圍之前
    add_session(&conn, b, "2026-12-19", Some("14:00"));
    add_session(&conn, a, "2026-12-19", Some("09:10"));
    add_session(&conn, a, "2026-12-07", None);
    add_session(&conn, a, "2027-01-03", Some("09:00")); // 範圍之後

    let data = load(&conn, "2026-12-07", "2027-01-02", "2026-12-19").unwrap();
    let seen: Vec<_> = data
        .sessions
        .iter()
        .map(|s| {
            (
                s.case_id,
                s.session_date.as_str(),
                s.session_time.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        vec![
            (a, "2026-12-07", None),
            (a, "2026-12-19", Some("09:10")),
            (b, "2026-12-19", Some("14:00")),
        ]
    );
}

#[test]
fn counts_only_include_sessions_before_today() {
    let conn = db();
    let a = add_case(&conn, "T001");
    let b = add_case(&conn, "T002");
    add_case(&conn, "T003"); // 沒有紀錄的個案不出現
    add_session(&conn, a, "2026-11-01", None);
    add_session(&conn, a, "2026-12-12", None);
    add_session(&conn, a, "2026-12-19", None); // 今天的不算
    add_session(&conn, b, "2026-12-18", None);

    let data = load(&conn, "2026-12-07", "2027-01-02", "2026-12-19").unwrap();
    let counts: Vec<_> = data
        .counts_before_today
        .iter()
        .map(|c| (c.case_id, c.count))
        .collect();
    assert_eq!(counts, vec![(a, 2), (b, 1)]);
}

#[test]
fn dismissing_twice_updates_the_deadline() {
    let conn = db();
    let a = add_case(&conn, "T001");
    dismiss(&conn, a, "2026-12-19", Some("2026-12-19T23:00")).unwrap();
    dismiss(&conn, a, "2026-12-19", Some("2026-12-20T08:00")).unwrap();
    dismiss(&conn, a, "2026-12-17", None).unwrap();
    dismiss(&conn, a, "2026-11-01", None).unwrap(); // 範圍之前，不回傳

    let data = load(&conn, "2026-12-07", "2027-01-02", "2026-12-19").unwrap();
    let seen: Vec<_> = data
        .dismissals
        .iter()
        .map(|d| (d.session_date.as_str(), d.hidden_until.as_deref()))
        .collect();
    assert_eq!(
        seen,
        vec![
            ("2026-12-17", None),
            ("2026-12-19", Some("2026-12-20T08:00")),
        ]
    );
}

#[test]
fn forgetting_a_case_removes_only_its_dismissals() {
    let conn = db();
    let a = add_case(&conn, "T001");
    let b = add_case(&conn, "T002");
    dismiss(&conn, a, "2026-12-19", None).unwrap();
    dismiss(&conn, b, "2026-12-19", None).unwrap();
    forget_case(&conn, a).unwrap();

    let data = load(&conn, "2026-12-07", "2027-01-02", "2026-12-19").unwrap();
    assert_eq!(data.dismissals.len(), 1);
    assert_eq!(data.dismissals[0].case_id, b);
}

#[test]
fn restoring_brings_back_only_that_record() {
    let conn = db();
    let a = add_case(&conn, "T001");
    let b = add_case(&conn, "T002");
    dismiss(&conn, a, "2026-12-18", None).unwrap();
    dismiss(&conn, a, "2026-12-19", None).unwrap();
    dismiss(&conn, b, "2026-12-19", None).unwrap();
    restore(&conn, a, "2026-12-19").unwrap();

    let data = load(&conn, "2026-12-07", "2027-01-02", "2026-12-19").unwrap();
    let seen: Vec<_> = data
        .dismissals
        .iter()
        .map(|d| (d.case_id, d.session_date.as_str()))
        .collect();
    assert_eq!(seen, vec![(a, "2026-12-18"), (b, "2026-12-19")]);
}
