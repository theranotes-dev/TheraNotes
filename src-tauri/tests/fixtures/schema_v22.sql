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
        , remarks TEXT, case_status TEXT NOT NULL DEFAULT '晤談中', is_flexible_time INTEGER NOT NULL DEFAULT 0, phone TEXT, email TEXT, emergency_contact_name TEXT, emergency_contact_relation TEXT, emergency_contact_phone TEXT, occupation TEXT, education_level TEXT, counseling_location TEXT, case_open_date TEXT, case_close_date TEXT, case_close_reason TEXT, case_source TEXT, service_plan TEXT, case_conceptualization TEXT, psychiatric_diagnosis TEXT, medication TEXT, medical_history TEXT, related_person_name TEXT, related_person_role TEXT, professional_contact TEXT, case_tags TEXT, attachment_1 TEXT, attachment_2 TEXT, attachment_3 TEXT, department TEXT, family_situation TEXT, family_genogram TEXT, pin_order INTEGER, last_opened_at TEXT, recurr_interval_weeks INTEGER NOT NULL DEFAULT 1, recurr_anchor_date TEXT);
INSERT INTO cases (id, client_id, name, gender, birth_date, identifier_no, address, risk_level, report_status, case_manager, is_recorded, recurr_day_of_week, recurr_start_time, created_at, remarks, case_status, is_flexible_time, phone, email, emergency_contact_name, emergency_contact_relation, emergency_contact_phone, occupation, education_level, counseling_location, case_open_date, case_close_date, case_close_reason, case_source, service_plan, case_conceptualization, psychiatric_diagnosis, medication, medical_history, related_person_name, related_person_role, professional_contact, case_tags, attachment_1, attachment_2, attachment_3, department, family_situation, family_genogram, pin_order, last_opened_at, recurr_interval_weeks, recurr_anchor_date) VALUES (1, 'T-001', '測試個案甲', '女', '1998-03-14', 'Z100000001', '測試市範例路 1 號 2 樓', '中', '已通報', '測試管理員', 1, 3, '14:00', '2024-01-05 09:30:00', '備註第一行
備註第二行：含有''單引號''與 "雙引號"', '晤談中', 0, '0900-000-001', 'case-a@example.com', '測試聯絡人', '母親', '0900-000-002', '學生', '大學', '晤談室 A', '2024-01-05', NULL, NULL, '自行求助', '每週一次個別諮商，共 12 次', '（測試資料）概念化內容，含換行
第二段', '無', '無', '無特殊病史', '測試導師', '導師', '測試醫師 02-0000-0000', '適應,人際', 'attachments/T-001/consent.pdf', NULL, NULL, '心理系三年級', '與父母同住，有一位弟弟', 'attachments/T-001/genogram.png', 1, '2026-01-05 09:30:00', 2, '2026-01-05');
INSERT INTO cases (id, client_id, name, gender, birth_date, identifier_no, address, risk_level, report_status, case_manager, is_recorded, recurr_day_of_week, recurr_start_time, created_at, remarks, case_status, is_flexible_time, phone, email, emergency_contact_name, emergency_contact_relation, emergency_contact_phone, occupation, education_level, counseling_location, case_open_date, case_close_date, case_close_reason, case_source, service_plan, case_conceptualization, psychiatric_diagnosis, medication, medical_history, related_person_name, related_person_role, professional_contact, case_tags, attachment_1, attachment_2, attachment_3, department, family_situation, family_genogram, pin_order, last_opened_at, recurr_interval_weeks, recurr_anchor_date) VALUES (2, 'T-002', '測試個案乙', NULL, NULL, NULL, NULL, NULL, NULL, NULL, 0, NULL, NULL, '2024-02-10 16:45:00', NULL, '晤談中', 0, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, '2026-01-04 18:00:00', 1, NULL);
INSERT INTO cases (id, client_id, name, gender, birth_date, identifier_no, address, risk_level, report_status, case_manager, is_recorded, recurr_day_of_week, recurr_start_time, created_at, remarks, case_status, is_flexible_time, phone, email, emergency_contact_name, emergency_contact_relation, emergency_contact_phone, occupation, education_level, counseling_location, case_open_date, case_close_date, case_close_reason, case_source, service_plan, case_conceptualization, psychiatric_diagnosis, medication, medical_history, related_person_name, related_person_role, professional_contact, case_tags, attachment_1, attachment_2, attachment_3, department, family_situation, family_genogram, pin_order, last_opened_at, recurr_interval_weeks, recurr_anchor_date) VALUES (3, 'T-003', 'Test Case C 丙 😀', '其他', '1985-12-31', NULL, NULL, '高', NULL, NULL, 0, NULL, NULL, '2023-11-20 08:00:00', '', '已結案', 1, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, '2023-11-20', '2024-06-30', '目標達成', NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, '情緒; DROP TABLE cases; --', NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, 1, NULL);

CREATE TABLE sessions (
            id                      INTEGER PRIMARY KEY,
            case_id                 INTEGER NOT NULL,
            session_date            TEXT NOT NULL,
            title                   TEXT,
            notes                   TEXT,
            psychologist_notes      TEXT,
            created_at              TEXT NOT NULL DEFAULT (datetime('now', 'localtime')), session_time TEXT, session_tags TEXT,
            FOREIGN KEY (case_id) REFERENCES cases (id)
        );
INSERT INTO sessions (id, case_id, session_date, title, notes, psychologist_notes, created_at, session_time, session_tags) VALUES (1, 1, '2024-01-12', '第一次晤談', '（測試資料）晤談紀錄第一段。

第二段，含 Markdown：**粗體**、- 清單', '心理師筆記', '2024-01-12 15:00:00', '14:00', '#情緒 #家庭');
INSERT INTO sessions (id, case_id, session_date, title, notes, psychologist_notes, created_at, session_time, session_tags) VALUES (2, 1, '2024-01-19', NULL, NULL, NULL, '2024-01-19 15:00:00', NULL, '');
INSERT INTO sessions (id, case_id, session_date, title, notes, psychologist_notes, created_at, session_time, session_tags) VALUES (3, 3, '2023-11-27', '初談', 'It''s a test — 混合 English 與中文', '', '2023-11-27 10:00:00', '09:30', NULL);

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

CREATE TABLE events (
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
INSERT INTO events (id, title, event_date, start_time, end_time, repeat_rule, repeat_until, notes, created_at, updated_at) VALUES (1, '團體督導（測試）', '2026-01-07', '14:00', '16:00', 'weekly', NULL, '含有''單引號''的備註', '2026-01-01 10:00:00', '2026-01-01 10:00:00');
INSERT INTO events (id, title, event_date, start_time, end_time, repeat_rule, repeat_until, notes, created_at, updated_at) VALUES (2, '行政會議', '2026-01-09', '09:00', '10:00', 'none', NULL, NULL, '2026-01-01 10:05:00', '2026-01-01 10:05:00');

CREATE TABLE case_groups (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            name          TEXT NOT NULL,
            sort_order    INTEGER NOT NULL DEFAULT 0,
            is_collapsed  INTEGER NOT NULL DEFAULT 0,
            created_at    TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        );
INSERT INTO case_groups (id, name, sort_order, is_collapsed, created_at) VALUES (1, '週六個案', 0, 0, '2026-01-01 10:10:00');
INSERT INTO case_groups (id, name, sort_order, is_collapsed, created_at) VALUES (2, '督導討論 😀', 1, 1, '2026-01-01 10:11:00');

CREATE TABLE case_group_members (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            group_id      INTEGER NOT NULL,
            case_id       INTEGER NOT NULL,
            sort_order    INTEGER NOT NULL DEFAULT 0,
            UNIQUE (group_id, case_id),
            FOREIGN KEY (group_id) REFERENCES case_groups (id) ON DELETE CASCADE,
            FOREIGN KEY (case_id) REFERENCES cases (id) ON DELETE CASCADE
        );
INSERT INTO case_group_members (id, group_id, case_id, sort_order) VALUES (1, 1, 1, 0);
INSERT INTO case_group_members (id, group_id, case_id, sort_order) VALUES (2, 1, 2, 1);
INSERT INTO case_group_members (id, group_id, case_id, sort_order) VALUES (3, 2, 1, 0);

CREATE TABLE attachments (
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
INSERT INTO attachments (id, case_id, session_id, file_name, mime_type, size, sha256, source, created_at, data) VALUES (1, 1, NULL, '測試附件.txt', 'text/plain', 12, 'f9a0c3a3f4b3c1e2a6f0e4a4c2d1b7e8f6a5d4c3b2a1908f7e6d5c4b3a291807', 'attachment_1', '2026-01-02 08:00:00', X'E6B8ACE8A9A6E99984E4BBB6');
INSERT INTO attachments (id, case_id, session_id, file_name, mime_type, size, sha256, source, created_at, data) VALUES (2, 1, 1, 'note.bin', NULL, 4, '0000000000000000000000000000000000000000000000000000000000000000', NULL, '2026-01-02 08:05:00', X'00FF10EF');

CREATE TABLE drafts (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            kind          TEXT NOT NULL,
            case_id       INTEGER,
            session_id    INTEGER,
            content       TEXT NOT NULL,
            updated_at    TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            FOREIGN KEY (case_id) REFERENCES cases (id) ON DELETE CASCADE,
            FOREIGN KEY (session_id) REFERENCES sessions (id) ON DELETE CASCADE
        );
INSERT INTO drafts (id, kind, case_id, session_id, content, updated_at) VALUES (1, 'new_session', 1, NULL, '{"notes":"草稿第一行\n第二行","psychologist_notes":""}', '2026-01-03 14:52:00');
INSERT INTO drafts (id, kind, case_id, session_id, content, updated_at) VALUES (2, 'edit_session', 1, 1, '{"notes":"編輯中的內容"}', '2026-01-03 15:00:00');

CREATE TABLE pending_record_dismissals (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            case_id       INTEGER NOT NULL,
            session_date  TEXT NOT NULL,
            hidden_until  TEXT,
            created_at    TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            UNIQUE (case_id, session_date),
            FOREIGN KEY (case_id) REFERENCES cases (id) ON DELETE CASCADE
        );
INSERT INTO pending_record_dismissals (id, case_id, session_date, hidden_until, created_at) VALUES (1, 2, '2026-01-02', NULL, '2026-01-03 09:00:00');
INSERT INTO pending_record_dismissals (id, case_id, session_date, hidden_until, created_at) VALUES (2, 3, '2026-01-02', '2026-01-03 21:00:00', '2026-01-03 09:00:00');

CREATE TABLE app_meta (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            key           TEXT NOT NULL UNIQUE,
            value         TEXT,
            updated_at    TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        );
INSERT INTO app_meta (id, key, value, updated_at) VALUES (1, 'legacy_attachments_imported', '0', '2026-01-01 10:00:00');
INSERT INTO app_meta (id, key, value, updated_at) VALUES (2, 'record.default_template', '1', '2026-01-01 10:22:00');

CREATE TABLE record_templates (
            id                  INTEGER PRIMARY KEY AUTOINCREMENT,
            name                TEXT NOT NULL,
            notes               TEXT NOT NULL DEFAULT '',
            psychologist_notes  TEXT NOT NULL DEFAULT '',
            sort_order          INTEGER NOT NULL DEFAULT 0,
            created_at          TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            updated_at          TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        );
INSERT INTO record_templates (id, name, notes, psychologist_notes, sort_order, created_at, updated_at) VALUES (1, '一般晤談（測試）', '晤談內容：

後續計畫：含有''單引號''與 😀', '想法：', 0, '2026-01-01 10:20:00', '2026-01-01 10:20:00');
INSERT INTO record_templates (id, name, notes, psychologist_notes, sort_order, created_at, updated_at) VALUES (2, '空白範本', '', '', 0, '2026-01-01 10:21:00', '2026-01-01 10:21:00');

CREATE TABLE event_exceptions (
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
INSERT INTO event_exceptions (id, event_id, original_date, event_date, start_time, end_time, created_at) VALUES (1, 1, '2026-01-14', '2026-01-15', '15:00', '17:00', '2026-01-10 09:00:00');

CREATE TABLE case_fields (
            id       INTEGER PRIMARY KEY AUTOINCREMENT,
            case_id  INTEGER NOT NULL,
            field    TEXT NOT NULL,
            shown    INTEGER NOT NULL,
            UNIQUE (case_id, field),
            FOREIGN KEY (case_id) REFERENCES cases (id) ON DELETE CASCADE
        );
INSERT INTO case_fields (id, case_id, field, shown) VALUES (1, 1, 'occupation', 1);
INSERT INTO case_fields (id, case_id, field, shown) VALUES (2, 1, 'email', 0);

CREATE INDEX idx_appointments_case_id ON appointments (case_id);
CREATE INDEX idx_appointments_date ON appointments (appointment_date);
CREATE INDEX idx_events_date ON events (event_date);
CREATE INDEX idx_case_group_members_case
            ON case_group_members (case_id);
CREATE INDEX idx_attachments_case ON attachments (case_id);
CREATE INDEX idx_attachments_session ON attachments (session_id);
CREATE UNIQUE INDEX idx_drafts_target
            ON drafts (kind, ifnull(case_id, 0), ifnull(session_id, 0));
CREATE INDEX idx_event_exceptions_date ON event_exceptions (event_date);
PRAGMA user_version = 22;
