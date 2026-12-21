//! 待補紀錄範圍與晤談長度設定的測試。

use rusqlite::Connection;
use theranotes_lib::preferences::{
    load, save, SchedulePreferences, PENDING_DAYS_KEY, SESSION_MINUTES_KEY,
};

fn db() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    theranotes_lib::migrations::run_migrations(&conn).unwrap();
    conn
}

#[test]
fn defaults_are_14_days_and_50_minutes() {
    let conn = db();
    assert_eq!(
        load(&conn),
        SchedulePreferences {
            pending_days: 14,
            session_minutes: 50
        }
    );
}

#[test]
fn saved_values_are_read_back_and_can_be_changed() {
    let conn = db();
    let saved = save(
        &conn,
        SchedulePreferences {
            pending_days: 7,
            session_minutes: 60,
        },
    )
    .unwrap();
    assert_eq!(saved, load(&conn));
    assert_eq!(saved.pending_days, 7);
    assert_eq!(saved.session_minutes, 60);

    save(
        &conn,
        SchedulePreferences {
            pending_days: 0,
            session_minutes: 90,
        },
    )
    .unwrap();
    assert_eq!(
        load(&conn),
        SchedulePreferences {
            pending_days: 0,
            session_minutes: 90
        }
    );
}

#[test]
fn out_of_range_values_are_clamped() {
    let conn = db();
    let saved = save(
        &conn,
        SchedulePreferences {
            pending_days: 1000,
            session_minutes: 1,
        },
    )
    .unwrap();
    assert_eq!(saved.pending_days, 90);
    assert_eq!(saved.session_minutes, 10);
}

#[test]
fn unreadable_values_fall_back_to_defaults() {
    let conn = db();
    for (key, value) in [(PENDING_DAYS_KEY, "abc"), (SESSION_MINUTES_KEY, "-5")] {
        conn.execute(
            "INSERT INTO app_meta (key, value) VALUES (?1, ?2)",
            [key, value],
        )
        .unwrap();
    }
    assert_eq!(load(&conn), SchedulePreferences::default());
}

#[test]
fn a_database_without_the_table_reads_as_defaults() {
    let conn = Connection::open_in_memory().unwrap();
    assert_eq!(load(&conn), SchedulePreferences::default());
}
