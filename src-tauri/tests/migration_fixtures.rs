//! 資料遷移測試：拿各個舊版結構的資料庫升級到最新版，確認資料一筆都沒有少、內容沒有被改動。
//!
//! 使用者的諮商紀錄是 TheraNotes 最重要的東西，所以這組測試是 CI 的必要檢查。
//!
//! 測試資料在 `tests/fixtures/`（全部是假資料）：
//! - `schema_v0_legacy.sql`：最早期、還沒有版本追蹤的資料庫
//! - `schema_vN.sql`：schema 版本 N 的資料庫，每個版本一份
//! - `encrypted_vN.db`：用 SQLCipher 加密的實際資料庫檔，密碼見 `FIXTURE_PASSWORD`
//!
//! 這些檔案是「當時的資料庫長什麼樣子」的紀錄，加入之後就不應該再修改。
//! 新增遷移時怎麼補上新的測試資料，見 `tests/fixtures/README.md`。

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::types::Value;
use rusqlite::Connection;
use theranotes_lib::migrations::{
    get_db_version, run_migrations, run_migrations_until, CURRENT_SCHEMA_VERSION, SCHEMA_VERSIONS,
};

const FIXTURE_PASSWORD: &str = "theranotes-test-fixture";

/// 一列資料：欄位名稱 → 值
type Row = BTreeMap<String, Value>;
/// 整個資料庫：資料表名稱 → 依主鍵排序的每一列
type Snapshot = BTreeMap<String, Vec<Row>>;

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn load_sql_fixture(name: &str) -> Connection {
    let path = fixtures_dir().join(name);
    let sql = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("讀不到測試資料 {}: {}", path.display(), e));
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(&sql)
        .unwrap_or_else(|e| panic!("載入測試資料 {} 失敗: {}", name, e));
    conn
}

fn user_tables(conn: &Connection) -> Vec<String> {
    conn.prepare(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
    )
    .unwrap()
    .query_map([], |row| row.get(0))
    .unwrap()
    .collect::<Result<_, _>>()
    .unwrap()
}

fn columns(conn: &Connection, table: &str) -> Vec<String> {
    conn.prepare(&format!(
        "SELECT name FROM pragma_table_info('{}') ORDER BY cid",
        table
    ))
    .unwrap()
    .query_map([], |row| row.get(0))
    .unwrap()
    .collect::<Result<_, _>>()
    .unwrap()
}

/// 欄位的名稱、型別、是否必填與預設值
type Column = (String, String, bool, Option<String>);

/// 每個資料表有哪些欄位
fn schema(conn: &Connection) -> BTreeMap<String, Vec<Column>> {
    user_tables(conn)
        .into_iter()
        .map(|table| {
            let mut cols: Vec<Column> = conn
                .prepare(&format!(
                    "SELECT name, type, \"notnull\", dflt_value FROM pragma_table_info('{}')",
                    table
                ))
                .unwrap()
                .query_map([], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
                })
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap();
            // 欄位順序會因為「一開始就建立」或「後來才加上」而不同，比較時不看順序
            cols.sort();
            (table, cols)
        })
        .collect()
}

fn snapshot(conn: &Connection) -> Snapshot {
    user_tables(conn)
        .into_iter()
        .map(|table| {
            let cols = columns(conn, &table);
            let mut stmt = conn
                .prepare(&format!("SELECT * FROM {} ORDER BY id", table))
                .unwrap();
            let rows = stmt
                .query_map([], |row| {
                    cols.iter()
                        .enumerate()
                        .map(|(i, col)| Ok((col.clone(), row.get::<_, Value>(i)?)))
                        .collect::<Result<Row, _>>()
                })
                .unwrap()
                .collect::<Result<Vec<_>, _>>()
                .unwrap();
            (table, rows)
        })
        .collect()
}

/// 升級前的每個資料表、每一列、每個欄位，升級後都必須原封不動地存在。
/// 升級可以新增資料表與欄位，但不能刪除或改動既有的資料。
fn assert_data_preserved(before: &Snapshot, after: &Snapshot, context: &str) {
    for (table, rows_before) in before {
        let rows_after = after
            .get(table)
            .unwrap_or_else(|| panic!("{}: 資料表 {} 在升級後不見了", context, table));
        assert_eq!(
            rows_before.len(),
            rows_after.len(),
            "{}: 資料表 {} 的筆數在升級後改變了",
            context,
            table
        );
        for (row_before, row_after) in rows_before.iter().zip(rows_after) {
            for (col, value) in row_before {
                let value_after = row_after
                    .get(col)
                    .unwrap_or_else(|| panic!("{}: {}.{} 欄位在升級後不見了", context, table, col));
                assert_eq!(
                    value,
                    value_after,
                    "{}: {}.{}（id = {:?}）的內容在升級後改變了",
                    context,
                    table,
                    col,
                    row_before.get("id")
                );
            }
        }
    }
}

