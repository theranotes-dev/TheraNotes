use rusqlite::Connection;

/// 當前應用程式期望的資料庫 schema 版本
pub const CURRENT_SCHEMA_VERSION: u32 = 22;

/// 所有出現過的 schema 版本，由舊到新。
///
/// v1 至 v8 是 1.x；2.0 從 20 開始。中間刻意跳過：1.6.x 的程式會接受版本號 10 以內的
/// 資料庫並照常開啟（當時的 `MAX_COMPATIBLE_OFFSET` 是 2），若 2.0 使用 9 或 10，舊版會在
/// 看不到新資料表的情況下繼續寫入。跳到 20 之後，舊版一律拒絕開啟並提示更新。
pub const SCHEMA_VERSIONS: &[u32] = &[1, 2, 3, 4, 5, 6, 7, 8, 20, 21, 22];

/// 應用程式可以相容的最小資料庫版本（向後相容）
/// 設為 0 表示支援全新資料庫和所有舊版本的升級
pub const MIN_COMPATIBLE_VERSION: u32 = 0;

/// 應用程式可以讀取的最大資料庫版本（相對於當前版本的偏移量）。
///
/// 2.0 起為 0：比程式新的資料庫一律拒絕開啟並提示更新，不在缺少新資料表的情況下讀寫。
pub const MAX_COMPATIBLE_OFFSET: u32 = 0;

/// 資料庫的版本號不是任何一版 TheraNotes 用過的。畫面上的文字由前端依代碼顯示。
pub const DATABASE_VERSION_UNKNOWN: &str = "DATABASE_VERSION_UNKNOWN";

/// 資料庫遷移錯誤
#[derive(Debug)]
pub enum MigrationError {
    DatabaseError(rusqlite::Error),
    VersionError(String),
}

impl From<rusqlite::Error> for MigrationError {
    fn from(err: rusqlite::Error) -> Self {
        MigrationError::DatabaseError(err)
    }
}

impl std::fmt::Display for MigrationError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            MigrationError::DatabaseError(e) => write!(f, "{e}"),
            MigrationError::VersionError(e) => write!(f, "{e}"),
        }
    }
}

/// 取得資料庫當前版本
pub fn get_db_version(conn: &Connection) -> Result<u32, MigrationError> {
    let version: u32 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
    Ok(version)
}

/// 設定資料庫版本
fn set_db_version(conn: &Connection, version: u32) -> Result<(), MigrationError> {
    conn.pragma_update(None, "user_version", version)?;
    println!("資料庫版本已更新至: {}", version);
    Ok(())
}

/// 執行所有必要的遷移
pub fn run_migrations(conn: &Connection) -> Result<(), MigrationError> {
    run_migrations_until(conn, None)
}

/// 執行遷移；`fail_after` 指定在哪一個版本的步驟完成後模擬失敗，只供測試使用。
///
/// 所有待執行的步驟包在同一個交易裡：任何一步失敗，整個資料庫（含版本號）回到執行前的
/// 狀態，不會停在中間的版本。
#[doc(hidden)]
pub fn run_migrations_until(
    conn: &Connection,
    fail_after: Option<u32>,
) -> Result<(), MigrationError> {
    let current_version = get_db_version(conn)?;

    println!("資料庫當前版本: {}", current_version);
    println!("應用程式期望版本: {}", CURRENT_SCHEMA_VERSION);

    let max_compatible_version = CURRENT_SCHEMA_VERSION + MAX_COMPATIBLE_OFFSET;
    if current_version > max_compatible_version {
        return Err(MigrationError::VersionError(format!(
            "資料庫版本 ({}) 高於應用程式支援的版本 ({})。\n\
                請更新 TheraNotes 到最新版本，或使用建立此資料庫的版本。",
            current_version, max_compatible_version
        )));
    }

    if current_version == CURRENT_SCHEMA_VERSION {
        println!("資料庫版本已是最新，無需遷移。");
        return Ok(());
    }

    // 版本號必須是出現過的版本（或 0：全新或最早期的資料庫）
    if current_version != 0 && !SCHEMA_VERSIONS.contains(&current_version) {
        println!("無法辨識的資料庫版本: {}", current_version);
        return Err(MigrationError::VersionError(
            DATABASE_VERSION_UNKNOWN.to_string(),
        ));
    }

    println!("開始執行資料庫遷移...");
    conn.execute_batch("BEGIN IMMEDIATE")?;
    let result = apply_pending(conn, current_version, fail_after);
    match result {
        Ok(()) => {
            conn.execute_batch("COMMIT")?;
            println!("所有遷移執行完成！");
            Ok(())
        }
        Err(e) => {
            conn.execute_batch("ROLLBACK").ok();
            Err(e)
        }
    }
}

