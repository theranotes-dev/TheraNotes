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

mod general {
    use super::db;
    use theranotes_lib::preferences::{
        load_general, save_general, GeneralPreferences, StartPage, HIDE_HOURS_KEY, START_PAGE_KEY,
    };

    #[test]
    fn defaults_open_today_and_hide_for_12_hours() {
        let conn = db();
        assert_eq!(
            load_general(&conn),
            GeneralPreferences {
                start_page: StartPage::Today,
                show_hide_button: true,
                hide_hours: 12,
                hide_forever: false,
            }
        );
    }

    #[test]
    fn saved_values_are_read_back() {
        let conn = db();
        let wanted = GeneralPreferences {
            start_page: StartPage::Last,
            show_hide_button: false,
            hide_hours: 48,
            hide_forever: true,
        };
        assert_eq!(save_general(&conn, wanted).unwrap(), wanted);
        assert_eq!(load_general(&conn), wanted);

        let again = GeneralPreferences {
            start_page: StartPage::Cases,
            ..wanted
        };
        save_general(&conn, again).unwrap();
        assert_eq!(load_general(&conn).start_page, StartPage::Cases);
    }

    #[test]
    fn hide_hours_are_kept_between_1_and_168() {
        let conn = db();
        let saved = save_general(
            &conn,
            GeneralPreferences {
                hide_hours: 0,
                ..GeneralPreferences::default()
            },
        )
        .unwrap();
        assert_eq!(saved.hide_hours, 1);
        let saved = save_general(
            &conn,
            GeneralPreferences {
                hide_hours: 1000,
                ..GeneralPreferences::default()
            },
        )
        .unwrap();
        assert_eq!(saved.hide_hours, 168);
        assert_eq!(load_general(&conn).hide_hours, 168);
    }

    #[test]
    fn unreadable_values_fall_back_to_defaults() {
        let conn = db();
        conn.execute(
            "INSERT INTO app_meta (key, value) VALUES (?1, 'calendar'), (?2, 'soon')",
            [START_PAGE_KEY, HIDE_HOURS_KEY],
        )
        .unwrap();
        assert_eq!(load_general(&conn), GeneralPreferences::default());
    }

    #[test]
    fn json_uses_the_names_the_interface_sends() {
        let value = serde_json::to_value(GeneralPreferences::default()).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "startPage": "today",
                "showHideButton": true,
                "hideHours": 12,
                "hideForever": false
            })
        );
        let parsed: GeneralPreferences = serde_json::from_value(serde_json::json!({
            "startPage": "last",
            "showHideButton": false,
            "hideHours": 3,
            "hideForever": true
        }))
        .unwrap();
        assert_eq!(parsed.start_page, StartPage::Last);
    }
}

mod format {
    use super::db;
    use rusqlite::params;
    use theranotes_lib::preferences::{
        load_format, save_format, DateFormat, FormatPreferences, WeekStart, DATE_FORMAT_KEY,
        WEEK_START_KEY,
    };

    #[test]
    fn default_date_format_is_iso() {
        assert_eq!(load_format(&db()).date_format, DateFormat::Iso);
    }

    #[test]
    fn saved_date_format_is_read_back() {
        let conn = db();
        for wanted in [DateFormat::Roc, DateFormat::Slash, DateFormat::Iso] {
            let preferences = FormatPreferences {
                date_format: wanted,
                week_start: WeekStart::Monday,
            };
            assert_eq!(save_format(&conn, preferences).unwrap(), preferences);
            assert_eq!(load_format(&conn).date_format, wanted);
        }
    }

    #[test]
    fn unknown_value_falls_back_to_default() {
        let conn = db();
        conn.execute(
            "INSERT INTO app_meta (key, value) VALUES (?1, 'japanese')",
            params![DATE_FORMAT_KEY],
        )
        .unwrap();
        assert_eq!(load_format(&conn).date_format, DateFormat::Iso);
    }

    #[test]
    fn serialises_as_lowercase_names() {
        let json = serde_json::to_string(&FormatPreferences {
            date_format: DateFormat::Roc,
            week_start: WeekStart::Sunday,
        })
        .unwrap();
        assert_eq!(json, r#"{"dateFormat":"roc","weekStart":"sunday"}"#);
    }

    #[test]
    fn week_starts_on_monday_by_default() {
        assert_eq!(load_format(&db()).week_start, WeekStart::Monday);
    }

    #[test]
    fn saved_week_start_is_read_back_with_the_date_format() {
        let conn = db();
        let preferences = FormatPreferences {
            date_format: DateFormat::Roc,
            week_start: WeekStart::Sunday,
        };
        save_format(&conn, preferences).unwrap();
        assert_eq!(load_format(&conn), preferences);
    }

    #[test]
    fn unknown_week_start_falls_back_to_monday() {
        let conn = db();
        conn.execute(
            "INSERT INTO app_meta (key, value) VALUES (?1, 'friday')",
            params![WEEK_START_KEY],
        )
        .unwrap();
        assert_eq!(load_format(&conn).week_start, WeekStart::Monday);
    }
}