fn assert_healthy(conn: &Connection, context: &str) {
    let integrity: String = conn
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .unwrap();
    assert_eq!(integrity, "ok", "{}: 資料庫完整性檢查沒有通過", context);

    let broken_references: i64 = conn
        .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(broken_references, 0, "{}: 有紀錄指向不存在的個案", context);
}

fn fresh_database() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    run_migrations(&conn).unwrap();
    conn
}

/// 升級一份測試資料並做完整檢查，回傳升級前後的內容供個別測試進一步驗證
fn upgrade_and_check(fixture: &str) -> (Snapshot, Snapshot) {
    let conn = load_sql_fixture(fixture);
    let before = snapshot(&conn);
    assert!(
        before.values().any(|rows| !rows.is_empty()),
        "{}: 測試資料是空的",
        fixture
    );

    run_migrations(&conn).unwrap_or_else(|e| panic!("{}: 升級失敗: {}", fixture, e));

    assert_eq!(
        get_db_version(&conn).unwrap(),
        CURRENT_SCHEMA_VERSION,
        "{}: 升級後的版本不是最新版",
        fixture
    );
    let after = snapshot(&conn);
    assert_data_preserved(&before, &after, fixture);
    assert_healthy(&conn, fixture);
    assert_eq!(
        schema(&conn),
        schema(&fresh_database()),
        "{}: 升級後的資料庫結構與全新安裝的不同",
        fixture
    );

    // 再執行一次不應該有任何變化
    run_migrations(&conn).unwrap();
    assert_eq!(
        snapshot(&conn),
        after,
        "{}: 重複執行遷移改動了資料",
        fixture
    );

    (before, after)
}

fn text(value: &str) -> Value {
    Value::Text(value.to_string())
}

/// 每個 schema 版本都必須有一份測試資料。
/// 新增遷移（調高 CURRENT_SCHEMA_VERSION）卻沒有補上測試資料時，這個測試會失敗。
#[test]
fn every_schema_version_has_a_fixture() {
    for &version in SCHEMA_VERSIONS {
        let path = fixtures_dir().join(format!("schema_v{}.sql", version));
        assert!(
            path.exists(),
            "缺少 schema 版本 {} 的測試資料：{}\n新增遷移時請一併補上，步驟見 tests/fixtures/README.md",
            version,
            path.display()
        );
        let conn = load_sql_fixture(&format!("schema_v{}.sql", version));
        assert_eq!(
            get_db_version(&conn).unwrap(),
            version,
            "schema_v{}.sql 裡的 user_version 不是 {}",
            version,
            version
        );
    }
    let encrypted = fixtures_dir().join(format!("encrypted_v{}.db", CURRENT_SCHEMA_VERSION));
    assert!(
        encrypted.exists(),
        "缺少最新版的加密測試資料庫：{}",
        encrypted.display()
    );
}

/// 最新版的測試資料必須與全新安裝的資料庫結構相同，確保測試資料沒有過期
#[test]
fn latest_fixture_matches_a_fresh_database() {
    let conn = load_sql_fixture(&format!("schema_v{}.sql", CURRENT_SCHEMA_VERSION));
    assert_eq!(schema(&conn), schema(&fresh_database()));
}

#[test]
fn every_version_upgrades_without_losing_data() {
    for &version in SCHEMA_VERSIONS {
        let fixture = format!("schema_v{}.sql", version);
        let (before, after) = upgrade_and_check(&fixture);

        // 三個個案、三筆晤談紀錄，每個版本都一樣
        assert_eq!(before["cases"].len(), 3, "{}", fixture);
        assert_eq!(after["cases"].len(), 3, "{}", fixture);
        assert_eq!(after["sessions"].len(), 3, "{}", fixture);
    }
}