fn apply_pending(
    conn: &Connection,
    current_version: u32,
    fail_after: Option<u32>,
) -> Result<(), MigrationError> {
    for &version in SCHEMA_VERSIONS.iter().filter(|&&v| v > current_version) {
        println!("執行遷移: -> {}", version);
        execute_migration(conn, version)?;
        set_db_version(conn, version)?;
        if fail_after == Some(version) {
            return Err(MigrationError::VersionError(format!(
                "模擬在版本 {} 之後失敗",
                version
            )));
        }
    }
    Ok(())
}

/// 執行指定版本的遷移
fn execute_migration(conn: &Connection, to_version: u32) -> Result<(), MigrationError> {
    match to_version {
        1 => migrate_to_v1(conn),
        2 => migrate_to_v2(conn),
        3 => migrate_to_v3(conn),
        4 => migrate_to_v4(conn),
        5 => migrate_to_v5(conn),
        6 => migrate_to_v6(conn),
        7 => migrate_to_v7(conn),
        8 => migrate_to_v8(conn),
        20 => migrate_to_v20(conn),
        21 => migrate_to_v21(conn),
        22 => migrate_to_v22(conn),
        _ => Err(MigrationError::VersionError(format!(
            "未知的遷移版本: {}",
            to_version
        ))),
    }
}

/// Migration 1: 初始 schema (基礎 cases 和 sessions 表)
fn migrate_to_v1(conn: &Connection) -> Result<(), MigrationError> {
    println!("  [v1] 建立基礎資料表結構");

    // 建立 cases 表 (基礎版本，不含 remarks, case_status)
    conn.execute(
        "CREATE TABLE IF NOT EXISTS cases (
            id                      INTEGER PRIMARY KEY,
            client_id               TEXT UNIQUE,
            name                    TEXT NOT NULL,
            gender                  TEXT,
            birth_date              TEXT,
            identifier_no           TEXT,
            address                 TEXT,
            risk_level              TEXT,
            report_status           TEXT,
            case_manager            TEXT,
            is_recorded             INTEGER DEFAULT 0,
            recurr_day_of_week      INTEGER,
            recurr_start_time       TEXT,
            created_at              TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        )",
        [],
    )?;

    // 建立 sessions 表 (基礎版本，不含 session_time)
    conn.execute(
        "CREATE TABLE IF NOT EXISTS sessions (
            id                      INTEGER PRIMARY KEY,
            case_id                 INTEGER NOT NULL,
            session_date            TEXT NOT NULL,
            title                   TEXT,
            notes                   TEXT,
            psychologist_notes      TEXT,
            created_at              TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            FOREIGN KEY (case_id) REFERENCES cases (id)
        )",
        [],
    )?;

    println!("  [v1] 完成");
    Ok(())
}

/// Migration 2: 新增 remarks 欄位到 cases 表
fn migrate_to_v2(conn: &Connection) -> Result<(), MigrationError> {
    println!("  [v2] 新增個案備註欄位");

    // 檢查欄位是否已存在 (冪等性)
    let column_exists: bool = conn
        .prepare("SELECT COUNT(*) FROM pragma_table_info('cases') WHERE name='remarks'")?
        .query_row([], |row| {
            let count: i32 = row.get(0)?;
            Ok(count > 0)
        })?;

    if !column_exists {
        conn.execute("ALTER TABLE cases ADD COLUMN remarks TEXT", [])?;
        println!("  [v2] remarks 欄位已新增");
    } else {
        println!("  [v2] remarks 欄位已存在，跳過");
    }

    Ok(())
}

