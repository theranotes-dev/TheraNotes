//! 行事曆的個案調整與其他行程的測試。

use rusqlite::{params, Connection};
use theranotes_lib::calendar::{
    add_event, delete_event, forget_case, get_event, list_events, replace_week, update_event,
    week_appointments, AppointmentInput, CalendarError, EventException, EventInput,
};

fn db() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    theranotes_lib::migrations::run_migrations(&conn).unwrap();
    conn
}

fn add_case(conn: &Connection, client_id: &str) -> i64 {
    conn.execute(
        "INSERT INTO cases (client_id, name, gender, birth_date, identifier_no, case_status)
         VALUES (?1, ?1, '女', '1990-01-01', ?1, '晤談中')",
        params![client_id],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn row(date: &str, time: &str, status: &str) -> AppointmentInput {
    AppointmentInput {
        appointment_date: date.into(),
        appointment_time: time.into(),
        duration: 50,
        status: status.into(),
        is_from_recurring: true,
        notes: Some("調整時間：從週2 13:00 調整至週4 14:00".into()),
    }
}

fn count(conn: &Connection, case_id: i64) -> i64 {
    conn.query_row(
        "SELECT COUNT(*) FROM appointments WHERE case_id = ?1",
        params![case_id],
        |r| r.get(0),
    )
    .unwrap()
}

const MON: &str = "2026-12-14";
const SUN: &str = "2026-12-20";

#[test]
fn replacing_a_week_swaps_only_that_case_and_week() {
    let conn = db();
    let a = add_case(&conn, "T001");
    let b = add_case(&conn, "T002");
    // 上一週與另一位個案的資料不受影響
    replace_week(
        &conn,
        a,
        "2026-12-07",
        "2026-12-13",
        &[row("2026-12-08", "13:00", "cancelled")],
    )
    .unwrap();
    replace_week(
        &conn,
        b,
        MON,
        SUN,
        &[row("2026-12-15", "10:00", "scheduled")],
    )
    .unwrap();

    let first = replace_week(
        &conn,
        a,
        MON,
        SUN,
        &[row("2026-12-15", "13:00", "cancelled")],
    )
    .unwrap();
    assert!(first.is_empty());

    let moved = row("2026-12-17", "14:00", "scheduled");
    let previous = replace_week(&conn, a, MON, SUN, std::slice::from_ref(&moved)).unwrap();
    assert_eq!(previous, vec![row("2026-12-15", "13:00", "cancelled")]);
    assert_eq!(week_appointments(&conn, a, MON, SUN).unwrap(), vec![moved]);

    assert_eq!(count(&conn, a), 2);
    assert_eq!(count(&conn, b), 1);
}

#[test]
fn an_empty_replacement_restores_the_week_and_can_be_undone() {
    let conn = db();
    let a = add_case(&conn, "T001");
    let leave = row("2026-12-15", "13:00", "cancelled");
    replace_week(&conn, a, MON, SUN, std::slice::from_ref(&leave)).unwrap();

    let previous = replace_week(&conn, a, MON, SUN, &[]).unwrap();
    assert_eq!(previous, vec![leave.clone()]);
    assert_eq!(count(&conn, a), 0);

    // 復原：把換掉的資料寫回去
    replace_week(&conn, a, MON, SUN, &previous).unwrap();
    assert_eq!(week_appointments(&conn, a, MON, SUN).unwrap(), vec![leave]);
}

#[test]
fn invalid_rows_change_nothing() {
    let conn = db();
    let a = add_case(&conn, "T001");
    replace_week(
        &conn,
        a,
        MON,
        SUN,
        &[row("2026-12-15", "13:00", "cancelled")],
    )
    .unwrap();

    let outside = row("2026-12-21", "13:00", "scheduled");
    let bad_time = row("2026-12-16", "25:00", "scheduled");
    let bad_status = row("2026-12-16", "10:00", "maybe");
    let mut too_long = row("2026-12-16", "10:00", "scheduled");
    too_long.duration = 24 * 60 + 1;
    for bad in [outside, bad_time, bad_status, too_long] {
        let valid = row("2026-12-17", "14:00", "scheduled");
        assert!(matches!(
            replace_week(&conn, a, MON, SUN, &[valid, bad]),
            Err(CalendarError::AppointmentInvalid)
        ));
    }
    assert_eq!(
        week_appointments(&conn, a, MON, SUN).unwrap(),
        vec![row("2026-12-15", "13:00", "cancelled")]
    );

    assert!(matches!(
        replace_week(&conn, 999, MON, SUN, &[]),
        Err(CalendarError::NotFound)
    ));
}

#[test]
fn rows_left_by_1x_can_be_written_back() {
    let conn = db();
    let a = add_case(&conn, "T001");
    let mut legacy = row("2026-12-15", "9:00", "scheduled");
    legacy.duration = 0;
    replace_week(&conn, a, MON, SUN, &[legacy.clone()]).unwrap();
    assert_eq!(week_appointments(&conn, a, MON, SUN).unwrap(), vec![legacy]);
}

#[test]
fn deleting_a_case_clears_its_adjustments() {
    let conn = db();
    let a = add_case(&conn, "T001");
    let b = add_case(&conn, "T002");
    replace_week(
        &conn,
        a,
        MON,
        SUN,
        &[row("2026-12-15", "13:00", "cancelled")],
    )
    .unwrap();
    replace_week(
        &conn,
        b,
        MON,
        SUN,
        &[row("2026-12-15", "13:00", "cancelled")],
    )
    .unwrap();
    forget_case(&conn, a).unwrap();
    assert_eq!(count(&conn, a), 0);
    assert_eq!(count(&conn, b), 1);
}

fn event(title: &str, date: &str, repeat: &str) -> EventInput {
    EventInput {
        title: title.into(),
        event_date: date.into(),
        start_time: "13:00".into(),
        end_time: "14:00".into(),
        repeat_rule: repeat.into(),
        repeat_until: None,
        notes: None,
        exceptions: Vec::new(),
    }
}

fn moved(original: &str, date: &str, start: &str, end: &str) -> EventException {
    EventException {
        original_date: original.into(),
        event_date: date.into(),
        start_time: start.into(),
        end_time: end.into(),
    }
}

#[test]
fn events_are_cleaned_and_checked() {
    let conn = db();
    let mut input = event("  行政會議  ", "2026-12-16", "weekly");
    input.notes = Some("   ".into());
    let saved = add_event(&conn, &input).unwrap();
    assert_eq!(saved.title, "行政會議");
    assert_eq!(saved.notes, None);
    assert_eq!(saved.repeat_rule, "weekly");

    let mut bad = event(" ", "2026-12-16", "none");
    assert!(matches!(
        add_event(&conn, &bad),
        Err(CalendarError::TitleEmpty)
    ));
    bad.title = "很".repeat(61);
    assert!(matches!(
        add_event(&conn, &bad),
        Err(CalendarError::TitleTooLong)
    ));
    bad = event("會議", "2026-13-01", "none");
    assert!(matches!(
        add_event(&conn, &bad),
        Err(CalendarError::DateInvalid)
    ));
    bad = event("會議", "2026-12-16", "none");
    bad.end_time = "13:00".into();
    assert!(matches!(
        add_event(&conn, &bad),
        Err(CalendarError::TimeInvalid)
    ));
    bad = event("會議", "2026-12-16", "daily");
    assert!(matches!(
        add_event(&conn, &bad),
        Err(CalendarError::RepeatInvalid)
    ));

    // 不重複的行程不留重複的結束日
    let mut once = event("會議", "2026-12-16", "none");
    once.repeat_until = Some("2027-01-01".into());
    assert_eq!(add_event(&conn, &once).unwrap().repeat_until, None);
}

#[test]
fn listing_finds_events_and_series_that_reach_the_range() {
    let conn = db();
    let inside = add_event(&conn, &event("當週", "2026-12-16", "none")).unwrap();
    add_event(&conn, &event("上週", "2026-12-09", "none")).unwrap();
    add_event(&conn, &event("下週", "2026-12-21", "weekly")).unwrap();
    let weekly = add_event(&conn, &event("每週", "2026-11-04", "weekly")).unwrap();
    let mut ended = event("已結束", "2026-11-04", "weekly");
    ended.repeat_until = Some("2026-12-01".into());
    add_event(&conn, &ended).unwrap();
    let mut until = event("到月底", "2026-11-05", "monthly");
    until.repeat_until = Some("2026-12-31".into());
    let monthly = add_event(&conn, &until).unwrap();

    let ids: Vec<i64> = list_events(&conn, MON, SUN)
        .unwrap()
        .iter()
        .map(|e| e.id)
        .collect();
    assert_eq!(ids, vec![weekly.id, monthly.id, inside.id]);
}

#[test]
fn events_can_be_updated_and_deleted() {
    let conn = db();
    let saved = add_event(&conn, &event("會議", "2026-12-16", "none")).unwrap();
    let updated =
        update_event(&conn, saved.id, &event("團體督導", "2026-12-18", "weekly")).unwrap();
    assert_eq!(updated.title, "團體督導");
    assert_eq!(updated.event_date, "2026-12-18");

    let removed = delete_event(&conn, saved.id).unwrap();
    assert_eq!(removed, updated);
    assert!(matches!(
        get_event(&conn, saved.id),
        Err(CalendarError::NotFound)
    ));
    assert!(matches!(
        delete_event(&conn, saved.id),
        Err(CalendarError::NotFound)
    ));
    assert!(matches!(
        update_event(&conn, saved.id, &event("會議", "2026-12-16", "none")),
        Err(CalendarError::NotFound)
    ));
}

#[test]
fn a_single_occurrence_can_move_and_everything_can_be_undone() {
    let conn = db();
    let saved = add_event(&conn, &event("團體督導", "2026-12-04", "weekly")).unwrap();
    assert!(saved.exceptions.is_empty());

    let mut input = event("團體督導", "2026-12-04", "weekly");
    input.exceptions = vec![
        moved("2026-12-18", "2026-12-17", "17:00", "18:00"),
        moved("2026-12-11", "2026-12-11", "15:00", "16:00"),
    ];
    let updated = update_event(&conn, saved.id, &input).unwrap();
    assert_eq!(updated.exceptions.len(), 2);
    assert_eq!(updated.exceptions[0].original_date, "2026-12-11");
    assert_eq!(list_events(&conn, MON, SUN).unwrap(), vec![updated.clone()]);

    // 刪除時一併清掉，用刪掉的內容重新建立就完全相同
    let removed = delete_event(&conn, saved.id).unwrap();
    assert_eq!(removed, updated);
    let left: i64 = conn
        .query_row("SELECT COUNT(*) FROM event_exceptions", [], |r| r.get(0))
        .unwrap();
    assert_eq!(left, 0);
    let again = add_event(
        &conn,
        &EventInput {
            title: removed.title,
            event_date: removed.event_date,
            start_time: removed.start_time,
            end_time: removed.end_time,
            repeat_rule: removed.repeat_rule,
            repeat_until: removed.repeat_until,
            notes: removed.notes,
            exceptions: removed.exceptions,
        },
    )
    .unwrap();
    assert_eq!(again.exceptions, updated.exceptions);
}

#[test]
fn listing_finds_series_moved_into_the_range() {
    let conn = db();
    // 重複到上週就結束，但最後一次改到這週
    let mut input = event("督導", "2026-12-04", "weekly");
    input.repeat_until = Some("2026-12-11".into());
    input.exceptions = vec![moved("2026-12-11", "2026-12-14", "10:00", "11:00")];
    let saved = add_event(&conn, &input).unwrap();
    assert_eq!(list_events(&conn, MON, SUN).unwrap(), vec![saved]);
    assert!(list_events(&conn, "2026-12-21", "2026-12-27")
        .unwrap()
        .is_empty());
}

#[test]
fn single_changes_are_checked_and_saved_together_with_the_event() {
    let conn = db();
    let mut good = event("督導", "2026-12-04", "weekly");
    good.exceptions = vec![moved("2026-12-11", "2026-12-12", "10:00", "11:00")];
    let saved = add_event(&conn, &good).unwrap();

    let mut bad = good.clone();
    bad.title = "不應該存入".into();
    bad.exceptions = vec![moved("2026-12-11", "2026-12-12", "11:00", "10:00")];
    assert!(matches!(
        update_event(&conn, saved.id, &bad),
        Err(CalendarError::TimeInvalid)
    ));
    bad.exceptions = vec![
        moved("2026-12-11", "2026-12-12", "10:00", "11:00"),
        moved("2026-12-11", "2026-12-13", "10:00", "11:00"),
    ];
    assert!(matches!(
        update_event(&conn, saved.id, &bad),
        Err(CalendarError::DateInvalid)
    ));
    assert_eq!(get_event(&conn, saved.id).unwrap(), saved);

    // 改成不重複後就沒有單次的調整
    let mut once = good.clone();
    once.repeat_rule = "none".into();
    assert!(update_event(&conn, saved.id, &once)
        .unwrap()
        .exceptions
        .is_empty());
}