/// 升級中途失敗時，資料庫必須回到升級前的樣子：資料、結構、版本號都不變，之後可以再升級。
#[test]
fn a_failure_at_any_step_leaves_the_database_as_it_was() {
    let mut fixtures = vec!["schema_v0_legacy.sql".to_string()];
    fixtures.extend(
        SCHEMA_VERSIONS
            .iter()
            .filter(|&&v| v < CURRENT_SCHEMA_VERSION)
            .map(|v| format!("schema_v{v}.sql")),
    );
    for fixture in fixtures {
        let conn = load_sql_fixture(&fixture);
        let version_before = get_db_version(&conn).unwrap();
        let (data_before, schema_before) = (snapshot(&conn), schema(&conn));

        for &step in SCHEMA_VERSIONS.iter().filter(|&&v| v > version_before) {
            let context = format!("{fixture}，在版本 {step} 之後失敗");
            assert!(
                run_migrations_until(&conn, Some(step)).is_err(),
                "{context}"
            );
            assert_eq!(get_db_version(&conn).unwrap(), version_before, "{context}");
            assert_eq!(snapshot(&conn), data_before, "{context}");
            assert_eq!(schema(&conn), schema_before, "{context}");
            assert_healthy(&conn, &context);
        }

        // 失敗過的資料庫之後仍可正常升級
        run_migrations(&conn).unwrap();
        assert_eq!(get_db_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);
        assert_data_preserved(&data_before, &snapshot(&conn), &fixture);
    }
}

/// 2.0 新增的資料表與欄位：舊資料升級後拿到預設值，新資料表是空的
#[test]
fn version_20_only_adds_tables_and_columns() {
    let (before, after) = upgrade_and_check("schema_v8.sql");
    for case in &after["cases"] {
        assert_eq!(case["pin_order"], Value::Null);
        assert_eq!(case["last_opened_at"], Value::Null);
        assert_eq!(case["recurr_interval_weeks"], Value::Integer(1));
        assert_eq!(case["recurr_anchor_date"], Value::Null);
    }
    for session in &after["sessions"] {
        assert_eq!(session["session_tags"], Value::Null);
    }
    let new_tables = [
        "events",
        "case_groups",
        "case_group_members",
        "attachments",
        "drafts",
        "pending_record_dismissals",
        "app_meta",
    ];
    for table in new_tables {
        assert!(!before.contains_key(table), "{table}");
        assert_eq!(after[table].len(), 0, "{table}");
    }
    // 舊的附件欄位保留原值
    for (old, new) in before["cases"].iter().zip(&after["cases"]) {
        for column in [
            "attachment_1",
            "attachment_2",
            "attachment_3",
            "family_genogram",
        ] {
            assert_eq!(old[column], new[column], "{column}");
        }
    }
}

/// 紀錄範本與單次調整：只新增兩張空的資料表，其他資料表的內容完全不變
#[test]
fn version_21_only_adds_tables() {
    let (before, mut after) = upgrade_and_check("schema_v20.sql");
    for table in ["record_templates", "event_exceptions", "case_fields"] {
        assert!(!before.contains_key(table), "{table}");
        assert_eq!(after.remove(table).unwrap().len(), 0, "{table}");
    }
    assert_eq!(before, after);
}

/// 個案的欄位選擇：只新增一張空的資料表，其他資料表的內容完全不變
#[test]
fn version_22_only_adds_a_table() {
    let (before, mut after) = upgrade_and_check("schema_v21.sql");
    assert!(!before.contains_key("case_fields"));
    assert_eq!(after.remove("case_fields").unwrap().len(), 0);
    assert_eq!(before, after);
}

/// 最早期的資料庫沒有版本號（user_version 為 0），但已經有資料
#[test]
fn legacy_database_without_version_upgrades() {
    let (before, after) = upgrade_and_check("schema_v0_legacy.sql");
    assert_eq!(before["cases"].len(), 3);
    assert_eq!(after["appointments"].len(), 0);
}

/// 升級時新增的欄位要有正確的預設值
#[test]
fn new_columns_get_their_defaults() {
    let (_, after) = upgrade_and_check("schema_v1.sql");
    for case in &after["cases"] {
        assert_eq!(case["case_status"], text("晤談中"));
        assert_eq!(case["is_flexible_time"], Value::Integer(0));
        assert_eq!(case["remarks"], Value::Null);
        assert_eq!(case["phone"], Value::Null);
        assert_eq!(case["family_genogram"], Value::Null);
    }
    for session in &after["sessions"] {
        assert_eq!(session["session_time"], Value::Null);
    }
}