/// Migration 3: 新增 session_time 欄位到 sessions 表
fn migrate_to_v3(conn: &Connection) -> Result<(), MigrationError> {
    println!("  [v3] 新增諮商時間欄位");

    // 檢查欄位是否已存在 (冪等性)
    let column_exists: bool = conn
        .prepare("SELECT COUNT(*) FROM pragma_table_info('sessions') WHERE name='session_time'")?
        .query_row([], |row| {
            let count: i32 = row.get(0)?;
            Ok(count > 0)
        })?;

    if !column_exists {
        conn.execute("ALTER TABLE sessions ADD COLUMN session_time TEXT", [])?;
        println!("  [v3] session_time 欄位已新增");
    } else {
        println!("  [v3] session_time 欄位已存在，跳過");
    }

    Ok(())
}

/// Migration 4: 新增 case_status 欄位到 cases 表
fn migrate_to_v4(conn: &Connection) -> Result<(), MigrationError> {
    println!("  [v4] 新增個案狀態欄位");

    // 檢查欄位是否已存在 (冪等性)
    let column_exists: bool = conn
        .prepare("SELECT COUNT(*) FROM pragma_table_info('cases') WHERE name='case_status'")?
        .query_row([], |row| {
            let count: i32 = row.get(0)?;
            Ok(count > 0)
        })?;

    if !column_exists {
        // 新增欄位，預設值為「晤談中」
        conn.execute(
            "ALTER TABLE cases ADD COLUMN case_status TEXT NOT NULL DEFAULT '晤談中'",
            [],
        )?;
        println!("  [v4] case_status 欄位已新增");
    } else {
        println!("  [v4] case_status 欄位已存在，跳過");
    }

    Ok(())
}

/// Migration 5: 建立 appointments 表 (預約管理)
fn migrate_to_v5(conn: &Connection) -> Result<(), MigrationError> {
    println!("  [v5] 建立預約管理資料表");

    // 檢查表是否已存在 (冪等性)
    let table_exists: bool = conn
        .prepare("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='appointments'")?
        .query_row([], |row| {
            let count: i32 = row.get(0)?;
            Ok(count > 0)
        })?;

    if !table_exists {
        conn.execute(
            "CREATE TABLE appointments (
                id                      INTEGER PRIMARY KEY AUTOINCREMENT,
                case_id                 INTEGER NOT NULL,
                appointment_date        TEXT NOT NULL,
                appointment_time        TEXT NOT NULL,
                duration                INTEGER NOT NULL DEFAULT 50,
                status                  TEXT NOT NULL DEFAULT 'scheduled',
                is_from_recurring       INTEGER NOT NULL DEFAULT 0,
                notes                   TEXT,
                created_at              TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
                updated_at              TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
                FOREIGN KEY (case_id) REFERENCES cases (id) ON DELETE CASCADE
            )",
            [],
        )?;

        // 建立索引以加速查詢
        conn.execute(
            "CREATE INDEX idx_appointments_case_id ON appointments (case_id)",
            [],
        )?;

        conn.execute(
            "CREATE INDEX idx_appointments_date ON appointments (appointment_date)",
            [],
        )?;

        println!("  [v5] appointments 表和索引已建立");
    } else {
        println!("  [v5] appointments 表已存在，跳過");
    }

    Ok(())
}

/// Migration 6: 新增 is_flexible_time 欄位到 cases 表
fn migrate_to_v6(conn: &Connection) -> Result<(), MigrationError> {
    println!("  [v6] 新增不固定時間標記欄位");

    // 檢查欄位是否已存在 (冪等性)
    let column_exists: bool = conn
        .prepare("SELECT COUNT(*) FROM pragma_table_info('cases') WHERE name='is_flexible_time'")?
        .query_row([], |row| {
            let count: i32 = row.get(0)?;
            Ok(count > 0)
        })?;

    if !column_exists {
        // 新增欄位，預設值為 0（固定時間）
        conn.execute(
            "ALTER TABLE cases ADD COLUMN is_flexible_time INTEGER NOT NULL DEFAULT 0",
            [],
        )?;
        println!("  [v6] is_flexible_time 欄位已新增");
    } else {
        println!("  [v6] is_flexible_time 欄位已存在，跳過");
    }

    Ok(())
}

