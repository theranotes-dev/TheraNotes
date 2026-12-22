//! 搜尋諮商紀錄的測試。內容都是虛構的。

use rusqlite::{params, Connection};
use theranotes_lib::search::{record_tags, records, Part, MAX_HITS};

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

    let found = records(&conn, " 睡眠 ").unwrap();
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
    let tagged = records(&conn, "#睡眠").unwrap();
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
    let hit = &records(&conn, "睡眠").unwrap().hits[0];
    assert_eq!(hit.snippet.before, "⋯期工作交接帶來的壓力， ");
    assert_eq!(hit.snippet.hit, "睡眠");
    assert_eq!(hit.snippet.after, "較前兩週穩定。");

    // 跨行的句子也找得到，搜尋文字裡的空白多寡不影響
    assert_eq!(records(&conn, "壓力，  睡眠").unwrap().total, 1);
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
        records(&conn, "bdi-ii").unwrap().hits[0].snippet.hit,
        "BDI-II"
    );
    assert_eq!(records(&conn, "50%_").unwrap().total, 1);
    assert_eq!(records(&conn, "5_%").unwrap().total, 0);
    for nothing in ["", "   ", "#", "##"] {
        assert_eq!(records(&conn, nothing).unwrap().total, 0);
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
    let found = records(&conn, "睡眠").unwrap();
    assert_eq!((found.total, found.hits.len()), (MAX_HITS + 3, MAX_HITS));
}