/// 抽查幾個容易出錯的內容：換行、引號、表情符號、長得像 SQL 的文字
#[test]
fn tricky_text_survives_the_upgrade() {
    let (_, after) = upgrade_and_check("schema_v2.sql");
    let cases = &after["cases"];
    assert_eq!(
        cases[0]["remarks"],
        text("備註第一行\n備註第二行：含有'單引號'與 \"雙引號\"")
    );
    assert_eq!(cases[2]["name"], text("Test Case C 丙 😀"));
    assert_eq!(cases[2]["remarks"], text(""));
    assert_eq!(
        after["sessions"][2]["notes"],
        text("It's a test — 混合 English 與中文")
    );

    let (_, after) = upgrade_and_check("schema_v7.sql");
    assert_eq!(
        after["cases"][2]["case_tags"],
        text("情緒; DROP TABLE cases; --")
    );
}

/// 把加密的測試資料庫複製到暫存資料夾，測試結束後刪除
struct TempDatabase(PathBuf);

impl TempDatabase {
    fn copy_of(fixture: &str, label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "theranotes-test-{}-{}-{}",
            std::process::id(),
            label,
            fixture
        ));
        fs::copy(fixtures_dir().join(fixture), &path).unwrap();
        TempDatabase(path)
    }
}

impl Drop for TempDatabase {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// 實際的加密資料庫檔要能用密碼開啟，內容要與同版本的 SQL 測試資料一致。
/// 升級 SQLCipher 或 rusqlite 時，這個測試確保舊版建立的加密檔仍然讀得出來。
#[test]
fn encrypted_database_opens_and_keeps_its_data() {
    let name = format!("encrypted_v{}.db", CURRENT_SCHEMA_VERSION);
    let temp = TempDatabase::copy_of(&name, "open");

    let conn = Connection::open(&temp.0).unwrap();
    conn.pragma_update(None, "key", FIXTURE_PASSWORD).unwrap();
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))
        .expect("用正確的密碼打不開加密的測試資料庫");

    let before = snapshot(&conn);
    run_migrations(&conn).unwrap();
    let after = snapshot(&conn);
    assert_data_preserved(&before, &after, &name);
    assert_healthy(&conn, &name);

    let plain = load_sql_fixture(&format!("schema_v{}.sql", CURRENT_SCHEMA_VERSION));
    assert_eq!(
        after,
        snapshot(&plain),
        "加密資料庫的內容與同版本的 SQL 測試資料不同"
    );
}

/// v1.6.x 實際留下的加密資料庫檔（schema 版本 8）要能直接升級到 2.0，舊資料逐筆相同
#[test]
fn encrypted_v8_database_upgrades_to_the_current_version() {
    let temp = TempDatabase::copy_of("encrypted_v8.db", "upgrade");
    let conn = Connection::open(&temp.0).unwrap();
    conn.pragma_update(None, "key", FIXTURE_PASSWORD).unwrap();
    assert_eq!(get_db_version(&conn).unwrap(), 8);
    let before = snapshot(&conn);

    // 先模擬一次失敗：檔案內容必須與升級前相同
    assert!(run_migrations_until(&conn, Some(CURRENT_SCHEMA_VERSION)).is_err());
    assert_eq!(get_db_version(&conn).unwrap(), 8);
    assert_eq!(snapshot(&conn), before);

    run_migrations(&conn).unwrap();
    assert_eq!(get_db_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);
    assert_data_preserved(&before, &snapshot(&conn), "encrypted_v8.db");
    assert_healthy(&conn, "encrypted_v8.db");
    assert_eq!(schema(&conn), schema(&fresh_database()));
    drop(conn);

    // 關閉後重新以密碼開啟，資料仍在
    let conn = Connection::open(&temp.0).unwrap();
    conn.pragma_update(None, "key", FIXTURE_PASSWORD).unwrap();
    assert_data_preserved(&before, &snapshot(&conn), "encrypted_v8.db（重新開啟）");
}