/// Migration 7: 新增大量個案欄位（可配置顯示功能）
fn migrate_to_v7(conn: &Connection) -> Result<(), MigrationError> {
    println!("  [v7] 新增可配置個案欄位");

    // 定義所有要新增的欄位
    let fields_to_add = vec![
        // 聯絡方式
        ("phone", "TEXT"),
        ("email", "TEXT"),
        // 緊急聯絡人
        ("emergency_contact_name", "TEXT"),
        ("emergency_contact_relation", "TEXT"),
        ("emergency_contact_phone", "TEXT"),
        // 專業背景
        ("occupation", "TEXT"),
        ("education_level", "TEXT"),
        // 晤談資訊
        ("counseling_location", "TEXT"),
        // 個案管理
        ("case_open_date", "TEXT"),
        ("case_close_date", "TEXT"),
        ("case_close_reason", "TEXT"),
        ("case_source", "TEXT"),
        // 服務資訊
        ("service_plan", "TEXT"),
        // 臨床資訊
        ("case_conceptualization", "TEXT"),
        ("psychiatric_diagnosis", "TEXT"),
        ("medication", "TEXT"),
        ("medical_history", "TEXT"),
        // 相關人員
        ("related_person_name", "TEXT"),
        ("related_person_role", "TEXT"),
        ("professional_contact", "TEXT"),
        // 其他資訊
        ("case_tags", "TEXT"),
        ("attachment_1", "TEXT"),
        ("attachment_2", "TEXT"),
        ("attachment_3", "TEXT"),
    ];

    // 逐一檢查並新增欄位（冪等性）
    for (field_name, field_type) in fields_to_add {
        let column_exists: bool = conn
            .prepare(&format!(
                "SELECT COUNT(*) FROM pragma_table_info('cases') WHERE name='{}'",
                field_name
            ))?
            .query_row([], |row| {
                let count: i32 = row.get(0)?;
                Ok(count > 0)
            })?;

        if !column_exists {
            let sql = format!("ALTER TABLE cases ADD COLUMN {} {}", field_name, field_type);
            conn.execute(&sql, [])?;
            println!("    ✓ {} 欄位已新增", field_name);
        } else {
            println!("    ○ {} 欄位已存在，跳過", field_name);
        }
    }

    println!("  [v7] 完成");
    Ok(())
}

/// Migration 8: 新增系級和家庭背景欄位
fn migrate_to_v8(conn: &Connection) -> Result<(), MigrationError> {
    println!("  [v8] 新增系級和家庭背景欄位");

    // 定義所有要新增的欄位
    let fields_to_add = vec![
        // 專業背景
        ("department", "TEXT"),
        // 家庭背景
        ("family_situation", "TEXT"),
        ("family_genogram", "TEXT"),
    ];

    // 逐一檢查並新增欄位（冪等性）
    for (field_name, field_type) in fields_to_add {
        let column_exists: bool = conn
            .prepare(&format!(
                "SELECT COUNT(*) FROM pragma_table_info('cases') WHERE name='{}'",
                field_name
            ))?
            .query_row([], |row| {
                let count: i32 = row.get(0)?;
                Ok(count > 0)
            })?;

        if !column_exists {
            let sql = format!("ALTER TABLE cases ADD COLUMN {} {}", field_name, field_type);
            conn.execute(&sql, [])?;
            println!("    ✓ {} 欄位已新增", field_name);
        } else {
            println!("    ○ {} 欄位已存在，跳過", field_name);
        }
    }

    println!("  [v8] 完成");
    Ok(())
}

/// 是否已有某個欄位（供遷移判斷，重複執行時不重複新增）
fn column_exists(conn: &Connection, table: &str, column: &str) -> Result<bool, MigrationError> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM pragma_table_info(?1) WHERE name = ?2",
        [table, column],
        |row| row.get(0),
    )?;
    Ok(count > 0)
}

