//! 搜尋諮商紀錄的測試。內容都是虛構的。

use rusqlite::{params, Connection};
use theranotes_lib::search::{record_tags, records, DateQuery, Part, TimeSpan, When, MAX_HITS};

fn db() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    theranotes_lib::migrations::run_migrations(&conn).unwrap();
    conn.execute_batch(
        "INSERT INTO cases (id, client_id, name) VALUES (1, 'T001', '測試甲'), (2, 'T002', '測試乙');",
    )
    .unwrap();
    conn
}

struct Record<'a> {
    case_id: i64,
    date: &'a str,
    title: &'a str,
    notes: Option<&'a str>,
    tags: Option<&'a str>,
    private: Option<&'a str>,
}

const EMPTY: Record = Record {
    case_id: 1,
    date: "2026-12-05",
    title: "初談",
    notes: None,
    tags: None,
    private: None,
};

fn add(conn: &Connection, record: Record) -> i64 {
    conn.execute(
        "INSERT INTO sessions (case_id, session_date, title, notes, session_tags, psychologist_notes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            record.case_id,
            record.date,
            record.title,
            record.notes,
            record.tags,
            record.private
        ],
    )
    .unwrap();
    conn.last_insert_rowid()
}

#[test]
fn every_part_of_a_record_is_searched_and_the_newest_comes_first() {
    let conn = db();
    let notes = add(
        &conn,
        Record {
            notes: Some("延續睡眠議題。"),
            ..EMPTY
        },
    );
    let private = add(
        &conn,
        Record {
            case_id: 2,
            date: "2026-11-20",
            private: Some("下次確認睡眠中斷的時間。"),
            ..EMPTY
        },
    );
    let title = add(
        &conn,
        Record {
            date: "2026-12-19",
            title: "睡眠討論",
            notes: Some("也提到睡眠。"),
            ..EMPTY
        },
    );
    let tags = add(
        &conn,
        Record {
            date: "2026-12-12",
            tags: Some("#家庭 #睡眠"),
            ..EMPTY
        },
    );
    add(
        &conn,
        Record {
            notes: Some("沒有提到。"),
            ..EMPTY
        },
    );

    let found = records(&conn, " 睡眠 ", None).unwrap();
    let seen: Vec<_> = found.hits.iter().map(|hit| (hit.id, hit.part)).collect();
    assert_eq!(
        seen,
        [
            (title, Part::Title),
            (tags, Part::Tags),
            (notes, Part::Notes),
            (private, Part::Private),
        ]
    );
    assert_eq!(found.total, 4);
    assert_eq!(found.hits[3].case_name, "測試乙");

    // 以 # 開頭只找標籤
    let tagged = records(&conn, "#睡眠", None).unwrap();
    assert_eq!(tagged.hits.len(), 1);
    assert_eq!(tagged.hits[0].id, tags);
    assert_eq!(record_tags(&conn).unwrap(), ["#家庭 #睡眠"]);
}

#[test]
fn the_snippet_shows_what_is_around_the_match() {
    let conn = db();
    add(
        &conn,
        Record {
            notes: Some("個案談到近期工作交接帶來的壓力，\n\n睡眠較前兩週穩定。"),
            ..EMPTY
        },
    );
    let hit = &records(&conn, "睡眠", None).unwrap().hits[0];
    assert_eq!(hit.snippet.before, "⋯期工作交接帶來的壓力， ");
    assert_eq!(hit.snippet.hit, "睡眠");
    assert_eq!(hit.snippet.after, "較前兩週穩定。");

    // 跨行的句子也找得到，搜尋文字裡的空白多寡不影響
    assert_eq!(records(&conn, "壓力，  睡眠", None).unwrap().total, 1);
}

#[test]
fn letters_match_in_either_case_and_symbols_are_plain_text() {
    let conn = db();
    add(
        &conn,
        Record {
            notes: Some("完成 BDI-II 量表，進度 50%_done。"),
            ..EMPTY
        },
    );
    assert_eq!(
        records(&conn, "bdi-ii", None).unwrap().hits[0].snippet.hit,
        "BDI-II"
    );
    assert_eq!(records(&conn, "50%_", None).unwrap().total, 1);
    assert_eq!(records(&conn, "5_%", None).unwrap().total, 0);
    for nothing in ["", "   ", "#", "##"] {
        assert_eq!(records(&conn, nothing, None).unwrap().total, 0);
    }
}

