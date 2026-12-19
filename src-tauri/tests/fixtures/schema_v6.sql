CREATE TABLE cases (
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
        , remarks TEXT, case_status TEXT NOT NULL DEFAULT '晤談中', is_flexible_time INTEGER NOT NULL DEFAULT 0);
INSERT INTO cases (id, client_id, name, gender, birth_date, identifier_no, address, risk_level, report_status, case_manager, is_recorded, recurr_day_of_week, recurr_start_time, created_at, remarks, case_status, is_flexible_time) VALUES (1, 'T-001', '測試個案甲', '女', '1998-03-14', 'Z100000001', '測試市範例路 1 號 2 樓', '中', '已通報', '測試管理員', 1, 3, '14:00', '2024-01-05 09:30:00', '備註第一行
備註第二行：含有''單引號''與 "雙引號"', '晤談中', 0);
INSERT INTO cases (id, client_id, name, gender, birth_date, identifier_no, address, risk_level, report_status, case_manager, is_recorded, recurr_day_of_week, recurr_start_time, created_at, remarks, case_status, is_flexible_time) VALUES (2, 'T-002', '測試個案乙', NULL, NULL, NULL, NULL, NULL, NULL, NULL, 0, NULL, NULL, '2024-02-10 16:45:00', NULL, '晤談中', 0);
INSERT INTO cases (id, client_id, name, gender, birth_date, identifier_no, address, risk_level, report_status, case_manager, is_recorded, recurr_day_of_week, recurr_start_time, created_at, remarks, case_status, is_flexible_time) VALUES (3, 'T-003', 'Test Case C 丙 😀', '其他', '1985-12-31', NULL, NULL, '高', NULL, NULL, 0, NULL, NULL, '2023-11-20 08:00:00', '', '已結案', 1);

CREATE TABLE sessions (
            id                      INTEGER PRIMARY KEY,
            case_id                 INTEGER NOT NULL,
            session_date            TEXT NOT NULL,
            title                   TEXT,
            notes                   TEXT,
            psychologist_notes      TEXT,
            created_at              TEXT NOT NULL DEFAULT (datetime('now', 'localtime')), session_time TEXT,
            FOREIGN KEY (case_id) REFERENCES cases (id)
        );
INSERT INTO sessions (id, case_id, session_date, title, notes, psychologist_notes, created_at, session_time) VALUES (1, 1, '2024-01-12', '第一次晤談', '（測試資料）晤談紀錄第一段。

第二段，含 Markdown：**粗體**、- 清單', '心理師筆記', '2024-01-12 15:00:00', '14:00');
INSERT INTO sessions (id, case_id, session_date, title, notes, psychologist_notes, created_at, session_time) VALUES (2, 1, '2024-01-19', NULL, NULL, NULL, '2024-01-19 15:00:00', NULL);
INSERT INTO sessions (id, case_id, session_date, title, notes, psychologist_notes, created_at, session_time) VALUES (3, 3, '2023-11-27', '初談', 'It''s a test — 混合 English 與中文', '', '2023-11-27 10:00:00', '09:30');

CREATE TABLE appointments (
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
            );
INSERT INTO appointments (id, case_id, appointment_date, appointment_time, duration, status, is_from_recurring, notes, created_at, updated_at) VALUES (1, 1, '2024-01-26', '14:00', 50, 'scheduled', 1, NULL, '2024-01-19 15:05:00', '2024-01-19 15:05:00');
INSERT INTO appointments (id, case_id, appointment_date, appointment_time, duration, status, is_from_recurring, notes, created_at, updated_at) VALUES (2, 3, '2023-12-04', '09:30', 90, 'cancelled', 0, '個案請假', '2023-11-27 10:10:00', '2023-12-01 12:00:00');

CREATE INDEX idx_appointments_case_id ON appointments (case_id);
CREATE INDEX idx_appointments_date ON appointments (appointment_date);
PRAGMA user_version = 6;
