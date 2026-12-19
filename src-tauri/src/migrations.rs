use rusqlite::Connection;

/// 當前應用程式期望的資料庫 schema 版本
pub const CURRENT_SCHEMA_VERSION: u32 = 8;

/// 應用程式可以相容的最小資料庫版本（向後相容）
/// 設為 0 表示支援全新資料庫和所有舊版本的升級
/// 這個版本的應用程式可以讀取和升級 MIN_COMPATIBLE_VERSION 到 CURRENT_SCHEMA_VERSION + N 之間的資料庫
pub const MIN_COMPATIBLE_VERSION: u32 = 0;

/// 應用程式可以讀取的最大資料庫版本（相對於當前版本的偏移量）
/// 例如：如果設為 2，表示 v6 的應用可以讀取最高到 v8 的資料庫
pub const MAX_COMPATIBLE_OFFSET: u32 = 2;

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
            MigrationError::DatabaseError(e) => write!(f, "資料庫錯誤: {}", e),
            MigrationError::VersionError(e) => write!(f, "版本錯誤: {}", e),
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
    let current_version = get_db_version(conn)?;

    println!("資料庫當前版本: {}", current_version);
    println!("應用程式期望版本: {}", CURRENT_SCHEMA_VERSION);
    println!(
        "支援的版本範圍: {} - {}",
        MIN_COMPATIBLE_VERSION,
        CURRENT_SCHEMA_VERSION + MAX_COMPATIBLE_OFFSET
    );

    // 檢查資料庫版本是否在兼容範圍內
    let max_compatible_version = CURRENT_SCHEMA_VERSION + MAX_COMPATIBLE_OFFSET;

    // 只有當資料庫版本遠超兼容範圍時才拒絕
    if current_version > max_compatible_version {
        return Err(MigrationError::VersionError(format!(
            "資料庫版本 ({}) 遠高於應用程式支援的版本範圍 ({} - {})。\n\
                請更新 TheraNotes 到最新版本，或使用建立此資料庫的版本。",
            current_version, MIN_COMPATIBLE_VERSION, max_compatible_version
        )));
    }

    // 如果資料庫版本比應用程式新，但在兼容範圍內
    if current_version > CURRENT_SCHEMA_VERSION {
        println!(
            "⚠️  警告：資料庫版本 ({}) 比應用程式版本 ({}) 新",
            current_version, CURRENT_SCHEMA_VERSION
        );
        println!("⚠️  這個資料庫可能是用較新版本的 TheraNotes 建立的");
        println!("⚠️  可以讀取資料，但某些新功能可能無法使用");
        println!("⚠️  建議更新 TheraNotes 到最新版本以獲得最佳體驗");
        return Ok(());
    }

    if current_version == CURRENT_SCHEMA_VERSION {
        println!("資料庫版本已是最新，無需遷移。");
        return Ok(());
    }

    // 資料庫版本較舊，需要升級
    println!("開始執行資料庫遷移...");

    // 依序執行每個版本的遷移
    for version in current_version..CURRENT_SCHEMA_VERSION {
        let next_version = version + 1;
        println!("執行遷移: {} -> {}", version, next_version);

        // 在交易中執行遷移
        conn.execute("BEGIN TRANSACTION", [])?;

        match execute_migration(conn, next_version) {
            Ok(_) => {
                set_db_version(conn, next_version)?;
                conn.execute("COMMIT", [])?;
                println!("遷移成功: {}", next_version);
            }
            Err(e) => {
                conn.execute("ROLLBACK", []).ok();
                return Err(e);
            }
        }
    }

    println!("所有遷移執行完成！");
    Ok(())
}

/// 執行特定版本的遷移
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
    fn test_version_slightly_higher_compatible() {
        // 測試資料庫版本稍高但在兼容範圍內的情況
        let conn = Connection::open_in_memory().unwrap();

        // 建立基礎表結構（模擬已完成所有遷移）
        migrate_to_v1(&conn).unwrap();
        migrate_to_v2(&conn).unwrap();
        migrate_to_v3(&conn).unwrap();
        migrate_to_v4(&conn).unwrap();
        migrate_to_v5(&conn).unwrap();
        migrate_to_v6(&conn).unwrap();
        migrate_to_v7(&conn).unwrap();

        // 手動設定一個稍高但在兼容範圍內的版本（例如 v8）
        let slightly_higher_version = CURRENT_SCHEMA_VERSION + 1;
        set_db_version(&conn, slightly_higher_version).unwrap();

        // 執行遷移應該成功（只會顯示警告）
        let result = run_migrations(&conn);
        assert!(result.is_ok(), "應該能讀取稍新版本的資料庫");

        // 資料庫版本應該保持不變（不會降級）
        assert_eq!(get_db_version(&conn).unwrap(), slightly_higher_version);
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