/// 檔案確實有加密：沒有密碼或密碼錯誤都讀不到內容，檔案裡也找不到明文
#[test]
fn encrypted_database_cannot_be_read_without_the_password() {
    let name = format!("encrypted_v{}.db", CURRENT_SCHEMA_VERSION);
    let temp = TempDatabase::copy_of(&name, "locked");

    let bytes = fs::read(&temp.0).unwrap();
    assert!(!bytes.starts_with(b"SQLite format 3"), "測試資料庫沒有加密");
    let needle = "測試個案甲".as_bytes();
    assert!(
        !bytes.windows(needle.len()).any(|window| window == needle),
        "加密的資料庫檔裡找得到明文"
    );

    let without_key = Connection::open(&temp.0).unwrap();
    assert!(without_key
        .query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))
        .is_err());

    let wrong_key = Connection::open(&temp.0).unwrap();
    wrong_key
        .pragma_update(None, "key", "wrong-password")
        .unwrap();
    assert!(wrong_key
        .query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))
        .is_err());
}

/// 產生下一個版本的測試資料草稿。平常不會執行，新增遷移後手動跑一次：
///
/// ```bash
/// cargo test --test migration_fixtures bootstrap_fixture_for_current_version -- --ignored
/// ```
///
/// 它會拿上一版的測試資料升級，寫出 `schema_v<最新版>.sql` 與 `encrypted_v<最新版>.db`。
/// 已經存在的檔案不會被覆蓋。完整步驟見 `tests/fixtures/README.md`。
#[test]
#[ignore = "新增遷移後手動執行一次，用來產生新版本的測試資料"]
fn bootstrap_fixture_for_current_version() {
    let sql_path = fixtures_dir().join(format!("schema_v{}.sql", CURRENT_SCHEMA_VERSION));
    let db_path = fixtures_dir().join(format!("encrypted_v{}.db", CURRENT_SCHEMA_VERSION));

    let sql = if sql_path.exists() {
        println!("{} 已經存在，不覆蓋", sql_path.display());
        fs::read_to_string(&sql_path).unwrap()
    } else {
        let previous_version = SCHEMA_VERSIONS[SCHEMA_VERSIONS.len() - 2];
        let previous = format!("schema_v{}.sql", previous_version);
        let conn = load_sql_fixture(&previous);
        run_migrations(&conn).unwrap();
        let sql = dump(&conn);
        fs::write(&sql_path, &sql).unwrap();
        println!(
            "已寫出 {}，請在裡面為新欄位填上測試資料",
            sql_path.display()
        );
        sql
    };

    if db_path.exists() {
        println!("{} 已經存在，不覆蓋", db_path.display());
    } else {
        let conn = Connection::open(&db_path).unwrap();
        conn.pragma_update(None, "key", FIXTURE_PASSWORD).unwrap();
        conn.execute_batch(&sql).unwrap();
        println!("已寫出 {}", db_path.display());
    }
}

fn quote(value: &Value) -> String {
    match value {
        Value::Null => "NULL".to_string(),
        Value::Integer(i) => i.to_string(),
        Value::Real(f) => format!("{:?}", f),
        Value::Text(t) => format!("'{}'", t.replace('\'', "''")),
        Value::Blob(b) => format!(
            "X'{}'",
            b.iter().map(|x| format!("{:02X}", x)).collect::<String>()
        ),
    }
}

/// 把資料庫輸出成可以重建它的 SQL
fn dump(conn: &Connection) -> String {
    let objects: Vec<(String, String, String)> = conn
        .prepare(
            "SELECT type, name, sql FROM sqlite_master
             WHERE sql IS NOT NULL AND name NOT LIKE 'sqlite_%'
             ORDER BY CASE type WHEN 'table' THEN 0 ELSE 1 END, rowid",
        )
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();

    let data = snapshot(conn);
    let mut out = String::new();
    for (kind, name, sql) in &objects {
        if kind != "table" {
            continue;
        }
        out.push_str(&format!("{};\n", sql));
        let cols = columns(conn, name);
        for row in &data[name] {
            let values: Vec<String> = cols.iter().map(|col| quote(&row[col])).collect();
            out.push_str(&format!(
                "INSERT INTO {} ({}) VALUES ({});\n",
                name,
                cols.join(", "),
                values.join(", ")
            ));
        }
        out.push('\n');
    }
    for (kind, _, sql) in &objects {
        if kind != "table" {
            out.push_str(&format!("{};\n", sql));
        }
    }
    out.push_str(&format!(
        "PRAGMA user_version = {};\n",
        get_db_version(conn).unwrap()
    ));
    out
}