/// Migration 20: 2.0 的資料庫結構。
///
/// 只新增資料表與欄位，既有的欄位與內容一律不動（包含舊的 `attachment_1` 至
/// `attachment_3` 與 `family_genogram`）。各表的用途：
///
/// - `sessions.session_tags`：單次晤談的標籤，寫法同 `cases.case_tags`。
/// - `cases.pin_order`：側欄的釘選順序，`NULL` 表示未釘選。
/// - `cases.last_opened_at`：側欄「最近開啟」。
/// - `cases.recurr_interval_weeks`、`recurr_anchor_date`：固定時段每幾週一次（1 或 2）
///   與隔週的起算日。
/// - `events`：與個案無關的其他行程。`repeat_rule` 為 none、weekly 或 monthly。
/// - `case_groups`、`case_group_members`：側欄的自訂群組。
/// - `attachments`：加密存放的附件，可掛在個案或單次晤談。`source` 記錄由哪個舊欄位匯入。
/// - `drafts`：自動儲存的草稿。`kind` 為 new_session、edit_session、new_case 或 edit_case，
///   `content` 是 JSON。
/// - `pending_record_dismissals`：被隱藏的待補紀錄，`hidden_until` 為 `NULL` 表示永久。
/// - `app_meta`：程式自己的記錄（例如舊附件是否已匯入）。
///
/// 每張表都有整數主鍵 `id`。外鍵的 `ON DELETE` 要在連線開啟 `PRAGMA foreign_keys` 後才會
/// 生效，目前程式沒有開啟，刪除時由各指令自行處理。
fn migrate_to_v20(conn: &Connection) -> Result<(), MigrationError> {
    println!("  [v20] 建立 2.0 的資料表與欄位");

    let new_columns = [
        ("sessions", "session_tags", "TEXT"),
        ("cases", "pin_order", "INTEGER"),
        ("cases", "last_opened_at", "TEXT"),
        (
            "cases",
            "recurr_interval_weeks",
            "INTEGER NOT NULL DEFAULT 1",
        ),
        ("cases", "recurr_anchor_date", "TEXT"),
    ];
    for (table, column, definition) in new_columns {
        if !column_exists(conn, table, column)? {
            conn.execute(
                &format!("ALTER TABLE {table} ADD COLUMN {column} {definition}"),
                [],
            )?;
        }
    }

    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS events (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            title         TEXT NOT NULL,
            event_date    TEXT NOT NULL,
            start_time    TEXT NOT NULL,
            end_time      TEXT NOT NULL,
            repeat_rule   TEXT NOT NULL DEFAULT 'none',
            repeat_until  TEXT,
            notes         TEXT,
            created_at    TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            updated_at    TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        );
        CREATE INDEX IF NOT EXISTS idx_events_date ON events (event_date);

        CREATE TABLE IF NOT EXISTS case_groups (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            name          TEXT NOT NULL,
            sort_order    INTEGER NOT NULL DEFAULT 0,
            is_collapsed  INTEGER NOT NULL DEFAULT 0,
            created_at    TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        );

        CREATE TABLE IF NOT EXISTS case_group_members (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            group_id      INTEGER NOT NULL,
            case_id       INTEGER NOT NULL,
            sort_order    INTEGER NOT NULL DEFAULT 0,
            UNIQUE (group_id, case_id),
            FOREIGN KEY (group_id) REFERENCES case_groups (id) ON DELETE CASCADE,
            FOREIGN KEY (case_id) REFERENCES cases (id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_case_group_members_case
            ON case_group_members (case_id);

        CREATE TABLE IF NOT EXISTS attachments (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            case_id       INTEGER NOT NULL,
            session_id    INTEGER,
            file_name     TEXT NOT NULL,
            mime_type     TEXT,
            size          INTEGER NOT NULL,
            sha256        TEXT NOT NULL,
            source        TEXT,
            created_at    TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            data          BLOB NOT NULL,
            FOREIGN KEY (case_id) REFERENCES cases (id) ON DELETE CASCADE,
            FOREIGN KEY (session_id) REFERENCES sessions (id) ON DELETE SET NULL
        );
        CREATE INDEX IF NOT EXISTS idx_attachments_case ON attachments (case_id);
        CREATE INDEX IF NOT EXISTS idx_attachments_session ON attachments (session_id);

        CREATE TABLE IF NOT EXISTS drafts (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            kind          TEXT NOT NULL,
            case_id       INTEGER,
            session_id    INTEGER,
            content       TEXT NOT NULL,
            updated_at    TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            FOREIGN KEY (case_id) REFERENCES cases (id) ON DELETE CASCADE,
            FOREIGN KEY (session_id) REFERENCES sessions (id) ON DELETE CASCADE
        );
        CREATE UNIQUE INDEX IF NOT EXISTS idx_drafts_target
            ON drafts (kind, ifnull(case_id, 0), ifnull(session_id, 0));

        CREATE TABLE IF NOT EXISTS pending_record_dismissals (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            case_id       INTEGER NOT NULL,
            session_date  TEXT NOT NULL,
            hidden_until  TEXT,
            created_at    TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            UNIQUE (case_id, session_date),
            FOREIGN KEY (case_id) REFERENCES cases (id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS app_meta (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            key           TEXT NOT NULL UNIQUE,
            value         TEXT,
            updated_at    TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        );",
    )?;

    println!("  [v20] 完成");
    Ok(())
}

/// Migration 21: 紀錄範本，以及重複行程單次的調整。只新增資料表，不更動既有資料。
///
/// - `record_templates`：使用者自訂的紀錄範本。新增紀錄時預設用哪一份存在 `app_meta`。
/// - `event_exceptions`：重複的行程只改某一次（「僅這一次」）。`original_date` 是原本的日期，
///   其他欄位是改到哪一天、幾點到幾點；同一次只會有一筆。
fn migrate_to_v21(conn: &Connection) -> Result<(), MigrationError> {
    println!("  [v21] 建立紀錄範本與單次調整的資料表");
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS record_templates (
            id                  INTEGER PRIMARY KEY AUTOINCREMENT,
            name                TEXT NOT NULL,
            notes               TEXT NOT NULL DEFAULT '',
            psychologist_notes  TEXT NOT NULL DEFAULT '',
            sort_order          INTEGER NOT NULL DEFAULT 0,
            created_at          TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            updated_at          TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        );

        CREATE TABLE IF NOT EXISTS event_exceptions (
            id             INTEGER PRIMARY KEY AUTOINCREMENT,
            event_id       INTEGER NOT NULL,
            original_date  TEXT NOT NULL,
            event_date     TEXT NOT NULL,
            start_time     TEXT NOT NULL,
            end_time       TEXT NOT NULL,
            created_at     TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            UNIQUE (event_id, original_date),
            FOREIGN KEY (event_id) REFERENCES events (id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_event_exceptions_date ON event_exceptions (event_date);",
    )?;
    println!("  [v21] 完成");
    Ok(())
}

/// Migration 22: 每位個案各自調整要顯示的欄位。只新增資料表，不更動既有資料。
///
/// - `case_fields`：只存與預設（設定的「表單欄位」）不同的選擇。`field` 是欄位選項的代號，
///   `shown` 是 1（顯示）或 0（隱藏）；沒有列出的欄位跟著預設。
fn migrate_to_v22(conn: &Connection) -> Result<(), MigrationError> {
    println!("  [v22] 建立個案欄位選擇的資料表");
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS case_fields (
            id       INTEGER PRIMARY KEY AUTOINCREMENT,
            case_id  INTEGER NOT NULL,
            field    TEXT NOT NULL,
            shown    INTEGER NOT NULL,
            UNIQUE (case_id, field),
            FOREIGN KEY (case_id) REFERENCES cases (id) ON DELETE CASCADE
        );",
    )?;
    println!("  [v22] 完成");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    #[test]
    fn test_fresh_database_migration() {
        // 測試全新資料庫的遷移
        let conn = Connection::open_in_memory().unwrap();

        // 初始版本應該是 0
        assert_eq!(get_db_version(&conn).unwrap(), 0);

        // 執行遷移
        run_migrations(&conn).unwrap();

        // 版本應該更新到最新
        assert_eq!(get_db_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);

        // 驗證表格存在
        let tables: Vec<String> = conn
            .prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();

        assert!(tables.contains(&"cases".to_string()));
        assert!(tables.contains(&"sessions".to_string()));
        assert!(tables.contains(&"appointments".to_string()));
    }

    #[test]
    fn test_idempotent_migrations() {
        // 測試遷移的冪等性
        let conn = Connection::open_in_memory().unwrap();

        // 第一次遷移
        run_migrations(&conn).unwrap();
        let version1 = get_db_version(&conn).unwrap();

        // 第二次遷移（應該不做任何事）
        run_migrations(&conn).unwrap();
        let version2 = get_db_version(&conn).unwrap();

        assert_eq!(version1, version2);
    }

    #[test]
    fn test_version_too_high() {
        // 測試資料庫版本遠超兼容範圍的情況
        let conn = Connection::open_in_memory().unwrap();

        // 手動設定一個遠超兼容範圍的版本
        let far_future_version = CURRENT_SCHEMA_VERSION + MAX_COMPATIBLE_OFFSET + 5;
        set_db_version(&conn, far_future_version).unwrap();

        // 執行遷移應該失敗
        let result = run_migrations(&conn);
        assert!(result.is_err());

        match result {
            Err(MigrationError::VersionError(_)) => {}
            _ => panic!("Expected VersionError"),
        }
    }

    #[test]
    fn test_newer_or_unknown_versions_are_refused_untouched() {
        // 比程式新的版本、以及從未出現過的版本號（9 至 19），都拒絕開啟且不更動資料庫
        for version in [9, 10, 19, CURRENT_SCHEMA_VERSION + 1] {
            let conn = Connection::open_in_memory().unwrap();
            migrate_to_v1(&conn).unwrap();
            set_db_version(&conn, version).unwrap();

            let result = run_migrations(&conn);
            assert!(
                matches!(result, Err(MigrationError::VersionError(_))),
                "版本 {version}"
            );
            assert_eq!(get_db_version(&conn).unwrap(), version);
            let has_new_table: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE name = 'attachments'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(has_new_table, 0, "版本 {version}");
        }
    }

    #[test]
    fn test_v1_application_would_refuse_the_v2_schema_version() {
        // 1.6.x 接受的最高版本是 8 + 2 = 10；2.0 的版本號必須高於它，舊版才會拒絕開啟
        const V1_CURRENT: u32 = 8;
        const V1_MAX_OFFSET: u32 = 2;
        const _: () = assert!(CURRENT_SCHEMA_VERSION > V1_CURRENT + V1_MAX_OFFSET);
        assert!(SCHEMA_VERSIONS
            .iter()
            .all(|&v| v <= V1_CURRENT || v > V1_CURRENT + V1_MAX_OFFSET));
        assert_eq!(SCHEMA_VERSIONS.last(), Some(&CURRENT_SCHEMA_VERSION));
        assert!(SCHEMA_VERSIONS.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn test_backward_compatibility() {
        // 測試向後兼容性：應該能升級任何舊版本的資料庫
        let conn = Connection::open_in_memory().unwrap();

        // 從 v0 開始應該能成功升級
        assert_eq!(get_db_version(&conn).unwrap(), 0);

        let result = run_migrations(&conn);
        assert!(result.is_ok(), "應該能從 v0 升級到最新版本");

        // 最終應該升級到當前版本
        assert_eq!(get_db_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn test_legacy_database_upgrade() {
        // 模擬舊版用戶的資料庫（v1.0，沒有版本追蹤）
        let conn = Connection::open_in_memory().unwrap();

        // 建立舊版的資料表結構（沒有新欄位）
        conn.execute(
            "CREATE TABLE cases (
                id INTEGER PRIMARY KEY,
                client_id TEXT UNIQUE,
                name TEXT NOT NULL,
                gender TEXT,
                birth_date TEXT,
                identifier_no TEXT,
                address TEXT,
                risk_level TEXT,
                report_status TEXT,
                case_manager TEXT,
                is_recorded INTEGER DEFAULT 0,
                recurr_day_of_week INTEGER,
                recurr_start_time TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
            )",
            [],
        )
        .unwrap();

        conn.execute(
            "CREATE TABLE sessions (
                id INTEGER PRIMARY KEY,
                case_id INTEGER NOT NULL,
                session_date TEXT NOT NULL,
                title TEXT,
                notes TEXT,
                psychologist_notes TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
                FOREIGN KEY (case_id) REFERENCES cases (id)
            )",
            [],
        )
        .unwrap();

        // 插入一些舊資料
        conn.execute(
            "INSERT INTO cases (client_id, name, gender, birth_date, identifier_no)
             VALUES ('C001', '測試個案', '男', '1990-01-01', 'A123456789')",
            [],
        )
        .unwrap();

        let case_id: i64 = conn
            .query_row("SELECT id FROM cases WHERE client_id = 'C001'", [], |row| {
                row.get(0)
            })
            .unwrap();

        conn.execute(
            "INSERT INTO sessions (case_id, session_date, title, notes)
             VALUES (?1, '2024-01-15', '首次晤談', '個案初次諮商')",
            [case_id],
        )
        .unwrap();

        // 驗證舊資料存在
        let old_case_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM cases", [], |row| row.get(0))
            .unwrap();
        assert_eq!(old_case_count, 1);

        // 驗證舊結構沒有新欄位
        let remarks_exists: bool = conn
            .prepare("SELECT COUNT(*) FROM pragma_table_info('cases') WHERE name='remarks'")
            .unwrap()
            .query_row([], |row| {
                let count: i32 = row.get(0)?;
                Ok(count > 0)
            })
            .unwrap();
        assert!(!remarks_exists, "舊資料庫不應該有 remarks 欄位");

        // user_version 應該是 0（舊版沒有設定）
        assert_eq!(get_db_version(&conn).unwrap(), 0);

        // 執行遷移（模擬新版應用程式啟動）
        println!("\n=== 模擬舊用戶升級到新版本 ===");
        run_migrations(&conn).unwrap();

        // 驗證版本已更新
        assert_eq!(get_db_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);

        // 驗證新欄位已新增
        let remarks_exists_after: bool = conn
            .prepare("SELECT COUNT(*) FROM pragma_table_info('cases') WHERE name='remarks'")
            .unwrap()
            .query_row([], |row| {
                let count: i32 = row.get(0)?;
                Ok(count > 0)
            })
            .unwrap();
        assert!(remarks_exists_after, "遷移後應該有 remarks 欄位");

        let session_time_exists: bool = conn
            .prepare("SELECT COUNT(*) FROM pragma_table_info('sessions') WHERE name='session_time'")
            .unwrap()
            .query_row([], |row| {
                let count: i32 = row.get(0)?;
                Ok(count > 0)
            })
            .unwrap();
        assert!(session_time_exists, "遷移後應該有 session_time 欄位");

        let case_status_exists: bool = conn
            .prepare("SELECT COUNT(*) FROM pragma_table_info('cases') WHERE name='case_status'")
            .unwrap()
            .query_row([], |row| {
                let count: i32 = row.get(0)?;
                Ok(count > 0)
            })
            .unwrap();
        assert!(case_status_exists, "遷移後應該有 case_status 欄位");

        // 驗證舊資料完整保留
        let case_count_after: i64 = conn
            .query_row("SELECT COUNT(*) FROM cases", [], |row| row.get(0))
            .unwrap();
        assert_eq!(case_count_after, 1, "舊資料應該完整保留");

        let case_name: String = conn
            .query_row(
                "SELECT name FROM cases WHERE client_id = 'C001'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(case_name, "測試個案", "舊資料內容應該不變");

        let session_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sessions WHERE case_id = ?1",
                [case_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(session_count, 1, "諮商紀錄應該完整保留");

        // 驗證可以使用新欄位
        conn.execute(
            "UPDATE cases SET remarks = '這是新增的備註', case_status = '晤談中' WHERE client_id = 'C001'",
            [],
        ).unwrap();

        let remarks: String = conn
            .query_row(
                "SELECT remarks FROM cases WHERE client_id = 'C001'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(remarks, "這是新增的備註");

        println!("=== 舊資料庫升級測試通過！===\n");
    }
}