#[test]
fn a_long_result_is_cut_but_counted() {
    let conn = db();
    for _ in 0..MAX_HITS + 3 {
        add(
            &conn,
            Record {
                notes: Some("睡眠"),
                ..EMPTY
            },
        );
    }
    let found = records(&conn, "睡眠", None).unwrap();
    assert_eq!((found.total, found.hits.len()), (MAX_HITS + 3, MAX_HITS));
}

#[test]
fn records_are_found_by_date_and_time() {
    let conn = db();
    let at = |case_id, date, time: Option<&str>, title, notes| {
        let id = add(
            &conn,
            Record {
                case_id,
                date,
                title,
                notes: Some(notes),
                ..EMPTY
            },
        );
        conn.execute(
            "UPDATE sessions SET session_time = ?1 WHERE id = ?2",
            params![time, id],
        )
        .unwrap();
        id
    };
    let last_year = at(1, "2025-12-25", Some("14:00"), "初談", "談到工作。");
    let first = at(1, "2026-12-25", Some("14:00"), "第二次", "談到睡眠。");
    let second = at(2, "2026-12-25", Some("16:30:00"), "初談", "談到家庭。");
    let untimed = at(2, "2026-12-01", None, "電話", "確認時間。");
    let written = at(
        1,
        "2026-11-20",
        Some("10:00"),
        "第一次",
        "約定 12/25 再談。",
    );

    let christmas = DateQuery {
        year: None,
        month: 12,
        day: Some(25),
    };
    let ids = |query: &str, when: When| -> Vec<(i64, Part)> {
        let found = records(&conn, query, Some(&when)).unwrap();
        assert_eq!(found.total, found.hits.len());
        found.hits.iter().map(|hit| (hit.id, hit.part)).collect()
    };
    let on = |date: DateQuery, text: &str| When {
        date: Some(date),
        times: None,
        text: text.into(),
    };

    // 沒有寫年份時每一年都找；內容寫著 12/25 的也列出
    assert_eq!(
        ids("12/25", on(christmas, "")),
        [
            (second, Part::When),
            (first, Part::When),
            (written, Part::Notes),
            (last_year, Part::When),
        ]
    );
    let this_year = DateQuery {
        year: Some(2026),
        ..christmas
    };
    assert_eq!(
        ids("2026/12/25 睡眠", on(this_year, "睡眠")),
        [(first, Part::Notes)]
    );
    // 其餘的文字也可以是個案的姓名或代號
    assert_eq!(
        ids("測試乙 12/25", on(christmas, "測試乙")),
        [(second, Part::Name)]
    );
    assert_eq!(
        ids("t001 2026/12/25", on(this_year, "t001")),
        [(first, Part::Name)]
    );
    let december = DateQuery {
        year: Some(2026),
        month: 12,
        day: None,
    };
    assert_eq!(
        ids("2026/12", on(december, "")),
        [
            (second, Part::When),
            (first, Part::When),
            (untimed, Part::When)
        ]
    );

    // 14:00 開始、50 分鐘的晤談，14:49 還在進行，14:50 已結束；沒有填時間的不列
    let minute = |at: u32| When {
        date: Some(this_year),
        times: Some(vec![TimeSpan {
            from: at,
            to: at + 1,
        }]),
        text: String::new(),
    };
    assert_eq!(ids("x", minute(14 * 60 + 49)), [(first, Part::When)]);
    assert_eq!(ids("x", minute(14 * 60 + 50)), []);
    let hit = &records(&conn, "x", Some(&minute(16 * 60 + 30)))
        .unwrap()
        .hits[0];
    assert_eq!((hit.id, hit.by_date, hit.by_time), (second, true, true));
    assert_eq!(hit.time.as_deref(), Some("16:30:00"));

    // 找標籤時不看日期
    assert_eq!(ids("#12/25", on(christmas, "")), []);
}
