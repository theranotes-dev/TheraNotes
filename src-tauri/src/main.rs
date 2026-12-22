// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use chrono::Local;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_clipboard_manager::ClipboardExt;
use theranotes_lib::attachments;
use theranotes_lib::backup_settings::{self, BackupChoices, BackupFailure, BackupSettings};
use theranotes_lib::restore;
use theranotes_lib::security;
use theranotes_lib::tndb::convert as dbfile;
use theranotes_lib::tndb::recovery;
use zeroize::Zeroizing;

mod docx;
mod pdf;

/// 讀取文字欄位，空值（NULL）視為空字串。
///
/// `cases` 的代號、性別、生日、身分證字號在資料庫裡允許空值，但程式一向當成必有文字。
/// 只要有一筆是空值，整份個案清單就會讀取失敗，所以讀取時一律容許。
fn text_or_empty(row: &rusqlite::Row<'_>, index: usize) -> rusqlite::Result<String> {
    Ok(row.get::<_, Option<String>>(index)?.unwrap_or_default())
}

/// 讀取整數欄位，空值（NULL）視為 0。
fn integer_or_zero(row: &rusqlite::Row<'_>, index: usize) -> rusqlite::Result<i64> {
    Ok(row.get::<_, Option<i64>>(index)?.unwrap_or_default())
}

// --- v2.1 資料結構定義 (新增 case_status，v7 新增大量欄位) ---
#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct Case {
    id: i64,
    client_id: String,
    name: String,
    gender: String,
    birth_date: String,
    identifier_no: String,

    // 聯絡方式
    phone: Option<String>,
    email: Option<String>,
    address: Option<String>,

    // 個案管理
    risk_level: Option<String>,
    report_status: Option<String>,
    case_status: String,
    case_manager: Option<String>,
    case_open_date: Option<String>,
    case_close_date: Option<String>,
    case_close_reason: Option<String>,
    case_source: Option<String>,

    // 晤談資訊
    is_recorded: i64,
    recurr_day_of_week: Option<i64>,
    recurr_start_time: Option<String>,
    is_flexible_time: i64, // 0: 固定時間, 1: 不固定時間
    counseling_location: Option<String>,

    // 緊急聯絡人
    emergency_contact_name: Option<String>,
    emergency_contact_relation: Option<String>,
    emergency_contact_phone: Option<String>,

    // 專業背景
    occupation: Option<String>,
    education_level: Option<String>,
    department: Option<String>,

    // 家庭背景
    family_situation: Option<String>,
    family_genogram: Option<String>,

    // 服務資訊
    service_plan: Option<String>,

    // 臨床資訊
    case_conceptualization: Option<String>,
    psychiatric_diagnosis: Option<String>,
    medication: Option<String>,
    medical_history: Option<String>,

    // 相關人員
    related_person_name: Option<String>,
    related_person_role: Option<String>,
    professional_contact: Option<String>,

    // 其他資訊
    case_tags: Option<String>, // JSON 陣列
    remarks: Option<String>,
    attachment_1: Option<String>,
    attachment_2: Option<String>,
    attachment_3: Option<String>,

    // 統計資訊
    #[serde(skip_serializing_if = "Option::is_none")]
    leave_count: Option<i64>,

    created_at: String,
    /// 所有附件的檔名，只在匯出時填入
    #[serde(skip)]
    attachment_names: Vec<String>,
}

// --- 諮商紀錄資料結構 ---
#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct Session {
    id: i64,
    case_id: i64,
    session_date: String,
    session_time: Option<String>, // 新增：諮商時間
    title: Option<String>,
    notes: Option<String>,
    psychologist_notes: Option<String>,
    created_at: String,
}

// --- 預約資料結構 ---
#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct Appointment {
    id: i64,
    case_id: i64,
    appointment_date: String,
    appointment_time: String,
    duration: i64,
    status: String,         // "scheduled", "cancelled", "completed"
    is_from_recurring: i64, // 0 or 1
    notes: Option<String>,
    created_at: String,
    updated_at: String,
}

pub struct DbPath(pub Mutex<PathBuf>);
pub struct DbConnection(pub Mutex<Option<Connection>>);
/// 登入後檢查還原資料的結果：unknown、not_issued、healthy、repaired、lost。
pub struct RecoveryHealth(pub Mutex<&'static str>);

// --- 設定檔結構 ---
#[derive(Serialize, Deserialize, Clone)]
struct AppSettings {
    custom_db_dir: Option<String>,       // 儲存資料夾路徑，而非檔案路徑
    donation_prompt_shown: Option<bool>, // 是否已顯示過贊助提示
}

// --- UI 狀態結構 ---
#[derive(Serialize, Deserialize, Clone, Default)]
struct UiState {
    view_mode: Option<String>,     // 'list' 或 'calendar'
    is_form_visible: Option<bool>, // 新增個案表單是否展開
}

// --- 欄位可見性設定結構 (v1.6.0) ---
#[derive(Serialize, Deserialize, Clone)]
struct FieldVisibilitySettings {
    // 基本資訊（client_id, name 永遠顯示，不在此配置）
    show_gender: bool,
    show_birth_date: bool,
    show_identifier_no: bool,

    // 聯絡方式
    show_phone: bool,
    show_email: bool,
    show_address: bool,

    // 個案管理
    show_risk_level: bool,
    show_report_status: bool,
    show_case_status: bool,
    show_case_manager: bool,
    show_case_open_date: bool,
    show_case_close_date: bool,
    show_case_close_reason: bool,
    show_case_source: bool,
    show_leave_count: bool,

    // 晤談資訊
    show_is_recorded: bool,
    show_recurr_day_of_week: bool,
    show_recurr_start_time: bool,
    show_is_flexible_time: bool,
    show_counseling_location: bool,

    // 緊急聯絡人
    show_emergency_contact_name: bool,
    show_emergency_contact_relation: bool,
    show_emergency_contact_phone: bool,

    // 專業背景
    show_occupation: bool,
    show_education_level: bool,
    show_department: bool,

    // 家庭背景
    show_family_situation: bool,
    show_family_genogram: bool,

    // 服務資訊
    show_service_plan: bool,

    // 臨床資訊
    show_case_conceptualization: bool,
    show_psychiatric_diagnosis: bool,
    show_medication: bool,
    show_medical_history: bool,

    // 相關人員
    show_related_person_name: bool,
    show_related_person_role: bool,
    show_professional_contact: bool,

    // 其他資訊
    show_case_tags: bool,
    show_remarks: bool,
    /// 附件頁。1.x 的三個附件欄位（show_attachment_1 至 3）預設關閉，2.0 改為不限數量的附件頁，
    /// 意思不同，所以不沿用舊的設定值，一律從開啟開始。
    #[serde(default = "shown")]
    show_attachments: bool,
}

fn shown() -> bool {
    true
}

impl Default for FieldVisibilitySettings {
    fn default() -> Self {
        Self {
            // 基本資訊 - 預設顯示
            show_gender: true,        // 性別
            show_birth_date: true,    // 出生日期
            show_identifier_no: true, // 身分證字號

            // 聯絡方式 - 預設不顯示
            show_phone: false,   // 電話
            show_email: false,   // 電子郵件
            show_address: false, // 地址

            // 個案管理
            show_risk_level: true,         // 危機程度
            show_report_status: true,      // 通報狀態
            show_case_status: true,        // 個案狀態
            show_case_manager: true,       // 個管
            show_case_open_date: false,    // 開案日期 預設不顯示
            show_case_close_date: false,   // 結案日期 預設不顯示（未結案時用不到）
            show_case_close_reason: false, // 結案原因 預設不顯示
            show_case_source: false,       // 個案來源 預設不顯示
            show_leave_count: true,        // 請假次數 預設顯示

            // 晤談資訊 - 預設顯示
            show_is_recorded: true,         // 是否錄音
            show_recurr_day_of_week: true,  // 固定晤談日
            show_recurr_start_time: true,   // 固定晤談時間
            show_is_flexible_time: true,    // 不固定時段的標記
            show_counseling_location: true, // 晤談地點

            // 緊急聯絡人 - 預設不顯示
            show_emergency_contact_name: false, // 緊急聯絡人姓名
            show_emergency_contact_relation: false, // 與緊急聯絡人關係
            show_emergency_contact_phone: false, // 緊急聯絡人電話

            // 專業背景 - 預設不顯示
            show_occupation: false,      // 職業
            show_education_level: false, // 教育程度
            show_department: true,       // 系級 - 預設顯示

            // 家庭背景
            show_family_situation: true, // 家庭現況 - 預設顯示
            show_family_genogram: false, // 家庭圖 - 預設不顯示（與其他附件一致）

            // 服務資訊 - 預設不顯示
            show_service_plan: false, // 使用方案

            // 臨床資訊 - 預設部分顯示
            show_case_conceptualization: true, // 個案概念化
            show_psychiatric_diagnosis: true,  // 身心科診斷
            show_medication: true,             // 目前用藥
            show_medical_history: false,       // 過去病史 預設不顯示

            // 相關人員 - 預設不顯示
            show_related_person_name: false,  // 預設不顯示
            show_related_person_role: false,  // 預設不顯示
            show_professional_contact: false, // 預設不顯示

            // 其他資訊 - 預設部分顯示
            show_case_tags: true,
            show_remarks: true,
            show_attachments: true,
        }
    }
}

impl FieldVisibilitySettings {
    /// 2.0 把固定時段的兩個設定合成一個（畫布 A18）。
    /// 1.x 存下的設定只開其中一部分時，視為整組都開，才不會少顯示原本看得到的欄位。
    fn merged(mut self) -> Self {
        let schedule = self.show_recurr_day_of_week || self.show_recurr_start_time;
        self.show_recurr_day_of_week = schedule;
        self.show_recurr_start_time = schedule;
        self
    }
}

// --- 輔助函式：設定檔管理 ---
fn get_settings_path(app_handle: &AppHandle) -> PathBuf {
    let config_dir = app_handle.path().app_config_dir().unwrap();
    if !config_dir.exists() {
        fs::create_dir_all(&config_dir).expect("無法建立設定資料夾");
    }
    config_dir.join("settings.json")
}

// 取得 system 資料夾路徑（用於存放系統設定檔）
fn get_system_dir(app_handle: &AppHandle) -> PathBuf {
    let data_dir = get_data_dir(app_handle);
    let system_dir = data_dir.join("system");

    // 自動建立 system 資料夾（如果不存在）
    if !system_dir.exists() {
        fs::create_dir_all(&system_dir).expect("無法建立 system 資料夾");
    }

    system_dir
}

// 載入 UI 狀態
fn load_ui_state(app_handle: &AppHandle) -> UiState {
    let system_dir = get_system_dir(app_handle);
    let ui_state_path = system_dir.join("ui_state.json");

    if ui_state_path.exists() {
        let content = fs::read_to_string(&ui_state_path).unwrap_or_default();
        serde_json::from_str(&content).unwrap_or_default()
    } else {
        UiState::default()
    }
}

// 儲存 UI 狀態
fn save_ui_state(app_handle: &AppHandle, state: &UiState) -> Result<(), String> {
    let system_dir = get_system_dir(app_handle);
    let ui_state_path = system_dir.join("ui_state.json");

    let content = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
    fs::write(&ui_state_path, content).map_err(|e| e.to_string())?;
    Ok(())
}

// 載入欄位可見性設定 (v1.6.0)
fn load_field_visibility_settings(app_handle: &AppHandle) -> FieldVisibilitySettings {
    let system_dir = get_system_dir(app_handle);
    let field_visibility_path = system_dir.join("field_visibility.json");

    if field_visibility_path.exists() {
        let content = fs::read_to_string(&field_visibility_path).unwrap_or_default();
        serde_json::from_str::<FieldVisibilitySettings>(&content)
            .unwrap_or_default()
            .merged()
    } else {
        FieldVisibilitySettings::default()
    }
}

// 儲存欄位可見性設定 (v1.6.0)
fn save_field_visibility_settings_file(
    app_handle: &AppHandle,
    settings: &FieldVisibilitySettings,
) -> Result<(), String> {
    let system_dir = get_system_dir(app_handle);
    let field_visibility_path = system_dir.join("field_visibility.json");

    let content = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    // 先寫到旁邊的暫存檔再換過去：寫到一半失敗時，原本的設定還在
    let tmp = system_dir.join("field_visibility.json.tmp");
    fs::write(&tmp, content)
        .and_then(|_| fs::rename(&tmp, &field_visibility_path))
        .map_err(|e| {
            let _ = fs::remove_file(&tmp);
            e.to_string()
        })?;
    Ok(())
}

fn load_settings(app_handle: &AppHandle) -> AppSettings {
    let settings_path = get_settings_path(app_handle);
    if settings_path.exists() {
        let content = fs::read_to_string(&settings_path).unwrap_or_default();
        serde_json::from_str(&content).unwrap_or(AppSettings {
            custom_db_dir: None,
            donation_prompt_shown: None,
        })
    } else {
        AppSettings {
            custom_db_dir: None,
            donation_prompt_shown: None,
        }
    }
}

fn save_settings(app_handle: &AppHandle, settings: &AppSettings) -> Result<(), String> {
    let settings_path = get_settings_path(app_handle);
    let content = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(&settings_path, content).map_err(|e| e.to_string())?;
    Ok(())
}

// 自動遷移舊配置檔到 system 資料夾
fn migrate_config_files_to_system(app_handle: &AppHandle) {
    let data_dir = get_data_dir(app_handle);
    let system_dir = get_system_dir(app_handle);

    // 要遷移的檔案列表：(舊路徑來源函式, 檔案名稱)
    let files_to_migrate = vec![
        ("ui_state.json", data_dir.join("ui_state.json")),
        (
            "backup_settings.json",
            data_dir.join("backup_settings.json"),
        ),
    ];

    // 遷移從資料目錄根目錄的檔案
    for (filename, old_path) in files_to_migrate {
        let new_path = system_dir.join(filename);

        // 如果舊位置有檔案，且新位置沒有，則遷移
        if old_path.exists() && !new_path.exists() {
            if let Err(e) = fs::copy(&old_path, &new_path) {
                eprintln!("遷移 {} 失敗: {}", filename, e);
            } else {
                println!("已遷移 {} 到 system 資料夾", filename);
                // 遷移成功後，可選擇刪除舊檔案或保留作為備份
                // 這裡選擇保留舊檔案作為備份
            }
        }
    }

    // 遷移 field_visibility.json（從安裝路徑的 config_dir）
    let settings_path = get_settings_path(app_handle);
    let config_dir = settings_path.parent().unwrap();
    let old_field_visibility = config_dir.join("field_visibility.json");
    let new_field_visibility = system_dir.join("field_visibility.json");

    if old_field_visibility.exists() && !new_field_visibility.exists() {
        if let Err(e) = fs::copy(&old_field_visibility, &new_field_visibility) {
            eprintln!("遷移 field_visibility.json 失敗: {}", e);
        } else {
            println!("已遷移 field_visibility.json 到 system 資料夾");
            // 保留舊檔案作為備份
        }
    }
}

/// 背景自動整理：定期看一下資料庫有沒有待回收的空間，有就每次回收一小批。
///
/// 只在拿得到連線鎖時才做（`try_lock`），所以不會讓正在執行的操作等待；
/// 每批只需數毫秒，回收期間的操作最多等這一批。沒有登入時什麼都不做。
fn spawn_background_reclaim(app_handle: AppHandle) {
    use std::time::Duration;
    use theranotes_lib::tndb::maintenance::Reclaimer;

    // 沒有東西要回收時多久看一次；回收進行中每批之間的間隔
    const IDLE_INTERVAL: Duration = Duration::from_secs(15);
    const ACTIVE_INTERVAL: Duration = Duration::from_millis(250);

    std::thread::spawn(move || {
        let mut reclaimer = Reclaimer::new();
        loop {
            std::thread::sleep(if reclaimer.is_active() {
                ACTIVE_INTERVAL
            } else {
                IDLE_INTERVAL
            });
            let state = app_handle.state::<DbConnection>();
            let Ok(guard) = state.0.try_lock() else {
                continue;
            };
            if let Some(conn) = guard.as_ref() {
                if let Err(e) = reclaimer.step(conn) {
                    eprintln!("背景整理資料庫失敗（不影響使用）: {}", e);
                    reclaimer = Reclaimer::new();
                }
            } else {
                reclaimer = Reclaimer::new();
            }
        }
    });
}

// --- Tauri Commands ---

/// 密碼不正確時回傳給前端的代碼，畫面上的文字由前端依語言顯示。
const WRONG_PASSWORD: &str = "WRONG_PASSWORD";
/// 還原碼不正確時回傳給前端的代碼。
const RECOVERY_CODE_INCORRECT: &str = "RECOVERY_CODE_INCORRECT";

fn legacy_error(e: dbfile::UpgradeError) -> String {
    match e {
        dbfile::UpgradeError::WrongPasswordOrCorrupt => WRONG_PASSWORD.to_string(),
        other => other.to_string(),
    }
}

fn recovery_error(e: recovery::RecoveryError) -> String {
    match e {
        recovery::RecoveryError::WrongCode => RECOVERY_CODE_INCORRECT.to_string(),
        recovery::RecoveryError::WrongPassword => WRONG_PASSWORD.to_string(),
        other => other.to_string(),
    }
}

/// 登入前畫面需要的資料庫資訊。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DatabaseLocation {
    /// 資料庫檔案的完整路徑
    path: String,
    /// 檔案是否存在（找不到時畫面改為引導重新指定位置）
    exists: bool,
    /// 檔案內是否有還原資料，也就是能不能用還原碼重設密碼
    recovery_available: bool,
}

/// 目前設定的資料庫位置。不需要登入，也不會開啟資料庫。
#[tauri::command]
fn database_location(db_path: State<DbPath>) -> DatabaseLocation {
    let path = db_path.0.lock().unwrap().clone();
    let recovery_available = dbfile::has_tndb_extension(&path)
        && recovery::read_header_file(&path)
            .is_ok_and(|(header, _)| header.slots.iter().any(Option::is_some));
    DatabaseLocation {
        exists: path.exists(),
        path: path.to_string_lossy().to_string(),
        recovery_available,
    }
}

#[tauri::command]
fn unlock_database(
    password: String,
    app_handle: AppHandle,
    db_path: State<DbPath>,
    db_conn: State<DbConnection>,
    create_if_not_exists: Option<bool>,
    confirm_upgrade: Option<bool>,
) -> Result<(), String> {
    // 升級既有資料庫前需要使用者確認（升級後無法再以舊版開啟）。尚未確認時回傳
    // UPGRADE_CONFIRMATION_REQUIRED，由介面詢問後帶 confirm_upgrade 再呼叫一次。
    let upgrade_confirmed = confirm_upgrade.unwrap_or(false);
    let mut converted_from_legacy = false;
    // 密碼用畢後從記憶體清除
    let password = Zeroizing::new(password);
    let mut current_path = db_path.0.lock().unwrap().clone();

    // v1.6.x 的 .db：先升級成 .tndb（原檔保留不動），之後都使用 .tndb
    if !dbfile::has_tndb_extension(&current_path) {
        if current_path.exists() {
            let already_converted = current_path.with_extension("tndb").exists();
            if !already_converted && !upgrade_confirmed {
                // 先確認密碼正確，才詢問是否升級
                dbfile::check_legacy_password(&current_path, &password).map_err(legacy_error)?;
                return Err("UPGRADE_CONFIRMATION_REQUIRED".to_string());
            }
            current_path =
                dbfile::upgrade_legacy(&current_path, &password).map_err(legacy_error)?;
            converted_from_legacy = !already_converted;
            println!("已將舊版資料庫升級為: {}", current_path.display());
        } else {
            current_path = current_path.with_extension("tndb");
        }
        *db_path.0.lock().unwrap() = current_path.clone();
    }

    // 檢查資料庫檔案是否存在
    let db_exists = current_path.exists();
    let should_create = create_if_not_exists.unwrap_or(false);

    // 如果檔案不存在且不允許創建,返回錯誤
    if !db_exists && !should_create {
        return Err("DB_FILE_NOT_FOUND".to_string());
    }

    let conn = dbfile::open_file(&current_path).map_err(|e| e.to_string())?;
    conn.pragma_update(None, "key", password.as_str())
        .map_err(|e| e.to_string())?;
    if !db_exists {
        // 新資料庫：漸進式回收必須在建立第一張資料表之前設定
        theranotes_lib::tndb::maintenance::prepare_new_database(&conn)
            .map_err(|e| e.to_string())?;
    }

    // 如果是新創建的資料庫,需要驗證密碼是否設定成功
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))
        .map_err(|e| {
            if e.to_string().contains("unauthorized")
                || e.to_string().contains("file is not a database")
            {
                if db_exists {
                    WRONG_PASSWORD.to_string()
                } else {
                    "密碼設定失敗".to_string()
                }
            } else {
                e.to_string()
            }
        })?;

    if db_exists && !upgrade_confirmed {
        let pending = theranotes_lib::upgrade::pending_upgrade(&conn).map_err(|e| e.to_string())?;
        if pending.is_some() {
            return Err("UPGRADE_CONFIRMATION_REQUIRED".to_string());
        }
    }

    if db_exists {
        println!("密碼驗證成功。");
        // 既有的資料庫若還沒設為漸進式回收，切換過去（需要重寫檔案一次，之後不會再做）。
        // 失敗（例如磁碟空間不足）不影響登入，下次登入再試。
        match theranotes_lib::tndb::maintenance::ensure_incremental(&conn) {
            Ok(true) => println!("已將資料庫設為漸進式回收空間。"),
            Ok(false) => {}
            Err(e) => eprintln!("設定漸進式回收失敗（不影響使用）: {}", e),
        }
    } else {
        println!("新資料庫創建成功。");
    }

    // 執行資料庫遷移 (自動升級到最新版本)
    // 升級前先留一份備份；剛由 .db 轉換出來的檔案不必（原本的 .db 就是備份）。
    // 任何一步失敗都整體退回，資料庫維持升級前的樣子。
    let backup = theranotes_lib::upgrade::migrate_with_backup(
        &conn,
        &current_path,
        !converted_from_legacy,
        None,
    )
    .map_err(|e| e.to_string())?;
    if let Some(path) = backup {
        println!("升級前的備份: {}", path.display());
    }
    println!("資料庫遷移檢查完成！");

    if !db_exists {
        // 新資料庫：記下設定密碼的日期（只供設定頁顯示，失敗不影響使用）
        let _ = security::record_today(&conn, security::PASSWORD_CHANGED_KEY);
    }

    // 已發放還原碼的資料庫：登入後在背景比對檔頭的還原資料
    let recovery_salt = match recovery::needs_reconcile(&conn) {
        Ok(true) => recovery::db_salt(&conn).ok(),
        _ => None,
    };

    *db_conn.0.lock().unwrap() = Some(conn);
    println!("資料庫連線已存入全域狀態。");

    let health = app_handle.state::<RecoveryHealth>();
    match recovery_salt {
        Some(salt) => {
            *health.0.lock().unwrap() = "unknown";
            spawn_recovery_check(app_handle.clone(), password, salt);
        }
        None => *health.0.lock().unwrap() = "not_issued",
    }

    Ok(())
}

/// 登入後在背景比對檔頭的還原資料，壞掉或過期的那一份用完好的補回。
///
/// 由密碼導出金鑰需要一點時間，所以不放在登入流程裡等；結果存進 [`RecoveryHealth`]。
/// 失敗不影響使用，下次登入會再檢查。
fn spawn_recovery_check(
    app_handle: AppHandle,
    password: Zeroizing<String>,
    salt: recovery::DbSalt,
) {
    std::thread::spawn(move || {
        let key = recovery::derive_db_key(&password, &salt);
        drop(password);
        let state = app_handle.state::<DbConnection>();
        let guard = state.0.lock().unwrap();
        let Some(conn) = guard.as_ref() else {
            return;
        };
        let result = match recovery::reconcile(conn, &key) {
            Ok(recovery::Health::NotIssued) => "not_issued",
            Ok(recovery::Health::Healthy) => "healthy",
            Ok(recovery::Health::Repaired) => {
                println!("還原資料有一份損壞或過期，已用完好的一份補回。");
                "repaired"
            }
            Ok(recovery::Health::Lost) => {
                eprintln!("檔頭的還原資料無法使用，已清除；需要重新產生還原碼。");
                "lost"
            }
            Err(e) => {
                eprintln!("檢查還原資料失敗（不影響使用）: {}", e);
                "unknown"
            }
        };
        *app_handle.state::<RecoveryHealth>().0.lock().unwrap() = result;
    });
}

#[tauri::command]
fn list_cases(db_conn: State<DbConnection>) -> Result<Vec<Case>, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;

    // [修改] 明確列出所有要查詢的欄位，這是一個好習慣
    let mut stmt = conn
        .prepare(
            "
        SELECT
            id, client_id, name, gender, birth_date, identifier_no,
            phone, email, address,
            risk_level, report_status, case_status, case_manager,
            case_open_date, case_close_date, case_close_reason, case_source,
            is_recorded, recurr_day_of_week, recurr_start_time, is_flexible_time,
            counseling_location,
            emergency_contact_name, emergency_contact_relation, emergency_contact_phone,
            occupation, education_level, department,
            family_situation, family_genogram,
            service_plan,
            case_conceptualization, psychiatric_diagnosis, medication, medical_history,
            related_person_name, related_person_role, professional_contact,
            case_tags, remarks, attachment_1, attachment_2, attachment_3,
            created_at
        FROM cases ORDER BY created_at DESC
    ",
        )
        .map_err(|e| e.to_string())?;

    let cases_iter = stmt
        .query_map([], |row| {
            Ok(Case {
                id: row.get(0)?,
                client_id: text_or_empty(row, 1)?,
                name: row.get(2)?,
                gender: text_or_empty(row, 3)?,
                birth_date: text_or_empty(row, 4)?,
                identifier_no: text_or_empty(row, 5)?,
                phone: row.get(6)?,
                email: row.get(7)?,
                address: row.get(8)?,
                risk_level: row.get(9)?,
                report_status: row.get(10)?,
                case_status: row.get(11)?,
                case_manager: row.get(12)?,
                case_open_date: row.get(13)?,
                case_close_date: row.get(14)?,
                case_close_reason: row.get(15)?,
                case_source: row.get(16)?,
                is_recorded: integer_or_zero(row, 17)?,
                recurr_day_of_week: row.get(18)?,
                recurr_start_time: row.get(19)?,
                is_flexible_time: row.get(20)?,
                counseling_location: row.get(21)?,
                emergency_contact_name: row.get(22)?,
                emergency_contact_relation: row.get(23)?,
                emergency_contact_phone: row.get(24)?,
                occupation: row.get(25)?,
                education_level: row.get(26)?,
                department: row.get(27)?,
                family_situation: row.get(28)?,
                family_genogram: row.get(29)?,
                service_plan: row.get(30)?,
                case_conceptualization: row.get(31)?,
                psychiatric_diagnosis: row.get(32)?,
                medication: row.get(33)?,
                medical_history: row.get(34)?,
                related_person_name: row.get(35)?,
                related_person_role: row.get(36)?,
                professional_contact: row.get(37)?,
                case_tags: row.get(38)?,
                remarks: row.get(39)?,
                attachment_1: row.get(40)?,
                attachment_2: row.get(41)?,
                attachment_3: row.get(42)?,
                leave_count: None, // 在 list_cases 中不計算請假次數以提升效能
                created_at: row.get(43)?,
                attachment_names: Vec::new(),
            })
        })
        .map_err(|e| e.to_string())?;

    let mut cases = Vec::new();
    for case_result in cases_iter {
        cases.push(case_result.map_err(|e| e.to_string())?);
    }

    Ok(cases)
}

#[tauri::command]
fn get_case_details(id: i64, db_conn: State<DbConnection>) -> Result<Case, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;

    let mut stmt = conn
        .prepare(
            "
        SELECT
            id, client_id, name, gender, birth_date, identifier_no,
            phone, email, address,
            risk_level, report_status, case_status, case_manager,
            case_open_date, case_close_date, case_close_reason, case_source,
            is_recorded, recurr_day_of_week, recurr_start_time, is_flexible_time,
            counseling_location,
            emergency_contact_name, emergency_contact_relation, emergency_contact_phone,
            occupation, education_level, department,
            family_situation, family_genogram,
            service_plan,
            case_conceptualization, psychiatric_diagnosis, medication, medical_history,
            related_person_name, related_person_role, professional_contact,
            case_tags, remarks, attachment_1, attachment_2, attachment_3,
            created_at
        FROM cases WHERE id = ?1
    ",
        )
        .map_err(|e| e.to_string())?;

    let mut case = stmt
        .query_row([id], |row| {
            Ok(Case {
                id: row.get(0)?,
                client_id: text_or_empty(row, 1)?,
                name: row.get(2)?,
                gender: text_or_empty(row, 3)?,
                birth_date: text_or_empty(row, 4)?,
                identifier_no: text_or_empty(row, 5)?,
                phone: row.get(6)?,
                email: row.get(7)?,
                address: row.get(8)?,
                risk_level: row.get(9)?,
                report_status: row.get(10)?,
                case_status: row.get(11)?,
                case_manager: row.get(12)?,
                case_open_date: row.get(13)?,
                case_close_date: row.get(14)?,
                case_close_reason: row.get(15)?,
                case_source: row.get(16)?,
                is_recorded: integer_or_zero(row, 17)?,
                recurr_day_of_week: row.get(18)?,
                recurr_start_time: row.get(19)?,
                is_flexible_time: row.get(20)?,
                counseling_location: row.get(21)?,
                emergency_contact_name: row.get(22)?,
                emergency_contact_relation: row.get(23)?,
                emergency_contact_phone: row.get(24)?,
                occupation: row.get(25)?,
                education_level: row.get(26)?,
                department: row.get(27)?,
                family_situation: row.get(28)?,
                family_genogram: row.get(29)?,
                service_plan: row.get(30)?,
                case_conceptualization: row.get(31)?,
                psychiatric_diagnosis: row.get(32)?,
                medication: row.get(33)?,
                medical_history: row.get(34)?,
                related_person_name: row.get(35)?,
                related_person_role: row.get(36)?,
                professional_contact: row.get(37)?,
                case_tags: row.get(38)?,
                remarks: row.get(39)?,
                attachment_1: row.get(40)?,
                attachment_2: row.get(41)?,
                attachment_3: row.get(42)?,
                leave_count: None, // 將在下方計算
                created_at: row.get(43)?,
                attachment_names: Vec::new(),
            })
        })
        .map_err(|e| e.to_string())?;

    // 計算請假次數（status = 'cancelled' 的預約記錄）
    let leave_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM appointments WHERE case_id = ?1 AND status = 'cancelled'",
            [id],
            |row| row.get(0),
        )
        .unwrap_or(0);

    case.leave_count = Some(leave_count);

    Ok(case)
}

#[tauri::command]
fn update_case(case_data: Case, db_conn: State<DbConnection>) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;

    conn.execute(
        "UPDATE cases SET
            client_id = ?1, name = ?2, gender = ?3, birth_date = ?4, identifier_no = ?5,
            phone = ?6, email = ?7, address = ?8,
            risk_level = ?9, report_status = ?10, case_status = ?11,
            case_manager = ?12, case_open_date = ?13, case_close_date = ?14,
            case_close_reason = ?15, case_source = ?16,
            is_recorded = ?17, recurr_day_of_week = ?18,
            recurr_start_time = ?19, is_flexible_time = ?20, counseling_location = ?21,
            emergency_contact_name = ?22, emergency_contact_relation = ?23, emergency_contact_phone = ?24,
            occupation = ?25, education_level = ?26, department = ?27,
            family_situation = ?28, family_genogram = ?29,
            service_plan = ?30,
            case_conceptualization = ?31, psychiatric_diagnosis = ?32, medication = ?33, medical_history = ?34,
            related_person_name = ?35, related_person_role = ?36, professional_contact = ?37,
            case_tags = ?38, remarks = ?39, attachment_1 = ?40, attachment_2 = ?41, attachment_3 = ?42
         WHERE id = ?43",
        rusqlite::params![
            case_data.client_id, case_data.name, case_data.gender, case_data.birth_date,
            case_data.identifier_no,
            case_data.phone, case_data.email, case_data.address,
            case_data.risk_level, case_data.report_status, case_data.case_status,
            case_data.case_manager, case_data.case_open_date, case_data.case_close_date,
            case_data.case_close_reason, case_data.case_source,
            case_data.is_recorded, case_data.recurr_day_of_week, case_data.recurr_start_time,
            case_data.is_flexible_time, case_data.counseling_location,
            case_data.emergency_contact_name, case_data.emergency_contact_relation, case_data.emergency_contact_phone,
            case_data.occupation, case_data.education_level, case_data.department,
            case_data.family_situation, case_data.family_genogram,
            case_data.service_plan,
            case_data.case_conceptualization, case_data.psychiatric_diagnosis, case_data.medication, case_data.medical_history,
            case_data.related_person_name, case_data.related_person_role, case_data.professional_contact,
            case_data.case_tags, case_data.remarks, case_data.attachment_1, case_data.attachment_2, case_data.attachment_3,
            case_data.id
        ],
    ).map_err(|e| e.to_string())?;

    println!("成功更新個案");
    Ok(())
}

#[tauri::command]
fn add_case(
    // 基本資訊
    client_id: String,
    name: String,
    gender: String,
    birth_date: String,
    identifier_no: String,
    // 聯絡方式
    phone: Option<String>,
    email: Option<String>,
    address: Option<String>,
    // 個案管理
    risk_level: Option<String>,
    report_status: Option<String>,
    case_status: String,
    case_manager: Option<String>,
    case_open_date: Option<String>,
    case_close_date: Option<String>,
    case_close_reason: Option<String>,
    case_source: Option<String>,
    // 晤談資訊
    is_recorded: bool,
    recurr_day_of_week: Option<i64>,
    recurr_start_time: Option<String>,
    is_flexible_time: bool,
    counseling_location: Option<String>,
    // 緊急聯絡人
    emergency_contact_name: Option<String>,
    emergency_contact_relation: Option<String>,
    emergency_contact_phone: Option<String>,
    // 專業背景
    occupation: Option<String>,
    education_level: Option<String>,
    department: Option<String>,
    // 家庭背景
    family_situation: Option<String>,
    family_genogram: Option<String>,
    // 服務資訊
    service_plan: Option<String>,
    // 臨床資訊
    case_conceptualization: Option<String>,
    psychiatric_diagnosis: Option<String>,
    medication: Option<String>,
    medical_history: Option<String>,
    // 相關人員
    related_person_name: Option<String>,
    related_person_role: Option<String>,
    professional_contact: Option<String>,
    // 其他資訊
    case_tags: Option<String>,
    remarks: Option<String>,
    attachment_1: Option<String>,
    attachment_2: Option<String>,
    attachment_3: Option<String>,
    // State
    db_conn: State<DbConnection>,
) -> Result<i64, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;

    conn.execute(
        "INSERT INTO cases (
            client_id, name, gender, birth_date, identifier_no,
            phone, email, address,
            risk_level, report_status, case_status, case_manager,
            case_open_date, case_close_date, case_close_reason, case_source,
            is_recorded, recurr_day_of_week, recurr_start_time, is_flexible_time,
            counseling_location,
            emergency_contact_name, emergency_contact_relation, emergency_contact_phone,
            occupation, education_level, department,
            family_situation, family_genogram,
            service_plan,
            case_conceptualization, psychiatric_diagnosis, medication, medical_history,
            related_person_name, related_person_role, professional_contact,
            case_tags, remarks, attachment_1, attachment_2, attachment_3
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30, ?31, ?32, ?33, ?34, ?35, ?36, ?37, ?38, ?39, ?40, ?41, ?42)",
        rusqlite::params![
            client_id, name, gender, birth_date, identifier_no,
            phone, email, address,
            risk_level, report_status, case_status, case_manager,
            case_open_date, case_close_date, case_close_reason, case_source,
            is_recorded, recurr_day_of_week, recurr_start_time, is_flexible_time,
            counseling_location,
            emergency_contact_name, emergency_contact_relation, emergency_contact_phone,
            occupation, education_level, department,
            family_situation, family_genogram,
            service_plan,
            case_conceptualization, psychiatric_diagnosis, medication, medical_history,
            related_person_name, related_person_role, professional_contact,
            case_tags, remarks, attachment_1, attachment_2, attachment_3
        ],
    ).map_err(|e| e.to_string())?;

    println!("成功新增個案");
    // 回傳新個案的編號，前端接著把附件掛到這個個案
    Ok(conn.last_insert_rowid())
}

// 可能要逐一比對並刪除舊版的附件，不在主執行緒上執行
#[tauri::command(async)]
fn delete_case(id: i64, app_handle: AppHandle, db_conn: State<DbConnection>) -> Result<(), String> {
    let db_dir = current_db_dir(&app_handle)?;
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;

    // 附件先刪：舊版留在磁碟上的檔案刪不掉時就停在這裡，個案的其他資料都還在
    theranotes_lib::attachments::delete_for_case(conn, &db_dir, id).map_err(attachment_error)?;

    // 行事曆上這位個案的調整
    theranotes_lib::calendar::forget_case(conn, id).map_err(|e| e.code())?;

    // 先刪除這個個案與其紀錄留下的草稿（要在刪除紀錄之前）
    theranotes_lib::drafts::discard_for_case(conn, id).map_err(|e| e.to_string())?;
    theranotes_lib::today::forget_case(conn, id).map_err(|e| e.to_string())?;
    theranotes_lib::sidebar::forget_case(conn, id).map_err(|e| e.code())?;

    // 先刪除關聯的諮商紀錄
    conn.execute(
        "DELETE FROM sessions WHERE case_id = ?1",
        rusqlite::params![id],
    )
    .map_err(|e| e.to_string())?;

    // 再刪除個案本身
    let rows_affected = conn
        .execute("DELETE FROM cases WHERE id = ?1", rusqlite::params![id])
        .map_err(|e| e.to_string())?;

    if rows_affected == 0 {
        return Err("找不到指定的個案".to_string());
    }

    println!("成功刪除個案 ID: {}", id);
    Ok(())
}

// --- 諮商紀錄 CRUD Commands ---

#[tauri::command]
fn add_session(
    case_id: i64,
    session_date: String,
    session_time: String,
    title: String,
    notes: String,
    psychologist_notes: String,
    db_conn: State<DbConnection>,
) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;

    conn.execute(
        "INSERT INTO sessions (case_id, session_date, session_time, title, notes, psychologist_notes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        rusqlite::params![case_id, session_date, session_time, title, notes, psychologist_notes],
    ).map_err(|e| e.to_string())?;

    println!("成功新增諮商紀錄，個案 ID: {}", case_id);
    Ok(())
}

#[tauri::command]
fn list_sessions(case_id: i64, db_conn: State<DbConnection>) -> Result<Vec<Session>, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;

    let mut stmt = conn.prepare(
        "SELECT id, case_id, session_date, session_time, title, notes, psychologist_notes, created_at
         FROM sessions WHERE case_id = ?1 ORDER BY session_date DESC"
    ).map_err(|e| e.to_string())?;

    let sessions_iter = stmt
        .query_map([case_id], |row| {
            Ok(Session {
                id: row.get(0)?,
                case_id: row.get(1)?,
                session_date: row.get(2)?,
                session_time: row.get(3)?,
                title: row.get(4)?,
                notes: row.get(5)?,
                psychologist_notes: row.get(6)?,
                created_at: row.get(7)?,
            })
        })
        .map_err(|e| e.to_string())?;

    let mut sessions = Vec::new();
    for session_result in sessions_iter {
        sessions.push(session_result.map_err(|e| e.to_string())?);
    }

    Ok(sessions)
}

#[tauri::command]
fn get_session_details(id: i64, db_conn: State<DbConnection>) -> Result<Session, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;

    let session = conn.query_row(
        "SELECT id, case_id, session_date, session_time, title, notes, psychologist_notes, created_at
         FROM sessions WHERE id = ?1",
        [id],
        |row| {
            Ok(Session {
                id: row.get(0)?,
                case_id: row.get(1)?,
                session_date: row.get(2)?,
                session_time: row.get(3)?,
                title: row.get(4)?,
                notes: row.get(5)?,
                psychologist_notes: row.get(6)?,
                created_at: row.get(7)?,
            })
        }
    ).map_err(|e| e.to_string())?;

    Ok(session)
}

#[tauri::command]
fn update_session(session_data: Session, db_conn: State<DbConnection>) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;

    conn.execute(
        "UPDATE sessions SET session_date = ?1, session_time = ?2, title = ?3, notes = ?4, psychologist_notes = ?5
         WHERE id = ?6",
        rusqlite::params![
            session_data.session_date,
            session_data.session_time,
            session_data.title,
            session_data.notes,
            session_data.psychologist_notes,
            session_data.id
        ],
    ).map_err(|e| e.to_string())?;

    println!("成功更新諮商紀錄 ID: {}", session_data.id);
    Ok(())
}

#[tauri::command]
fn delete_session(id: i64, db_conn: State<DbConnection>) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;

    theranotes_lib::drafts::discard_for_session(conn, id).map_err(|e| e.to_string())?;
    theranotes_lib::attachments::detach_session(conn, id).map_err(|e| e.to_string())?;

    let rows_affected = conn
        .execute("DELETE FROM sessions WHERE id = ?1", rusqlite::params![id])
        .map_err(|e| e.to_string())?;

    if rows_affected == 0 {
        return Err("找不到指定的諮商紀錄".to_string());
    }

    println!("成功刪除諮商紀錄 ID: {}", id);
    Ok(())
}

// --- 表單草稿 Commands ---
// 草稿存在加密資料庫的 drafts 資料表，規則見 theranotes_lib::drafts

#[tauri::command]
fn load_draft(
    kind: String,
    case_id: Option<i64>,
    session_id: Option<i64>,
    db_conn: State<DbConnection>,
) -> Result<Option<String>, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    let target = theranotes_lib::drafts::Target::new(&kind, case_id, session_id);
    theranotes_lib::drafts::load(conn, target).map_err(|e| e.to_string())
}

#[tauri::command]
fn save_draft(
    kind: String,
    case_id: Option<i64>,
    session_id: Option<i64>,
    content: String,
    db_conn: State<DbConnection>,
) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    let target = theranotes_lib::drafts::Target::new(&kind, case_id, session_id);
    theranotes_lib::drafts::save(conn, target, &content).map_err(|e| e.to_string())
}

#[tauri::command]
fn discard_draft(
    kind: String,
    case_id: Option<i64>,
    session_id: Option<i64>,
    db_conn: State<DbConnection>,
) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    let target = theranotes_lib::drafts::Target::new(&kind, case_id, session_id);
    theranotes_lib::drafts::discard(conn, target).map_err(|e| e.to_string())
}

/// 把舊版留在 localStorage 的草稿（鍵名與內容）移進資料庫，回傳移入的份數。
/// 成功後前端才會清除 localStorage 裡的草稿。
#[tauri::command]
fn import_legacy_drafts(
    entries: Vec<(String, String)>,
    db_conn: State<DbConnection>,
) -> Result<usize, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    theranotes_lib::drafts::import_legacy(conn, &entries).map_err(|e| e.to_string())
}

// --- 今日頁 ---

/// 今日頁的資料：一段日期內的紀錄、各個案在今天之前的紀錄筆數、被隱藏的待補紀錄
#[tauri::command]
fn today_data(
    from: String,
    to: String,
    today: String,
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::today::TodayData, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    theranotes_lib::today::load(conn, &from, &to, &today).map_err(|e| e.to_string())
}

/// 隱藏一筆待補紀錄。hidden_until 是本地時間 YYYY-MM-DDTHH:MM，不給表示一直隱藏
#[tauri::command]
fn dismiss_pending_record(
    case_id: i64,
    session_date: String,
    hidden_until: Option<String>,
    db_conn: State<DbConnection>,
) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    theranotes_lib::today::dismiss(conn, case_id, &session_date, hidden_until.as_deref())
        .map_err(|e| e.to_string())
}

/// 待補紀錄的範圍與每次晤談預設的長度
#[tauri::command]
fn get_schedule_preferences(
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::preferences::SchedulePreferences, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    Ok(theranotes_lib::preferences::load(conn))
}

/// 儲存後回傳實際存入的值（超出範圍的會收回範圍內）
#[tauri::command]
fn save_schedule_preferences(
    pending_days: u32,
    session_minutes: u32,
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::preferences::SchedulePreferences, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    theranotes_lib::preferences::save(
        conn,
        theranotes_lib::preferences::SchedulePreferences {
            pending_days,
            session_minutes,
        },
    )
    .map_err(|e| e.to_string())
}

/// 設定頁「一般」：開啟程式後的頁面、待補紀錄的「隱藏」按鈕
#[tauri::command]
fn get_general_preferences(
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::preferences::GeneralPreferences, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    Ok(theranotes_lib::preferences::load_general(conn))
}

/// 儲存後回傳實際存入的值（超出範圍的會收回範圍內）
#[tauri::command]
fn save_general_preferences(
    preferences: theranotes_lib::preferences::GeneralPreferences,
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::preferences::GeneralPreferences, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    theranotes_lib::preferences::save_general(conn, preferences).map_err(|e| e.to_string())
}

/// 設定頁「側欄」：區塊的順序與顯示、最近開啟筆數、名稱顯示方式、數字
#[tauri::command]
fn get_sidebar_preferences(
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::preferences::SidebarPreferences, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    Ok(theranotes_lib::preferences::load_sidebar(conn))
}

/// 儲存後回傳實際存入的值（認不得的區塊會拿掉）
#[tauri::command]
fn save_sidebar_preferences(
    preferences: theranotes_lib::preferences::SidebarPreferences,
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::preferences::SidebarPreferences, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    theranotes_lib::preferences::save_sidebar(conn, preferences).map_err(|e| e.to_string())
}

/// 設定頁「外觀與語言」：日期格式
#[tauri::command]
fn get_format_preferences(
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::preferences::FormatPreferences, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    Ok(theranotes_lib::preferences::load_format(conn))
}

#[tauri::command]
fn save_format_preferences(
    preferences: theranotes_lib::preferences::FormatPreferences,
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::preferences::FormatPreferences, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    theranotes_lib::preferences::save_format(conn, preferences).map_err(|e| e.to_string())
}

/// 介面縮放（設定頁「外觀與語言」與 Ctrl 加滑鼠滾輪）。用 webview 本身的縮放，
/// 畫面座標與滑鼠位置才會一致。macOS 11 之前的系統沒有這個功能，回傳錯誤，前端改用 CSS 縮放。
#[tauri::command]
fn set_interface_zoom(webview: tauri::Webview, scale: f64) -> Result<(), String> {
    if !(0.5..=2.0).contains(&scale) {
        return Err("縮放比例超出範圍".to_string());
    }
    if !native_zoom_supported() {
        return Err("unsupported".to_string());
    }
    webview.set_zoom(scale).map_err(|e| e.to_string())
}

/// WKWebView 的 pageZoom 從 macOS 11 起才有，舊系統呼叫會讓程式結束
#[cfg(target_os = "macos")]
fn native_zoom_supported() -> bool {
    use std::sync::OnceLock;
    static SUPPORTED: OnceLock<bool> = OnceLock::new();
    *SUPPORTED.get_or_init(|| {
        std::process::Command::new("sw_vers")
            .arg("-productVersion")
            .output()
            .ok()
            .and_then(|output| String::from_utf8(output.stdout).ok())
            .and_then(|version| version.trim().split('.').next()?.parse::<u32>().ok())
            .is_some_and(|major| major >= 11)
    })
}

#[cfg(not(target_os = "macos"))]
fn native_zoom_supported() -> bool {
    true
}

// --- 側欄：釘選、自訂群組、最近開啟 ---
// 失敗時回傳代碼（例如 GROUP_NAME_TAKEN），由前端對應成文字。

/// 側欄要顯示的釘選、群組與最近開啟
#[tauri::command]
fn sidebar_data(
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::sidebar::SidebarData, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    theranotes_lib::sidebar::load(conn).map_err(|e| e.code())
}

#[tauri::command]
fn set_case_pinned(case_id: i64, pinned: bool, db_conn: State<DbConnection>) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    theranotes_lib::sidebar::set_pinned(conn, case_id, pinned).map_err(|e| e.code())
}

/// 新增群組並回傳編號
#[tauri::command]
fn create_case_group(name: String, db_conn: State<DbConnection>) -> Result<i64, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    theranotes_lib::sidebar::create_group(conn, &name).map_err(|e| e.code())
}

#[tauri::command]
fn rename_case_group(
    group_id: i64,
    name: String,
    db_conn: State<DbConnection>,
) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    theranotes_lib::sidebar::rename_group(conn, group_id, &name).map_err(|e| e.code())
}

/// 刪除群組；群組裡的個案不受影響
#[tauri::command]
fn delete_case_group(group_id: i64, db_conn: State<DbConnection>) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    theranotes_lib::sidebar::delete_group(conn, group_id).map_err(|e| e.code())
}

#[tauri::command]
fn set_case_group_collapsed(
    group_id: i64,
    collapsed: bool,
    db_conn: State<DbConnection>,
) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    theranotes_lib::sidebar::set_group_collapsed(conn, group_id, collapsed).map_err(|e| e.code())
}

#[tauri::command]
fn reorder_case_groups(group_ids: Vec<i64>, db_conn: State<DbConnection>) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    theranotes_lib::sidebar::reorder_groups(conn, &group_ids).map_err(|e| e.code())
}

/// 這位個案是否釘選、屬於哪些群組
#[tauri::command]
fn case_placement(
    case_id: i64,
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::sidebar::CasePlacement, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    theranotes_lib::sidebar::placement_of(conn, case_id).map_err(|e| e.code())
}

#[tauri::command]
fn set_case_groups(
    case_id: i64,
    group_ids: Vec<i64>,
    db_conn: State<DbConnection>,
) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    theranotes_lib::sidebar::set_case_groups(conn, case_id, &group_ids).map_err(|e| e.code())
}

#[tauri::command]
fn record_recent_case(case_id: i64, db_conn: State<DbConnection>) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    theranotes_lib::sidebar::record_recent(conn, case_id).map_err(|e| e.code())
}

#[tauri::command]
fn clear_recent_cases(db_conn: State<DbConnection>) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    theranotes_lib::sidebar::clear_recent(conn).map_err(|e| e.code())
}

// --- 預約管理 CRUD Commands ---

#[tauri::command]
fn add_appointment(
    case_id: i64,
    appointment_date: String,
    appointment_time: String,
    duration: i64,
    status: String,
    is_from_recurring: bool,
    notes: String,
    db_conn: State<DbConnection>,
) -> Result<i64, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;

    conn.execute(
        "INSERT INTO appointments (case_id, appointment_date, appointment_time, duration, status, is_from_recurring, notes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        rusqlite::params![
            case_id,
            appointment_date,
            appointment_time,
            duration,
            status,
            is_from_recurring as i64,
            notes
        ],
    ).map_err(|e| e.to_string())?;

    let appointment_id = conn.last_insert_rowid();
    println!("成功新增預約");
    Ok(appointment_id)
}

#[tauri::command]
fn list_appointments_by_date_range(
    start_date: String,
    end_date: String,
    db_conn: State<DbConnection>,
) -> Result<Vec<Appointment>, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;

    let mut stmt = conn
        .prepare(
            "SELECT id, case_id, appointment_date, appointment_time, duration, status,
                is_from_recurring, notes, created_at, updated_at
         FROM appointments
         WHERE appointment_date BETWEEN ?1 AND ?2
         ORDER BY appointment_date, appointment_time",
        )
        .map_err(|e| e.to_string())?;

    let appointments_iter = stmt
        .query_map([&start_date, &end_date], |row| {
            Ok(Appointment {
                id: row.get(0)?,
                case_id: row.get(1)?,
                appointment_date: row.get(2)?,
                appointment_time: row.get(3)?,
                duration: row.get(4)?,
                status: row.get(5)?,
                is_from_recurring: row.get(6)?,
                notes: row.get(7)?,
                created_at: row.get(8)?,
                updated_at: row.get(9)?,
            })
        })
        .map_err(|e| e.to_string())?;

    let mut appointments = Vec::new();
    for appointment_result in appointments_iter {
        appointments.push(appointment_result.map_err(|e| e.to_string())?);
    }

    Ok(appointments)
}

#[tauri::command]
fn get_case_appointments(
    case_id: i64,
    db_conn: State<DbConnection>,
) -> Result<Vec<Appointment>, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;

    let mut stmt = conn
        .prepare(
            "SELECT id, case_id, appointment_date, appointment_time, duration, status,
                is_from_recurring, notes, created_at, updated_at
         FROM appointments
         WHERE case_id = ?1
         ORDER BY appointment_date DESC, appointment_time DESC",
        )
        .map_err(|e| e.to_string())?;

    let appointments_iter = stmt
        .query_map([case_id], |row| {
            Ok(Appointment {
                id: row.get(0)?,
                case_id: row.get(1)?,
                appointment_date: row.get(2)?,
                appointment_time: row.get(3)?,
                duration: row.get(4)?,
                status: row.get(5)?,
                is_from_recurring: row.get(6)?,
                notes: row.get(7)?,
                created_at: row.get(8)?,
                updated_at: row.get(9)?,
            })
        })
        .map_err(|e| e.to_string())?;

    let mut appointments = Vec::new();
    for appointment_result in appointments_iter {
        appointments.push(appointment_result.map_err(|e| e.to_string())?);
    }

    Ok(appointments)
}

#[tauri::command]
fn update_appointment(
    appointment_data: Appointment,
    db_conn: State<DbConnection>,
) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;

    conn.execute(
        "UPDATE appointments SET
            appointment_date = ?1, appointment_time = ?2, duration = ?3, status = ?4,
            notes = ?5, updated_at = datetime('now', 'localtime')
         WHERE id = ?6",
        rusqlite::params![
            appointment_data.appointment_date,
            appointment_data.appointment_time,
            appointment_data.duration,
            appointment_data.status,
            appointment_data.notes,
            appointment_data.id
        ],
    )
    .map_err(|e| e.to_string())?;

    println!("成功更新預約");
    Ok(())
}

#[tauri::command]
fn delete_appointment(id: i64, db_conn: State<DbConnection>) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;

    let rows_affected = conn
        .execute(
            "DELETE FROM appointments WHERE id = ?1",
            rusqlite::params![id],
        )
        .map_err(|e| e.to_string())?;

    if rows_affected == 0 {
        return Err("找不到指定的預約".to_string());
    }

    println!("成功刪除預約 ID: {}", id);
    Ok(())
}

// --- 行事曆（#70）：整週換掉個案的調整、其他行程 ---

/// 把個案在 `from` 到 `to` 之間的調整整個換成 `rows`（空的就是還原），回傳換掉之前的資料。
#[tauri::command]
fn replace_week_appointments(
    case_id: i64,
    from: String,
    to: String,
    rows: Vec<theranotes_lib::calendar::AppointmentInput>,
    db_conn: State<DbConnection>,
) -> Result<Vec<theranotes_lib::calendar::AppointmentInput>, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    theranotes_lib::calendar::replace_week(conn, case_id, &from, &to, &rows).map_err(|e| e.code())
}

#[tauri::command]
fn list_events(
    from: String,
    to: String,
    db_conn: State<DbConnection>,
) -> Result<Vec<theranotes_lib::calendar::CalendarEvent>, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    theranotes_lib::calendar::list_events(conn, &from, &to).map_err(|e| e.code())
}

#[tauri::command]
fn add_event(
    event: theranotes_lib::calendar::EventInput,
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::calendar::CalendarEvent, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    theranotes_lib::calendar::add_event(conn, &event).map_err(|e| e.code())
}

#[tauri::command]
fn update_event(
    id: i64,
    event: theranotes_lib::calendar::EventInput,
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::calendar::CalendarEvent, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    theranotes_lib::calendar::update_event(conn, id, &event).map_err(|e| e.code())
}

#[tauri::command]
fn delete_event(
    id: i64,
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::calendar::CalendarEvent, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    theranotes_lib::calendar::delete_event(conn, id).map_err(|e| e.code())
}

// --- 匯出功能相關結構與函式 ---

#[derive(serde::Deserialize)]
struct ExportRequest {
    case_id: i64,
    session_ids: Vec<i64>,
    format: String, // "txt", "pdf", "docx"
    include_case_info: bool,
    output_path: String,
}

// 取得個案與諮商紀錄資料（用於匯出）
fn get_export_data(
    case_id: i64,
    session_ids: &[i64],
    include_case_info: bool,
    db_conn: &Connection,
) -> Result<(Option<Case>, Vec<Session>), String> {
    // 如果需要個案資訊，則查詢
    let case_info = if include_case_info {
        let mut stmt = db_conn
            .prepare(
                "
            SELECT id, client_id, name, gender, birth_date, identifier_no,
                   phone, email, address,
                   risk_level, report_status, case_status, case_manager,
                   case_open_date, case_close_date, case_close_reason, case_source,
                   is_recorded, recurr_day_of_week, recurr_start_time, is_flexible_time,
                   counseling_location,
                   emergency_contact_name, emergency_contact_relation, emergency_contact_phone,
                   occupation, education_level, department,
                   family_situation, family_genogram,
                   service_plan,
                   case_conceptualization, psychiatric_diagnosis, medication, medical_history,
                   related_person_name, related_person_role, professional_contact,
                   case_tags, remarks, attachment_1, attachment_2, attachment_3,
                   created_at
            FROM cases WHERE id = ?1
        ",
            )
            .map_err(|e| e.to_string())?;

        let mut case_data = stmt
            .query_row([case_id], |row| {
                Ok(Case {
                    id: row.get(0)?,
                    client_id: text_or_empty(row, 1)?,
                    name: row.get(2)?,
                    gender: text_or_empty(row, 3)?,
                    birth_date: text_or_empty(row, 4)?,
                    identifier_no: text_or_empty(row, 5)?,
                    phone: row.get(6)?,
                    email: row.get(7)?,
                    address: row.get(8)?,
                    risk_level: row.get(9)?,
                    report_status: row.get(10)?,
                    case_status: row.get(11)?,
                    case_manager: row.get(12)?,
                    case_open_date: row.get(13)?,
                    case_close_date: row.get(14)?,
                    case_close_reason: row.get(15)?,
                    case_source: row.get(16)?,
                    is_recorded: integer_or_zero(row, 17)?,
                    recurr_day_of_week: row.get(18)?,
                    recurr_start_time: row.get(19)?,
                    is_flexible_time: row.get(20)?,
                    counseling_location: row.get(21)?,
                    emergency_contact_name: row.get(22)?,
                    emergency_contact_relation: row.get(23)?,
                    emergency_contact_phone: row.get(24)?,
                    occupation: row.get(25)?,
                    education_level: row.get(26)?,
                    department: row.get(27)?,
                    family_situation: row.get(28)?,
                    family_genogram: row.get(29)?,
                    service_plan: row.get(30)?,
                    case_conceptualization: row.get(31)?,
                    psychiatric_diagnosis: row.get(32)?,
                    medication: row.get(33)?,
                    medical_history: row.get(34)?,
                    related_person_name: row.get(35)?,
                    related_person_role: row.get(36)?,
                    professional_contact: row.get(37)?,
                    case_tags: row.get(38)?,
                    remarks: row.get(39)?,
                    attachment_1: row.get(40)?,
                    attachment_2: row.get(41)?,
                    attachment_3: row.get(42)?,
                    leave_count: None, // 在匯出功能中不計算請假次數
                    created_at: row.get(43)?,
                    attachment_names: Vec::new(),
                })
            })
            .map_err(|e| e.to_string())?;
        case_data.attachment_names =
            attachments::names_for_case(db_conn, case_id).map_err(|e| e.to_string())?;
        Some(case_data)
    } else {
        None
    };

    // 查詢指定的諮商紀錄（按日期排序）
    let placeholders = session_ids
        .iter()
        .map(|_| "?")
        .collect::<Vec<_>>()
        .join(",");

    let query = format!(
        "SELECT id, case_id, session_date, session_time, title, notes, psychologist_notes, created_at
         FROM sessions WHERE id IN ({}) ORDER BY session_date ASC",
        placeholders
    );

    let mut stmt = db_conn.prepare(&query).map_err(|e| e.to_string())?;

    let params: Vec<&dyn rusqlite::ToSql> = session_ids
        .iter()
        .map(|id| id as &dyn rusqlite::ToSql)
        .collect();

    let sessions_iter = stmt
        .query_map(params.as_slice(), |row| {
            Ok(Session {
                id: row.get(0)?,
                case_id: row.get(1)?,
                session_date: row.get(2)?,
                session_time: row.get(3)?,
                title: row.get(4)?,
                notes: row.get(5)?,
                psychologist_notes: row.get(6)?,
                created_at: row.get(7)?,
            })
        })
        .map_err(|e| e.to_string())?;

    let mut sessions = Vec::new();
    for session_result in sessions_iter {
        sessions.push(session_result.map_err(|e| e.to_string())?);
    }

    Ok((case_info, sessions))
}

// 生成純文字格式匯出
fn generate_text_export(
    case_info: Option<&Case>,
    field_settings: Option<&FieldVisibilitySettings>,
    sessions: &[Session],
    output_path: &str,
) -> Result<(), String> {
    let mut content = String::new();

    // 標題
    content.push_str("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━\n");
    content.push_str("  TheraNotes 諮商紀錄匯出\n");
    content.push_str("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━\n");
    content.push_str(&format!(
        "匯出日期：{}\n\n",
        Local::now().format("%Y-%m-%d %H:%M")
    ));

    // 個案資訊（如果有）
    if let Some(case) = case_info {
        content.push_str("【個案資訊】\n");

        // 必填欄位（總是顯示）
        content.push_str(&format!("個案代號：{}\n", case.client_id));
        content.push_str(&format!("姓名：{}\n", case.name));

        // 使用巨集簡化欄位檢查邏輯
        macro_rules! add_field {
            ($settings:expr, $field_flag:ident, $label:expr, $value:expr) => {
                if $settings.map_or(true, |s| s.$field_flag) {
                    if let Some(val) = $value {
                        if !val.is_empty() {
                            content.push_str(&format!("{}：{}\n", $label, val));
                        }
                    }
                }
            };
            ($settings:expr, $field_flag:ident, $label:expr, $value:expr, required) => {
                if $settings.map_or(true, |s| s.$field_flag) {
                    content.push_str(&format!("{}：{}\n", $label, $value));
                }
            };
        }

        // 基本資訊
        add_field!(field_settings, show_gender, "性別", &case.gender, required);
        add_field!(
            field_settings,
            show_birth_date,
            "出生日期",
            &case.birth_date,
            required
        );
        add_field!(
            field_settings,
            show_identifier_no,
            "身分證字號/學號",
            &case.identifier_no,
            required
        );
        add_field!(
            field_settings,
            show_department,
            "系級",
            case.department.as_ref()
        );

        // 聯絡方式
        add_field!(field_settings, show_phone, "電話", case.phone.as_ref());
        add_field!(field_settings, show_email, "Email", case.email.as_ref());
        add_field!(field_settings, show_address, "地址", case.address.as_ref());

        // 個案管理
        add_field!(
            field_settings,
            show_case_status,
            "個案狀態",
            &case.case_status,
            required
        );
        add_field!(
            field_settings,
            show_risk_level,
            "風險等級",
            case.risk_level.as_ref()
        );
        add_field!(
            field_settings,
            show_report_status,
            "通報狀態",
            case.report_status.as_ref()
        );
        add_field!(
            field_settings,
            show_case_manager,
            "個管",
            case.case_manager.as_ref()
        );
        add_field!(
            field_settings,
            show_case_open_date,
            "開案日期",
            case.case_open_date.as_ref()
        );
        add_field!(
            field_settings,
            show_case_close_date,
            "結案日期",
            case.case_close_date.as_ref()
        );
        add_field!(
            field_settings,
            show_case_close_reason,
            "結案原因",
            case.case_close_reason.as_ref()
        );
        add_field!(
            field_settings,
            show_case_source,
            "個案來源",
            case.case_source.as_ref()
        );

        // 請假次數（特殊處理：如果有值才顯示）
        if field_settings.is_none_or(|s| s.show_leave_count) {
            if let Some(leave_count) = case.leave_count {
                content.push_str(&format!("請假次數：{}\n", leave_count));
            }
        }

        // 晤談資訊
        if field_settings.is_none_or(|s| s.show_is_recorded) {
            content.push_str(&format!(
                "同意諮商錄音：{}\n",
                if case.is_recorded == 1 { "是" } else { "否" }
            ));
        }
        if field_settings.is_none_or(|s| s.show_recurr_day_of_week) {
            if let Some(day) = case.recurr_day_of_week {
                content.push_str(&format!("固定星期幾：{}\n", day));
            }
        }
        add_field!(
            field_settings,
            show_recurr_start_time,
            "固定開始時間",
            case.recurr_start_time.as_ref()
        );
        if field_settings.is_none_or(|s| s.show_is_flexible_time) {
            content.push_str(&format!(
                "彈性時間：{}\n",
                if case.is_flexible_time == 1 {
                    "是"
                } else {
                    "否"
                }
            ));
        }
        add_field!(
            field_settings,
            show_counseling_location,
            "晤談地點",
            case.counseling_location.as_ref()
        );

        // 緊急聯絡人
        add_field!(
            field_settings,
            show_emergency_contact_name,
            "緊急聯絡人姓名",
            case.emergency_contact_name.as_ref()
        );
        add_field!(
            field_settings,
            show_emergency_contact_relation,
            "緊急聯絡人關係",
            case.emergency_contact_relation.as_ref()
        );
        add_field!(
            field_settings,
            show_emergency_contact_phone,
            "緊急聯絡人電話",
            case.emergency_contact_phone.as_ref()
        );

        // 專業背景
        add_field!(
            field_settings,
            show_occupation,
            "職業",
            case.occupation.as_ref()
        );
        add_field!(
            field_settings,
            show_education_level,
            "教育程度",
            case.education_level.as_ref()
        );

        // 家庭背景
        add_field!(
            field_settings,
            show_family_situation,
            "家庭現況",
            case.family_situation.as_ref()
        );
        add_field!(
            field_settings,
            show_family_genogram,
            "家庭圖",
            case.family_genogram
                .as_deref()
                .map(theranotes_lib::attachments::display_name)
                .as_ref()
        );

        // 服務資訊
        add_field!(
            field_settings,
            show_service_plan,
            "使用方案",
            case.service_plan.as_ref()
        );

        // 臨床資訊
        add_field!(
            field_settings,
            show_case_conceptualization,
            "個案概念化",
            case.case_conceptualization.as_ref()
        );
        add_field!(
            field_settings,
            show_psychiatric_diagnosis,
            "精神科診斷",
            case.psychiatric_diagnosis.as_ref()
        );
        add_field!(
            field_settings,
            show_medication,
            "用藥情況",
            case.medication.as_ref()
        );
        add_field!(
            field_settings,
            show_medical_history,
            "病史",
            case.medical_history.as_ref()
        );

        // 相關人員
        add_field!(
            field_settings,
            show_related_person_name,
            "相關人員姓名",
            case.related_person_name.as_ref()
        );
        add_field!(
            field_settings,
            show_related_person_role,
            "相關人員角色",
            case.related_person_role.as_ref()
        );
        add_field!(
            field_settings,
            show_professional_contact,
            "專業聯絡人",
            case.professional_contact.as_ref()
        );

        // 其他資訊
        add_field!(
            field_settings,
            show_case_tags,
            "個案標籤",
            case.case_tags.as_ref()
        );
        add_field!(field_settings, show_remarks, "備註", case.remarks.as_ref());
        add_field!(
            field_settings,
            show_attachments,
            "附件",
            Some(case.attachment_names.join("、"))
        );

        content.push('\n');
    }

    // 諮商紀錄
    for session in sessions.iter() {
        content.push_str("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━\n");

        // 使用標題作為主標題
        let session_title = session
            .title
            .as_ref()
            .filter(|t| !t.is_empty())
            .map(|t| t.as_str())
            .unwrap_or("未命名");
        content.push_str(&format!("{}\n", session_title));
        content.push_str("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━\n");

        content.push_str(&format!("日期：{}\n", session.session_date));
        if let Some(time) = &session.session_time {
            if !time.is_empty() {
                content.push_str(&format!("時間：{}\n", time));
            }
        }
        content.push('\n');

        if let Some(notes) = &session.notes {
            if !notes.is_empty() {
                content.push_str("【諮商紀錄】\n");
                content.push_str(notes);
                content.push_str("\n\n");
            }
        }

        if let Some(psych_notes) = &session.psychologist_notes {
            if !psych_notes.is_empty() {
                content.push_str("【心理師札記】\n");
                content.push_str(psych_notes);
                content.push_str("\n\n");
            }
        }
    }

    // 寫入檔案（使用 UTF-8 with BOM 確保在 Windows 記事本中正確顯示）
    let bom = "\u{FEFF}";
    let content_with_bom = format!("{}{}", bom, content);
    fs::write(output_path, content_with_bom).map_err(|e| format!("寫入檔案失敗：{}", e))?;

    Ok(())
}

// 生成 PDF 格式匯出
fn generate_pdf_export(
    case_info: Option<&Case>,
    field_settings: Option<&FieldVisibilitySettings>,
    sessions: &[Session],
    output_path: &str,
) -> Result<(), String> {
    let data = build_pdf_data(
        case_info,
        field_settings,
        sessions,
        &Local::now().format("%Y-%m-%d %H:%M").to_string(),
    );
    let bytes = pdf::render(&data)?;
    std::fs::write(output_path, bytes).map_err(|e| format!("無法建立 PDF 檔案：{}", e))
}

// 整理 PDF 匯出的內容；欄位與文字和 Word 匯出相同
fn build_pdf_data(
    case_info: Option<&Case>,
    field_settings: Option<&FieldVisibilitySettings>,
    sessions: &[Session],
    exported_at: &str,
) -> pdf::ExportData {
    let fields = case_info
        .map(|case| export_case_fields(case, field_settings))
        .unwrap_or_default()
        .iter()
        .map(|field| {
            let (name, value) = field.split_once('：').unwrap_or(("", field.as_str()));
            pdf::Field {
                name: name.to_string(),
                lines: pdf::split_lines(value),
                wide: value.contains('\n') || value.chars().count() > 16,
            }
        })
        .collect();

    let sessions_out = sessions
        .iter()
        .map(|session| {
            let mut when = session.session_date.clone();
            if let Some(time) = session.session_time.as_ref().filter(|t| !t.is_empty()) {
                when.push('　');
                when.push_str(time);
            }
            let lines = |text: &Option<String>| {
                text.as_ref()
                    .filter(|t| !t.is_empty())
                    .map(|t| pdf::split_lines(t))
                    .unwrap_or_default()
            };
            pdf::SessionBlock {
                title: session
                    .title
                    .as_ref()
                    .filter(|t| !t.is_empty())
                    .cloned()
                    .unwrap_or_else(|| "未命名".to_string()),
                when,
                notes: lines(&session.notes),
                psychologist_notes: lines(&session.psychologist_notes),
            }
        })
        .collect();

    pdf::ExportData {
        summary: match case_info {
            Some(case) => format!(
                "個案代號 {}　　共 {} 次晤談　　匯出於 {}",
                case.client_id,
                sessions.len(),
                exported_at
            ),
            None => format!("共 {} 次晤談　　匯出於 {}", sessions.len(), exported_at),
        },
        header_left: "TheraNotes　諮商紀錄".to_string(),
        header_right: case_info
            .map(|case| format!("個案代號 {}", case.client_id))
            .unwrap_or_default(),
        footer_left: format!("由 TheraNotes 匯出　{}", exported_at),
        fields,
        sessions: sessions_out,
    }
}

fn generate_docx_export(
    case_info: Option<&Case>,
    field_settings: Option<&FieldVisibilitySettings>,
    sessions: &[Session],
    output_path: &str,
) -> Result<(), String> {
    let document = build_docx_document(
        case_info,
        field_settings,
        sessions,
        &Local::now().format("%Y-%m-%d %H:%M").to_string(),
    );

    let file =
        std::fs::File::create(output_path).map_err(|e| format!("建立 DOCX 檔案失敗：{}", e))?;
    docx::write_docx(std::io::BufWriter::new(file), &document)
        .map_err(|e| format!("寫入 DOCX 檔案失敗：{}", e))
}

// Word 匯出用的顏色（設計系統的品牌色與中性色，不含 #）
const DOCX_BRAND: &str = "C85243";
const DOCX_MUTED: &str = "8A7F76";
const DOCX_HAIRLINE: &str = "E5E2DE";
const DOCX_SUBTLE: &str = "F7F5F2";

// 區塊小標題：品牌色、粗體、略放寬字距
fn docx_section_label(text: &str) -> docx::Paragraph {
    docx::Paragraph::new(
        docx::Run::new(text)
            .size(18)
            .bold()
            .color(DOCX_BRAND)
            .spacing(20),
    )
    .space(0, 80)
    .keep_next()
}

// 個案資訊表：短欄位兩組並排，內容較長或有換行的欄位獨占一列
fn docx_field_table(fields: &[String]) -> docx::Table {
    use docx::{Cell, Paragraph, Run};

    let label_width = 1500;
    let value_width = docx::TEXT_WIDTH / 2 - label_width;
    let label = |text: &str| Cell::new(Paragraph::new(Run::new(text).size(18).color(DOCX_MUTED)));
    let value = |text: &str| Cell::new(Paragraph::text(text));

    let mut rows: Vec<Vec<docx::Cell>> = Vec::new();
    let mut pending: Option<(&str, &str)> = None;
    for field in fields {
        let (name, content) = field.split_once('：').unwrap_or(("", field.as_str()));
        let is_long = content.chars().count() > 16 || content.contains('\n');
        if is_long {
            if let Some((n, c)) = pending.take() {
                rows.push(vec![label(n), value(c).span(3)]);
            }
            rows.push(vec![label(name), value(content).span(3)]);
        } else if let Some((n, c)) = pending.take() {
            rows.push(vec![label(n), value(c), label(name), value(content)]);
        } else {
            pending = Some((name, content));
        }
    }
    if let Some((n, c)) = pending {
        rows.push(vec![label(n), value(c).span(3)]);
    }

    docx::Table {
        widths: vec![label_width, value_width, label_width, value_width],
        rows,
        line_color: DOCX_HAIRLINE,
    }
}

// Word 匯出的版面：標題區、個案資訊表、逐次的晤談紀錄
/// 依欄位顯示設定，列出匯出時要顯示的個案欄位（每項為「名稱：內容」）
fn export_case_fields(
    case: &Case,
    field_settings: Option<&FieldVisibilitySettings>,
) -> Vec<String> {
    let mut fields: Vec<String> = Vec::new();

    // 必填欄位（總是顯示）
    fields.push(format!("個案代號：{}", case.client_id));
    fields.push(format!("姓名：{}", case.name));

    // 基本資訊
    if field_settings.is_none_or(|s| s.show_gender) {
        fields.push(format!("性別：{}", case.gender));
    }
    if field_settings.is_none_or(|s| s.show_birth_date) {
        fields.push(format!("出生日期：{}", case.birth_date));
    }
    if field_settings.is_none_or(|s| s.show_identifier_no) {
        fields.push(format!("身分證字號/學號：{}", case.identifier_no));
    }
    if field_settings.is_none_or(|s| s.show_department) {
        if let Some(val) = &case.department {
            if !val.is_empty() {
                fields.push(format!("系級：{}", val));
            }
        }
    }

    // 聯絡方式
    if field_settings.is_none_or(|s| s.show_phone) {
        if let Some(val) = &case.phone {
            if !val.is_empty() {
                fields.push(format!("電話：{}", val));
            }
        }
    }
    if field_settings.is_none_or(|s| s.show_email) {
        if let Some(val) = &case.email {
            if !val.is_empty() {
                fields.push(format!("Email：{}", val));
            }
        }
    }
    if field_settings.is_none_or(|s| s.show_address) {
        if let Some(val) = &case.address {
            if !val.is_empty() {
                fields.push(format!("地址：{}", val));
            }
        }
    }

    // 個案管理
    if field_settings.is_none_or(|s| s.show_case_status) {
        fields.push(format!("個案狀態：{}", case.case_status));
    }
    if field_settings.is_none_or(|s| s.show_risk_level) {
        if let Some(val) = &case.risk_level {
            if !val.is_empty() {
                fields.push(format!("風險等級：{}", val));
            }
        }
    }
    if field_settings.is_none_or(|s| s.show_report_status) {
        if let Some(val) = &case.report_status {
            if !val.is_empty() {
                fields.push(format!("通報狀態：{}", val));
            }
        }
    }
    if field_settings.is_none_or(|s| s.show_case_manager) {
        if let Some(val) = &case.case_manager {
            if !val.is_empty() {
                fields.push(format!("個管：{}", val));
            }
        }
    }
    if field_settings.is_none_or(|s| s.show_case_open_date) {
        if let Some(val) = &case.case_open_date {
            if !val.is_empty() {
                fields.push(format!("開案日期：{}", val));
            }
        }
    }
    if field_settings.is_none_or(|s| s.show_case_close_date) {
        if let Some(val) = &case.case_close_date {
            if !val.is_empty() {
                fields.push(format!("結案日期：{}", val));
            }
        }
    }
    if field_settings.is_none_or(|s| s.show_case_close_reason) {
        if let Some(val) = &case.case_close_reason {
            if !val.is_empty() {
                fields.push(format!("結案原因：{}", val));
            }
        }
    }
    if field_settings.is_none_or(|s| s.show_case_source) {
        if let Some(val) = &case.case_source {
            if !val.is_empty() {
                fields.push(format!("個案來源：{}", val));
            }
        }
    }
    if field_settings.is_none_or(|s| s.show_leave_count) {
        if let Some(leave_count) = case.leave_count {
            fields.push(format!("請假次數：{}", leave_count));
        }
    }

    // 晤談資訊
    if field_settings.is_none_or(|s| s.show_is_recorded) {
        fields.push(format!(
            "同意諮商錄音：{}",
            if case.is_recorded == 1 { "是" } else { "否" }
        ));
    }
    if field_settings.is_none_or(|s| s.show_recurr_day_of_week) {
        if let Some(day) = case.recurr_day_of_week {
            fields.push(format!("固定星期幾：{}", day));
        }
    }
    if field_settings.is_none_or(|s| s.show_recurr_start_time) {
        if let Some(val) = &case.recurr_start_time {
            if !val.is_empty() {
                fields.push(format!("固定開始時間：{}", val));
            }
        }
    }
    if field_settings.is_none_or(|s| s.show_is_flexible_time) {
        fields.push(format!(
            "彈性時間：{}",
            if case.is_flexible_time == 1 {
                "是"
            } else {
                "否"
            }
        ));
    }
    if field_settings.is_none_or(|s| s.show_counseling_location) {
        if let Some(val) = &case.counseling_location {
            if !val.is_empty() {
                fields.push(format!("晤談地點：{}", val));
            }
        }
    }

    // 緊急聯絡人
    if field_settings.is_none_or(|s| s.show_emergency_contact_name) {
        if let Some(val) = &case.emergency_contact_name {
            if !val.is_empty() {
                fields.push(format!("緊急聯絡人姓名：{}", val));
            }
        }
    }
    if field_settings.is_none_or(|s| s.show_emergency_contact_relation) {
        if let Some(val) = &case.emergency_contact_relation {
            if !val.is_empty() {
                fields.push(format!("緊急聯絡人關係：{}", val));
            }
        }
    }
    if field_settings.is_none_or(|s| s.show_emergency_contact_phone) {
        if let Some(val) = &case.emergency_contact_phone {
            if !val.is_empty() {
                fields.push(format!("緊急聯絡人電話：{}", val));
            }
        }
    }

    // 專業背景
    if field_settings.is_none_or(|s| s.show_occupation) {
        if let Some(val) = &case.occupation {
            if !val.is_empty() {
                fields.push(format!("職業：{}", val));
            }
        }
    }
    if field_settings.is_none_or(|s| s.show_education_level) {
        if let Some(val) = &case.education_level {
            if !val.is_empty() {
                fields.push(format!("教育程度：{}", val));
            }
        }
    }

    // 家庭背景
    if field_settings.is_none_or(|s| s.show_family_situation) {
        if let Some(val) = &case.family_situation {
            if !val.is_empty() {
                fields.push(format!("家庭現況：{}", val));
            }
        }
    }
    if field_settings.is_none_or(|s| s.show_family_genogram) {
        if let Some(val) = &case.family_genogram {
            if !val.is_empty() {
                fields.push(format!(
                    "家庭圖：{}",
                    theranotes_lib::attachments::display_name(val)
                ));
            }
        }
    }

    // 服務資訊
    if field_settings.is_none_or(|s| s.show_service_plan) {
        if let Some(val) = &case.service_plan {
            if !val.is_empty() {
                fields.push(format!("使用方案：{}", val));
            }
        }
    }

    // 臨床資訊
    if field_settings.is_none_or(|s| s.show_case_conceptualization) {
        if let Some(val) = &case.case_conceptualization {
            if !val.is_empty() {
                fields.push(format!("個案概念化：{}", val));
            }
        }
    }
    if field_settings.is_none_or(|s| s.show_psychiatric_diagnosis) {
        if let Some(val) = &case.psychiatric_diagnosis {
            if !val.is_empty() {
                fields.push(format!("精神科診斷：{}", val));
            }
        }
    }
    if field_settings.is_none_or(|s| s.show_medication) {
        if let Some(val) = &case.medication {
            if !val.is_empty() {
                fields.push(format!("用藥情況：{}", val));
            }
        }
    }
    if field_settings.is_none_or(|s| s.show_medical_history) {
        if let Some(val) = &case.medical_history {
            if !val.is_empty() {
                fields.push(format!("病史：{}", val));
            }
        }
    }

    // 相關人員
    if field_settings.is_none_or(|s| s.show_related_person_name) {
        if let Some(val) = &case.related_person_name {
            if !val.is_empty() {
                fields.push(format!("相關人員姓名：{}", val));
            }
        }
    }
    if field_settings.is_none_or(|s| s.show_related_person_role) {
        if let Some(val) = &case.related_person_role {
            if !val.is_empty() {
                fields.push(format!("相關人員角色：{}", val));
            }
        }
    }
    if field_settings.is_none_or(|s| s.show_professional_contact) {
        if let Some(val) = &case.professional_contact {
            if !val.is_empty() {
                fields.push(format!("專業聯絡人：{}", val));
            }
        }
    }

    // 其他資訊
    if field_settings.is_none_or(|s| s.show_case_tags) {
        if let Some(val) = &case.case_tags {
            if !val.is_empty() {
                fields.push(format!("個案標籤：{}", val));
            }
        }
    }
    if field_settings.is_none_or(|s| s.show_remarks) {
        if let Some(val) = &case.remarks {
            if !val.is_empty() {
                fields.push(format!("備註：{}", val));
            }
        }
    }
    if field_settings.is_none_or(|s| s.show_attachments) && !case.attachment_names.is_empty() {
        fields.push(format!("附件：{}", case.attachment_names.join("、")));
    }

    fields
}

fn build_docx_document(
    case_info: Option<&Case>,
    field_settings: Option<&FieldVisibilitySettings>,
    sessions: &[Session],
    exported_at: &str,
) -> docx::Document {
    use docx::{Block, Border, Paragraph, Run};

    let mut doc: Vec<Block> = Vec::new();

    // 標題區：標誌與名稱、文件標題、匯出資訊，底下一條品牌色的線
    doc.push(
        Paragraph::new(Run::new("  TheraNotes").size(22).bold().color(DOCX_BRAND))
            .with_logo()
            .space(0, 160)
            .into(),
    );
    doc.push(
        Paragraph::new(Run::new("諮商紀錄").size(44).bold())
            .outline_level(1)
            .line(240)
            .space(0, 100)
            .into(),
    );
    let summary = match case_info {
        Some(case) => format!(
            "個案代號 {}　　共 {} 次晤談　　匯出於 {}",
            case.client_id,
            sessions.len(),
            exported_at
        ),
        None => format!("共 {} 次晤談　　匯出於 {}", sessions.len(), exported_at),
    };
    doc.push(
        Paragraph::new(Run::new(summary).size(18).color(DOCX_MUTED))
            .border_bottom(Border {
                color: DOCX_BRAND,
                width: 12,
                space: 10,
            })
            .space(0, 360)
            .into(),
    );

    // 個案資訊
    if let Some(case) = case_info {
        doc.push(docx_section_label("個案資訊").into());

        // 收集所有要顯示的欄位
        let fields = export_case_fields(case, field_settings);
        doc.push(Block::Table(docx_field_table(&fields)));
        doc.push(Paragraph::default().into());
    }

    // 晤談紀錄
    for session in sessions.iter() {
        let session_title = session
            .title
            .as_ref()
            .filter(|t| !t.is_empty())
            .map(|t| t.as_str())
            .unwrap_or("未命名");

        // 標題與日期時間，左側一條品牌色的直線
        let bar = Border {
            color: DOCX_BRAND,
            width: 18,
            space: 8,
        };
        doc.push(
            Paragraph::new(Run::new(session_title).size(28).bold())
                .border_left(bar)
                .page_break_before()
                .outline_level(2)
                .keep_next()
                .into(),
        );
        let mut when = session.session_date.clone();
        if let Some(time) = session.session_time.as_ref().filter(|t| !t.is_empty()) {
            when.push('　');
            when.push_str(time);
        }
        doc.push(
            Paragraph::new(Run::new(when).size(18).color(DOCX_MUTED))
                .border_left(bar)
                .space(0, 200)
                .keep_next()
                .into(),
        );

        if let Some(notes) = session.notes.as_ref().filter(|n| !n.is_empty()) {
            doc.push(docx_section_label("諮商紀錄").into());
            // 紀錄中的每一行會各自成為一個段落
            doc.push(
                Paragraph::text(notes.as_str())
                    .line(360)
                    .space(0, 200)
                    .into(),
            );
        }

        if let Some(psych_notes) = session
            .psychologist_notes
            .as_ref()
            .filter(|n| !n.is_empty())
        {
            doc.push(docx_section_label("心理師札記").into());
            // 札記放在淺色底的區塊裡，與正式紀錄區隔
            doc.push(
                Paragraph::text(psych_notes.as_str())
                    .line(360)
                    .shade(DOCX_SUBTLE)
                    .indent(113, 113)
                    .space(0, 200)
                    .into(),
            );
        }
    }

    docx::Document {
        blocks: doc,
        header_left: "TheraNotes　諮商紀錄".to_string(),
        header_right: case_info
            .map(|case| format!("個案代號 {}", case.client_id))
            .unwrap_or_default(),
        footer_left: format!("由 TheraNotes 匯出　{}", exported_at),
        footer_page: "第 {page} 頁，共 {pages} 頁".to_string(),
        logo_png: Some(include_bytes!("../icons/128x128@2x.png")),
    }
}

#[tauri::command]
fn export_sessions(
    request: ExportRequest,
    db_conn: State<DbConnection>,
    app_handle: AppHandle,
) -> Result<String, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;

    // 取得匯出資料
    let (case_info, sessions) = get_export_data(
        request.case_id,
        &request.session_ids,
        request.include_case_info,
        conn,
    )?;

    if sessions.is_empty() {
        return Err("沒有要匯出的諮商紀錄".to_string());
    }

    // 如果需要匯出個案資訊，則載入欄位顯示設定
    let field_settings = if request.include_case_info {
        Some(load_field_visibility_settings(&app_handle))
    } else {
        None
    };

    // 根據格式生成對應的匯出檔案
    match request.format.as_str() {
        "txt" => generate_text_export(
            case_info.as_ref(),
            field_settings.as_ref(),
            &sessions,
            &request.output_path,
        )?,
        "pdf" => generate_pdf_export(
            case_info.as_ref(),
            field_settings.as_ref(),
            &sessions,
            &request.output_path,
        )?,
        "docx" => generate_docx_export(
            case_info.as_ref(),
            field_settings.as_ref(),
            &sessions,
            &request.output_path,
        )?,
        _ => return Err(format!("不支援的匯出格式：{}", request.format)),
    }

    println!("成功匯出 {} 筆諮商紀錄", sessions.len());
    Ok(request.output_path)
}

#[tauri::command]
fn get_session_count(case_id: i64, db_conn: State<DbConnection>) -> Result<i64, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;

    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sessions WHERE case_id = ?1",
            [case_id],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;

    Ok(count)
}

#[tauri::command]
fn get_total_session_count(db_conn: State<DbConnection>) -> Result<i64, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;

    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))
        .map_err(|e| e.to_string())?;

    Ok(count)
}

#[tauri::command]
fn get_case_count(db_conn: State<DbConnection>) -> Result<i64, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;

    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM cases", [], |row| row.get(0))
        .map_err(|e| e.to_string())?;

    Ok(count)
}

// --- 輔助函式：取得資料目錄 ---
fn get_data_dir(app_handle: &AppHandle) -> PathBuf {
    let settings = load_settings(app_handle);

    // 如果有自訂資料夾，直接使用
    if let Some(custom_dir) = settings.custom_db_dir {
        let path = PathBuf::from(custom_dir);
        if path.exists() && path.is_dir() {
            return path;
        }
    }

    // 預設使用本機 AppData
    app_handle.path().app_data_dir().unwrap()
}

// --- 新增的 Tauri Commands ---

#[tauri::command]
fn get_current_db_dir(app_handle: AppHandle) -> Result<String, String> {
    let settings = load_settings(&app_handle);

    if let Some(custom_dir) = settings.custom_db_dir {
        Ok(custom_dir)
    } else {
        let default_dir = app_handle.path().app_data_dir().unwrap();
        Ok(default_dir.to_string_lossy().to_string())
    }
}

#[tauri::command]
fn is_first_run(app_handle: AppHandle) -> Result<bool, String> {
    let settings_path = get_settings_path(&app_handle);
    Ok(!settings_path.exists())
}

#[tauri::command]
fn get_default_db_dirs(app_handle: AppHandle) -> Result<Vec<String>, String> {
    let mut dirs = Vec::new();

    // P:\ 資料夾路徑
    let pcloud_dir = Path::new("P:\\[90]TheraNotes");
    if pcloud_dir.exists() {
        dirs.push(pcloud_dir.to_string_lossy().to_string());
    }

    // AppData 資料夾路徑
    let appdata_dir = app_handle.path().app_data_dir().unwrap();
    // 檔案選擇器會直接開在這個資料夾，所以先確保它存在（失敗不影響其他流程）
    let _ = fs::create_dir_all(&appdata_dir);
    dirs.push(appdata_dir.to_string_lossy().to_string());

    Ok(dirs)
}

/// 變更資料庫位置前查看新資料夾：已經有資料庫時回傳該檔案的完整路徑。
/// 變更後會改用那個資料庫，目前的資料庫不會複製過去。
#[tauri::command]
fn database_in_folder(dir: String) -> Option<String> {
    let dir = PathBuf::from(dir.trim());
    if dir.as_os_str().is_empty() || !dir.is_dir() {
        return None;
    }
    let path = dbfile::locate(&dir);
    path.exists().then(|| path.to_string_lossy().to_string())
}

/// 變更存放資料庫的資料夾。新資料夾已有資料庫時改用它；`move_existing` 為 true 時
/// 先把目前的資料庫複製過去。全部成功才關閉目前的連線，失敗時可以照常繼續使用。
/// 複製大檔案需要一段時間，所以不在主執行緒上執行。
#[tauri::command(async)]
fn set_custom_db_dir(
    app_handle: AppHandle,
    new_dir: String,
    move_existing: bool,
    db_path: State<DbPath>,
    db_conn: State<DbConnection>,
) -> Result<(), String> {
    let new_dir_buf = PathBuf::from(&new_dir);

    // 驗證是否為有效的資料夾，如果不存在則建立
    if !new_dir_buf.exists() {
        fs::create_dir_all(&new_dir_buf)
            .map_err(|e| format!("無法建立目錄 {}: {}", new_dir_buf.display(), e))?;
    } else if !new_dir_buf.is_dir() {
        return Err(format!("{} 不是一個有效的資料夾", new_dir_buf.display()));
    }

    // 複製期間不能有其他指令讀寫資料庫，也不能備份
    let _work = begin_whole_file_work();
    let mut connection = db_conn.0.lock().unwrap();
    let old_path = db_path.0.lock().unwrap().clone();

    // 目標資料夾已有資料庫（.tndb 優先，其次舊版 .db）就用它
    let mut new_db_path = dbfile::locate(&new_dir_buf);
    let mut copied = false;
    if move_existing && old_path.exists() {
        // 介面會先說明那裡已有資料庫；走到這裡表示是剛剛才出現的，不擅自改用
        if new_db_path.exists() {
            return Err("新的資料夾已有資料庫".to_string());
        }
        // 沿用原本的檔名，尚未升級的 .db 會在下次登入時升級
        new_db_path = theranotes_lib::relocate::copy_to(&old_path, &new_dir_buf).map_err(|e| {
            match e.kind() {
                std::io::ErrorKind::StorageFull => BACKUP_DISK_FULL.to_string(),
                _ => format!("複製資料庫檔案失敗: {}", e),
            }
        })?;
        copied = true;
        println!("已複製資料庫檔案到: {}", new_db_path.display());
    }

    // 更新設定檔（儲存資料夾路徑）
    let mut settings = load_settings(&app_handle);
    settings.custom_db_dir = Some(new_dir);
    if let Err(e) = save_settings(&app_handle, &settings) {
        if copied {
            let _ = fs::remove_file(&new_db_path);
        }
        return Err(e);
    }

    *connection = None;
    *db_path.0.lock().unwrap() = new_db_path;
    Ok(())
}

#[tauri::command]
fn set_existing_db_path(
    app_handle: AppHandle,
    db_file_path: String,
    db_path: State<DbPath>,
    db_conn: State<DbConnection>,
) -> Result<(), String> {
    let db_file_buf = PathBuf::from(&db_file_path);

    // 驗證檔案是否存在
    if !db_file_buf.exists() {
        return Err(format!("找不到檔案: {}", db_file_buf.display()));
    }

    // 驗證是否為檔案(非資料夾)
    if !db_file_buf.is_file() {
        return Err(format!("{} 不是一個有效的檔案", db_file_buf.display()));
    }

    // 驗證副檔名：2.0 的 .tndb，或 v1.6.x 的 .db（登入時會升級）
    let is_legacy_db = db_file_buf
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("db"));
    if !dbfile::has_tndb_extension(&db_file_buf) && !is_legacy_db {
        return Err("請選擇 .tndb 或 .db 檔案".to_string());
    }

    // 取得檔案所在的資料夾路徑
    let parent_dir = db_file_buf.parent().ok_or("無法取得檔案所在資料夾")?;

    // 關閉現有連線
    {
        let mut conn_lock = db_conn.0.lock().unwrap();
        *conn_lock = None;
    }

    // 儲存資料夾路徑到設定檔
    let mut settings = load_settings(&app_handle);
    settings.custom_db_dir = Some(parent_dir.to_string_lossy().to_string());
    save_settings(&app_handle, &settings)?;

    // 更新全域路徑(使用完整檔案路徑)
    {
        let mut path_lock = db_path.0.lock().unwrap();
        *path_lock = db_file_buf;
    }

    Ok(())
}

#[tauri::command]
fn reset_to_default_path(
    app_handle: AppHandle,
    db_path: State<DbPath>,
    db_conn: State<DbConnection>,
) -> Result<(), String> {
    // 關閉現有連線
    {
        let mut conn_lock = db_conn.0.lock().unwrap();
        *conn_lock = None;
    }

    // 清除自訂設定
    let mut settings = load_settings(&app_handle);
    settings.custom_db_dir = None;
    save_settings(&app_handle, &settings)?;

    // 重新計算預設路徑
    let default_dir = get_data_dir(&app_handle);
    let default_path = dbfile::locate(&default_dir);

    // 更新全域路徑
    {
        let mut path_lock = db_path.0.lock().unwrap();
        *path_lock = default_path;
    }

    Ok(())
}

#[tauri::command]
fn reset_first_run(app_handle: AppHandle) -> Result<(), String> {
    let settings_path = get_settings_path(&app_handle);
    if settings_path.exists() {
        fs::remove_file(&settings_path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn get_donation_prompt_shown(app_handle: AppHandle) -> Result<bool, String> {
    let settings = load_settings(&app_handle);
    Ok(settings.donation_prompt_shown.unwrap_or(false))
}

#[tauri::command]
fn set_donation_prompt_shown(app_handle: AppHandle) -> Result<(), String> {
    let mut settings = load_settings(&app_handle);
    settings.donation_prompt_shown = Some(true);
    save_settings(&app_handle, &settings)?;
    Ok(())
}

#[tauri::command]
fn get_ui_state(app_handle: AppHandle) -> Result<UiState, String> {
    Ok(load_ui_state(&app_handle))
}

#[tauri::command]
fn save_ui_state_cmd(app_handle: AppHandle, state: UiState) -> Result<(), String> {
    save_ui_state(&app_handle, &state)
}

// --- 備份與還原相關 Commands ---

/// 找不到備份資料夾時的錯誤代碼，前端據此說明
const BACKUP_FOLDER_MISSING: &str = "BACKUP_FOLDER_MISSING";

/// 磁碟空間不足時的錯誤代碼
const BACKUP_DISK_FULL: &str = "BACKUP_DISK_FULL";

/// 備份、匯出、還原與修改密碼會用到整個資料庫檔案一段時間，一次只進行一項，
/// 例如自動備份還在讀的時候不能換掉檔案。要先取得這個鎖，再取得連線的鎖。
static WHOLE_FILE_WORK: Mutex<()> = Mutex::new(());

fn begin_whole_file_work() -> std::sync::MutexGuard<'static, ()> {
    WHOLE_FILE_WORK.lock().unwrap_or_else(|e| e.into_inner())
}

/// 在沒有人寫入資料庫的時候執行：先取得連線的鎖，拿得到就表示沒有寫到一半的交易
fn while_database_idle(app_handle: &AppHandle, action: &mut dyn FnMut()) {
    let state = app_handle.state::<DbConnection>();
    let _no_writes = state.0.lock().unwrap();
    action();
}

/// 建一份備份，放在 `backup_dir/backups/`。備份期間仍可讀寫資料庫。
/// 進度以 backup-progress 事件回報（0 到 100）。
fn create_backup(app_handle: &AppHandle, backup_dir: &Path) -> Result<PathBuf, String> {
    if !backup_dir.is_dir() {
        return Err(BACKUP_FOLDER_MISSING.to_string());
    }
    let _work = begin_whole_file_work();
    let backups_dir = backup_dir.join(theranotes_lib::backups::SUBDIR);
    let current_db_path = app_handle.state::<DbPath>().0.lock().unwrap().clone();
    if !current_db_path.exists() {
        return Err("找不到可備份的檔案".to_string());
    }
    let mut reported = 0;
    let mut progress = |done: u64, total: u64| {
        let percent = (done * 100).checked_div(total).unwrap_or(100).min(100);
        // 只在整數百分比改變時通知，避免大檔案送出太多事件
        if percent > reported {
            reported = percent;
            let _ = app_handle.emit("backup-progress", percent);
        }
    };
    let path = theranotes_lib::backups::create_while_open(
        &current_db_path,
        &backups_dir,
        Local::now().naive_local(),
        &|action| while_database_idle(app_handle, action),
        &mut progress,
    )
    .map_err(|e| match e.kind() {
        std::io::ErrorKind::StorageFull => BACKUP_DISK_FULL.to_string(),
        _ => e.to_string(),
    })?;
    println!("已備份資料庫: {}", path.display());
    Ok(path)
}

/// 立即備份，回傳備份檔的位置。檔案大時需要一段時間，所以不在主執行緒上執行。
#[tauri::command(async)]
fn backup_database(backup_dir: String, app_handle: AppHandle) -> Result<String, String> {
    let path = create_backup(&app_handle, Path::new(&backup_dir))?;
    // 備份已經完成，時間記不下來時不算失敗。先前自動備份失敗的說明也不再需要，
    // 問題若還在，下一次自動備份會再記錄。
    let recorded = backup_settings::update(&get_system_dir(&app_handle), |settings| {
        settings.last_manual_backup_time = Some(Local::now().to_rfc3339());
        settings.last_failure = None;
    });
    if let Err(e) = recorded {
        eprintln!("記錄備份時間失敗: {}", e);
    }
    Ok(path.to_string_lossy().to_string())
}

/// 匯出為 .db：去掉 .tndb 的檔頭，讓其他 SQLCipher 工具可以開啟。密碼不變。
#[tauri::command(async)]
fn export_database_as_db(
    dest_path: String,
    app_handle: AppHandle,
    db_path: State<DbPath>,
) -> Result<String, String> {
    let _work = begin_whole_file_work();
    let current_db_path = db_path.0.lock().unwrap().clone();
    if !current_db_path.exists() || !dbfile::has_tndb_extension(&current_db_path) {
        return Err("找不到可匯出的資料庫".to_string());
    }

    let mut dest = PathBuf::from(&dest_path);
    if dest.extension().is_none() {
        dest.set_extension("db");
    }
    if dbfile::has_tndb_extension(&dest) {
        return Err("匯出的檔案請使用 .db 副檔名".to_string());
    }

    dbfile::open_tndb_to_db(&current_db_path, &dest, &|action| {
        while_database_idle(&app_handle, action)
    })
    .map_err(|e| match e.kind() {
        std::io::ErrorKind::StorageFull => BACKUP_DISK_FULL.to_string(),
        _ => e.to_string(),
    })?;
    println!("已匯出為 .db: {}", dest.display());
    Ok(dest.to_string_lossy().to_string())
}

/// 所選備份檔的概況
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BackupInfo {
    /// 備份時間（本地時間，`YYYY-MM-DDTHH:MM:SS`）
    created_at: Option<String>,
    /// 個案數與紀錄數；無法以目前登入的金鑰讀取時是 null
    cases: Option<i64>,
    sessions: Option<i64>,
}

/// 還原前先看備份檔的內容。不能用來還原的檔案回傳錯誤代碼。
#[tauri::command(async)]
fn inspect_backup(
    path: String,
    db_path: State<DbPath>,
    db_conn: State<DbConnection>,
) -> Result<BackupInfo, String> {
    let backup = PathBuf::from(&path);
    let current = db_path.0.lock().unwrap().clone();
    restore::check(&backup, &current).map_err(|e| e.code().to_string())?;
    let counts = match db_conn.0.lock().unwrap().as_ref() {
        Some(conn) => restore::counts(conn, &backup).map_err(|e| e.code().to_string())?,
        None => None,
    };
    Ok(BackupInfo {
        created_at: restore::created_at(&backup)
            .map(|time| time.format("%Y-%m-%dT%H:%M:%S").to_string()),
        cases: counts.map(|(cases, _)| cases),
        sessions: counts.map(|(_, sessions)| sessions),
    })
}

/// 還原沒有完成的原因。任何一種情況下，目前的資料庫都沒有被更動。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RestoreFailure {
    code: &'static str,
    detail: String,
    /// 連線是否已關閉，需要重新登入
    signed_out: bool,
}

impl RestoreFailure {
    fn before_closing(error: restore::RestoreError) -> Self {
        Self {
            code: error.code(),
            detail: error.to_string(),
            signed_out: false,
        }
    }
}

/// 還原資料庫。備份可能是 `.tndb`，也可能是 v1.6.x 的 `.db`（以檔案內容判斷），
/// 還原後一律是 `.tndb`。目前的資料會先備份；備份資料夾無法使用而改放在資料庫旁時，
/// 回傳那份備份的位置，供介面說明，其他情況回傳 null。
#[tauri::command(async)]
fn restore_database(
    backup_path: String,
    app_handle: AppHandle,
    db_path: State<DbPath>,
    db_conn: State<DbConnection>,
) -> Result<Option<String>, RestoreFailure> {
    let failed = |e: std::io::Error| RestoreFailure::before_closing(e.into());
    let backup = PathBuf::from(&backup_path);
    let _work = begin_whole_file_work();
    let current = db_path.0.lock().unwrap().clone();
    restore::check(&backup, &current).map_err(RestoreFailure::before_closing)?;

    // 1. 先把備份的內容準備好，這時還沒有動到目前的資料庫
    let target = current.with_extension("tndb");
    let staged = restore::stage(&backup, &target).map_err(failed)?;

    // 2. 從這裡開始不讓其他指令讀寫資料庫，備份目前的資料
    let mut connection = db_conn.0.lock().unwrap();
    let mut safety = None;
    if current.exists() {
        match backup_before_restore(&app_handle, &current) {
            Ok(moved) => safety = moved,
            Err(e) => {
                let _ = fs::remove_file(&staged);
                return Err(failed(e));
            }
        }
    }

    // 3. 關閉連線，換上準備好的檔案
    let was_open = connection.take().is_some();
    if let Err(e) = restore::commit(&staged, &target) {
        let _ = fs::remove_file(&staged);
        return Err(RestoreFailure {
            code: "RESTORE_FAILED",
            detail: e.to_string(),
            signed_out: was_open,
        });
    }
    *db_path.0.lock().unwrap() = target;
    drop(connection);
    println!("資料庫還原完成");

    Ok(safety.map(|path| path.to_string_lossy().to_string()))
}

/// 還原前備份目前的資料，放在設定的備份資料夾；放不進去（例如外接硬碟沒接）時
/// 改放在資料庫旁，並回傳檔案的位置。
fn backup_before_restore(
    app_handle: &AppHandle,
    current: &Path,
) -> std::io::Result<Option<PathBuf>> {
    let database_dir = current.parent().unwrap_or(Path::new("."));
    let chosen = backup_settings::load(&get_system_dir(app_handle)).folder_or(database_dir);
    let now = Local::now().naive_local();
    let create = |dir: &Path| {
        theranotes_lib::backups::create_before_restore(
            current,
            &dir.join(theranotes_lib::backups::SUBDIR),
            now,
        )
    };
    match create(&chosen) {
        Err(e) if chosen != database_dir => {
            eprintln!("無法備份到設定的資料夾，改放在資料庫旁: {}", e);
            create(database_dir).map(Some)
        }
        result => result.map(|_| None),
    }
}

#[tauri::command]
fn get_backup_settings(app_handle: AppHandle) -> BackupSettings {
    backup_settings::load(&get_system_dir(&app_handle))
}

#[tauri::command]
fn save_backup_settings(
    app_handle: AppHandle,
    settings: BackupChoices,
) -> Result<BackupSettings, String> {
    backup_settings::apply_choices(&get_system_dir(&app_handle), settings)
        .map_err(|e| e.to_string())
}

// --- 欄位可見性設定 Commands (v1.6.0) ---

#[tauri::command]
fn get_field_visibility_settings(app_handle: AppHandle) -> Result<FieldVisibilitySettings, String> {
    Ok(load_field_visibility_settings(&app_handle))
}

#[tauri::command]
fn save_field_visibility_settings(
    app_handle: AppHandle,
    settings: FieldVisibilitySettings,
) -> Result<(), String> {
    save_field_visibility_settings_file(&app_handle, &settings)
}

#[tauri::command]
fn reset_field_visibility_to_defaults(
    app_handle: AppHandle,
) -> Result<FieldVisibilitySettings, String> {
    let default_settings = FieldVisibilitySettings::default();
    save_field_visibility_settings_file(&app_handle, &default_settings)?;
    Ok(default_settings)
}

/// 備份資料夾的份數與占用空間
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BackupSummary {
    count: usize,
    total_bytes: u64,
    /// 所選的資料夾是否存在（外接硬碟沒接時是 false）
    folder_exists: bool,
}

#[tauri::command(async)]
fn backup_summary(backup_dir: String) -> Result<BackupSummary, String> {
    let folder = PathBuf::from(&backup_dir);
    let summary = theranotes_lib::backups::summary(&folder.join(theranotes_lib::backups::SUBDIR))
        .map_err(|e| e.to_string())?;
    Ok(BackupSummary {
        count: summary.count,
        total_bytes: summary.total_bytes,
        folder_exists: folder.is_dir(),
    })
}

/// 執行一次自動備份並記下結果。成功後才清理，最多只留設定的份數。
fn run_automatic_backup(app_handle: &AppHandle, settings: &BackupSettings) -> Result<(), String> {
    let system_dir = get_system_dir(app_handle);
    let folder = settings
        .backup_dir
        .as_deref()
        .filter(|dir| !dir.trim().is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| "未設定備份資料夾".to_string());
    let result = folder.and_then(|folder| create_backup(app_handle, &folder));
    let now = Local::now().to_rfc3339();
    let recorded = backup_settings::update(&system_dir, |saved| match &result {
        Ok(_) => {
            saved.last_backup_time = Some(now);
            saved.last_failure = None;
        }
        Err(detail) => {
            saved.last_failure = Some(BackupFailure {
                at: now,
                detail: detail.clone(),
            });
        }
    });
    if let Err(e) = recorded {
        eprintln!("記錄備份結果失敗: {}", e);
    }
    let created = result?;
    let backups_dir = created.parent().unwrap_or(Path::new("."));
    match theranotes_lib::backups::prune(backups_dir, settings.keep_count, &created) {
        Ok(removed) => {
            for path in &removed {
                println!("已刪除舊備份: {}", path.display());
            }
        }
        // 備份本身已經完成；清不掉舊的下次再試
        Err(e) => eprintln!("清理舊備份失敗: {}", e),
    }
    Ok(())
}

/// 登入後檢查是否該自動備份。有備份時回傳 true。
#[tauri::command(async)]
fn check_and_auto_backup(app_handle: AppHandle) -> Result<bool, String> {
    let settings = backup_settings::load(&get_system_dir(&app_handle));
    if !settings.due_on_startup(Local::now()) {
        return Ok(false);
    }
    run_automatic_backup(&app_handle, &settings)?;
    Ok(true)
}

/// 關閉時是否要自動備份。這次沒有登入過就沒有新的內容，不必再備份一次。
#[tauri::command(async)]
fn backup_due_on_exit(app_handle: AppHandle) -> bool {
    let signed_in = app_handle
        .state::<DbConnection>()
        .0
        .lock()
        .unwrap()
        .is_some();
    signed_in && backup_settings::load(&get_system_dir(&app_handle)).due_on_exit()
}

/// 這次關閉的自動備份是否已經開始（完成、失敗或被使用者略過都算）
#[derive(Default)]
struct ExitBackupStarted(std::sync::atomic::AtomicBool);

/// 關閉視窗時的自動備份
#[tauri::command(async)]
fn auto_backup_on_exit(app_handle: AppHandle) -> Result<(), String> {
    app_handle
        .state::<ExitBackupStarted>()
        .0
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let settings = backup_settings::load(&get_system_dir(&app_handle));
    run_automatic_backup(&app_handle, &settings)
}

// 重新加密整個資料庫，資料多時需要一段時間，所以不在主執行緒上執行（視窗才不會沒有回應）。
#[tauri::command(async)]
fn change_database_password(
    old_password: String,
    new_password: String,
    db_path: State<DbPath>,
    db_conn: State<DbConnection>,
    recovery_health: State<RecoveryHealth>,
) -> Result<Option<String>, String> {
    let old_password = Zeroizing::new(old_password);
    let new_password = Zeroizing::new(new_password);
    // 重新加密用的是另一條連線，所以全程持有鎖：期間不能有其他指令讀寫，也不能備份
    let _work = begin_whole_file_work();
    let mut open_connection = db_conn.0.lock().unwrap();
    // 1. 驗證舊密碼
    let current_path = db_path.0.lock().unwrap().clone();
    let conn = dbfile::open_file(&current_path).map_err(|e| e.to_string())?;
    conn.pragma_update(None, "key", old_password.as_str())
        .map_err(|e| e.to_string())?;

    // 測試舊密碼是否正確
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))
        .map_err(|e| {
            if e.to_string().contains("unauthorized")
                || e.to_string().contains("file is not a database")
            {
                WRONG_PASSWORD.to_string()
            } else {
                e.to_string()
            }
        })?;

    // 2. 修改密碼。已經發放過還原碼的資料庫要一併換發：還原資料存的是由密碼導出的金鑰，
    //    密碼一改舊的還原碼就失效，所以回傳新的還原碼讓介面顯示。
    //    尚未發放還原碼時先執行 rekey，重新連線後再發放（見下方）。
    let has_recovery = dbfile::has_tndb_extension(&current_path)
        && recovery::has_recovery_data(&conn).map_err(|e| e.to_string())?;
    let mut new_recovery_code = if has_recovery {
        Some(
            recovery::change_password(&conn, &new_password)
                .map_err(|e| format!("修改密碼失敗: {}", e))?,
        )
    } else {
        conn.pragma_update(None, "rekey", new_password.as_str())
            .map_err(|e| format!("修改密碼失敗: {}", e))?;
        None
    };

    println!("資料庫密碼已成功修改");

    // 3. 改用這條已換成新金鑰的連線。到這裡密碼已經改好，之後不能再回報失敗，
    //    否則使用者看不到新的還原碼，也不知道密碼已經改變。
    let conn = &*open_connection.insert(conn);

    // 原本沒有還原碼的資料庫，密碼改好後補發一組。失敗不影響已經完成的密碼修改，
    // 之後可在設定頁重新產生。
    if new_recovery_code.is_none() && dbfile::has_tndb_extension(&current_path) {
        match recovery::issue(conn, &new_password) {
            Ok(code) => new_recovery_code = Some(code),
            Err(e) => eprintln!("修改密碼後發放還原碼失敗: {}", e),
        }
    }
    let _ = security::record_today(conn, security::PASSWORD_CHANGED_KEY);
    if new_recovery_code.is_some() {
        let _ = security::record_today(conn, security::RECOVERY_ISSUED_KEY);
    }

    drop(open_connection);

    if new_recovery_code.is_some() {
        *recovery_health.0.lock().unwrap() = "healthy";
    }
    Ok(new_recovery_code)
}

// --- 還原碼 ---

/// 目前的資料庫是否已經發放過還原碼。需要已登入。
#[tauri::command]
fn has_recovery_code(db_conn: State<DbConnection>) -> Result<bool, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    recovery::has_recovery_data(conn).map_err(|e| e.to_string())
}

/// 產生（或重新產生）還原碼。需要輸入目前的密碼；舊的還原碼隨之失效。
/// 還原碼只在這裡回傳一次，程式不會另外保存。
#[tauri::command(async)]
fn issue_recovery_code(
    password: String,
    db_conn: State<DbConnection>,
    recovery_health: State<RecoveryHealth>,
) -> Result<String, String> {
    let password = Zeroizing::new(password);
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    let code = recovery::issue(conn, &password).map_err(recovery_error)?;
    let _ = security::record_today(conn, security::RECOVERY_ISSUED_KEY);
    *recovery_health.0.lock().unwrap() = "healthy";
    Ok(code)
}

/// 登入後檢查還原資料的結果，供介面決定是否提示重新產生還原碼。
/// 回傳 unknown（尚未檢查完）、not_issued、healthy、repaired 或 lost。
#[tauri::command]
fn recovery_code_health(recovery_health: State<RecoveryHealth>) -> &'static str {
    *recovery_health.0.lock().unwrap()
}

/// 忘記密碼的第一步：確認還原碼正確。不需要登入，也不會改動資料庫。
#[tauri::command(async)]
fn verify_recovery_code(code: String, db_path: State<DbPath>) -> Result<(), String> {
    let current_path = db_path.0.lock().unwrap().clone();
    if !current_path.exists() {
        return Err("DB_FILE_NOT_FOUND".to_string());
    }
    let code = Zeroizing::new(code);
    recovery::verify_code(&current_path, &code).map_err(recovery_error)
}

/// 忘記密碼的第二步：以還原碼設定新密碼。回傳新的還原碼；之後請用新密碼登入。
#[tauri::command(async)]
fn reset_password_with_recovery_code(
    code: String,
    new_password: String,
    db_path: State<DbPath>,
    db_conn: State<DbConnection>,
) -> Result<String, String> {
    let code = Zeroizing::new(code);
    let new_password = Zeroizing::new(new_password);
    if new_password.chars().count() < 4 {
        return Err("密碼至少需要 4 個字元".to_string());
    }
    let current_path = db_path.0.lock().unwrap().clone();
    if !current_path.exists() {
        return Err("DB_FILE_NOT_FOUND".to_string());
    }
    // 關閉現有連線，避免舊金鑰的連線留著
    *db_conn.0.lock().unwrap() = None;
    let new_code =
        recovery::reset_with_code(&current_path, &code, &new_password).map_err(recovery_error)?;

    // 記下日期（只供設定頁顯示）。資料庫尚未升級到有 app_meta 的版本時會失敗，略過即可。
    if let Ok(conn) = dbfile::open_file(&current_path) {
        if conn
            .pragma_update(None, "key", new_password.as_str())
            .is_ok()
        {
            let _ = security::record_today(&conn, security::PASSWORD_CHANGED_KEY);
            let _ = security::record_today(&conn, security::RECOVERY_ISSUED_KEY);
        }
    }
    Ok(new_code)
}

/// 設定頁「資料庫密碼」區塊顯示的資訊。需要已登入。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SecurityInfo {
    /// 上次設定或修改密碼的日期（YYYY-MM-DD）；由舊版升級的資料庫沒有紀錄
    password_changed_at: Option<String>,
    /// 目前這組還原碼的發放日期
    recovery_issued_at: Option<String>,
    has_recovery_code: bool,
}

#[tauri::command]
fn security_info(db_conn: State<DbConnection>) -> Result<SecurityInfo, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    Ok(SecurityInfo {
        password_changed_at: security::recorded(conn, security::PASSWORD_CHANGED_KEY),
        recovery_issued_at: security::recorded(conn, security::RECOVERY_ISSUED_KEY),
        has_recovery_code: recovery::has_recovery_data(conn).unwrap_or(false),
    })
}

// --- 保存還原碼：複製、下載文字檔、列印 ---

/// 複製還原碼後，隔多久自動清除剪貼簿（秒）
const CLIPBOARD_CLEAR_SECONDS: u64 = 60;

/// 複製到剪貼簿、等待清除的還原碼。計數用來分辨是哪一次複製排定的清除。
pub struct CopiedRecoveryCode(pub Mutex<(u64, Option<Zeroizing<String>>)>);

/// 把還原碼複製到剪貼簿，並排定稍後清除。回傳幾秒後清除，供畫面提示。
#[tauri::command]
fn copy_recovery_code(
    code: String,
    app_handle: AppHandle,
    copied: State<CopiedRecoveryCode>,
) -> Result<u64, String> {
    let code = Zeroizing::new(code);
    app_handle
        .clipboard()
        .write_text(code.as_str())
        .map_err(|e| e.to_string())?;
    let generation = {
        let mut guard = copied.0.lock().unwrap();
        guard.0 += 1;
        guard.1 = Some(code);
        guard.0
    };
    let handle = app_handle.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(CLIPBOARD_CLEAR_SECONDS));
        clear_copied_recovery_code(&handle, Some(generation));
    });
    Ok(CLIPBOARD_CLEAR_SECONDS)
}

/// 清除剪貼簿裡的還原碼。`generation` 有值時，只處理那一次複製（之後又複製過就交給新的排程）。
/// 只在剪貼簿裡仍是那組還原碼時才清除，不動使用者之後複製的其他內容。
fn clear_copied_recovery_code(app_handle: &AppHandle, generation: Option<u64>) {
    let state = app_handle.state::<CopiedRecoveryCode>();
    let mut guard = state.0.lock().unwrap();
    if generation.is_some_and(|g| g != guard.0) {
        return;
    }
    let Some(code) = guard.1.take() else {
        return;
    };
    let clipboard = app_handle.clipboard();
    if clipboard
        .read_text()
        .is_ok_and(|text| text == code.as_str())
    {
        let _ = clipboard.clear();
    }
}

/// 還原碼文字檔的預設儲存資料夾：文件、桌面、下載、家目錄中第一個不是資料庫資料夾的。
/// 都不合適時回傳 `None`。
#[tauri::command]
fn recovery_code_save_dir(app_handle: AppHandle, db_path: State<DbPath>) -> Option<String> {
    let db_file = db_path.0.lock().unwrap().clone();
    let db_dir = db_file.parent()?;
    let paths = app_handle.path();
    let candidates: Vec<PathBuf> = [
        paths.document_dir(),
        paths.desktop_dir(),
        paths.download_dir(),
        paths.home_dir(),
    ]
    .into_iter()
    .flatten()
    .collect();
    security::default_code_dir(db_dir, &candidates).map(|dir| dir.to_string_lossy().to_string())
}

/// 把還原碼文字檔存到使用者在儲存對話框選的位置。
#[tauri::command]
fn save_recovery_code_file(path: String, contents: String) -> Result<(), String> {
    let contents = Zeroizing::new(contents);
    let path = PathBuf::from(path);
    if !security::is_text_file_path(&path) {
        return Err("還原碼只能存成 .txt 檔".to_string());
    }
    fs::write(&path, contents.as_bytes()).map_err(|e| e.to_string())
}

/// 開啟系統的列印對話框，列印目前視窗的內容（畫面用列印樣式只留還原碼）。
#[tauri::command]
fn print_window(window: tauri::WebviewWindow) -> Result<(), String> {
    window.print().map_err(|e| e.to_string())
}

// --- 附件管理相關指令 ---

// --- 附件 ---
// 附件存在加密資料庫的 attachments 資料表，規則見 theranotes_lib::attachments。
// 個案的附件欄位存參照（attachment:<編號>/<檔名>）；尚未移入的舊版附件仍是相對路徑。

fn attachment_error(error: attachments::AttachmentError) -> String {
    error.code()
}

/// 在背景執行緒對資料庫做一件附件的事，讀寫大檔案時畫面不會停住
async fn attachment_work<T: Send + 'static>(
    app_handle: AppHandle,
    work: impl FnOnce(&Connection, &Path) -> attachments::Result<T> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let db_dir = current_db_dir(&app_handle)?;
        with_connection(&app_handle, |conn| {
            work(conn, &db_dir).map_err(attachment_error)
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// 個案的所有附件（附件頁的清單）
#[tauri::command]
async fn list_case_attachments(
    case_id: i64,
    app_handle: AppHandle,
) -> Result<Vec<attachments::Entry>, String> {
    attachment_work(app_handle, move |conn, db_dir| {
        attachments::list_for_case(conn, db_dir, case_id)
    })
    .await
}

/// 存入附件；有指定欄位（家庭圖）時同時把參照寫進個案的該欄位。回傳參照。
fn store_case_attachment(
    conn: &Connection,
    case_id: i64,
    slot: Option<&str>,
    store: impl FnOnce(&Connection) -> attachments::Result<i64>,
) -> attachments::Result<String> {
    use attachments::AttachmentError;

    if slot.is_some_and(|slot| !attachments::CASE_SLOTS.contains(&slot)) {
        return Err(AttachmentError::Invalid("未知的附件欄位"));
    }
    let transaction = conn.unchecked_transaction()?;
    let exists: bool = transaction.query_row(
        "SELECT EXISTS (SELECT 1 FROM cases WHERE id = ?1)",
        [case_id],
        |row| row.get(0),
    )?;
    if !exists {
        return Err(AttachmentError::Invalid("找不到指定的個案"));
    }
    let id = store(&transaction)?;
    let info = attachments::info(&transaction, id)?.ok_or(AttachmentError::NotFound)?;
    let reference = attachments::make_ref(id, &info.file_name);
    if let Some(slot) = slot {
        transaction.execute(
            &format!("UPDATE cases SET {slot} = ?1 WHERE id = ?2"),
            rusqlite::params![reference, case_id],
        )?;
    }
    transaction.commit()?;
    Ok(reference)
}

/// 把選取或拖曳進來的檔案存成附件，回傳參照
#[tauri::command]
async fn add_attachment_file(
    path: String,
    case_id: i64,
    slot: Option<String>,
    app_handle: AppHandle,
) -> Result<String, String> {
    // 讀檔時不佔用資料庫：檔案在雲端或網路資料夾時可能很慢，其他畫面仍要能操作
    let (file_name, bytes) = tauri::async_runtime::spawn_blocking(move || {
        attachments::read_upload(Path::new(&path)).map_err(attachment_error)
    })
    .await
    .map_err(|e| e.to_string())??;
    attachment_work(app_handle, move |conn, _| {
        store_case_attachment(conn, case_id, slot.as_deref(), |conn| {
            attachments::add_bytes(
                conn,
                attachments::NewAttachment {
                    case_id,
                    session_id: None,
                    file_name: &file_name,
                    source: None,
                },
                &bytes,
            )
        })
    })
    .await
}

/// 貼上的檔案要存到哪裡，放在請求的 x-attachment 標頭（內容本身是請求的主體，不轉成 JSON）
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PastedAttachment {
    case_id: i64,
    file_name: String,
    slot: Option<String>,
}

/// 把貼上的檔案存成附件，回傳參照
#[tauri::command]
async fn add_attachment_bytes(
    request: tauri::ipc::Request<'_>,
    app_handle: AppHandle,
) -> Result<String, String> {
    let pasted: PastedAttachment = request
        .headers()
        .get("x-attachment")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| serde_json::from_str(value).ok())
        .ok_or("附件資料不正確")?;
    let bytes: Vec<u8> = match request.body() {
        tauri::ipc::InvokeBody::Raw(bytes) => bytes.clone(),
        // 系統的 WebView 不支援直接傳送二進位內容時，Tauri 會改成數字陣列
        tauri::ipc::InvokeBody::Json(value) => {
            serde_json::from_value(value.clone()).map_err(|_| "附件資料不正確")?
        }
    };
    attachment_work(app_handle, move |conn, _| {
        attachments::check_type(&pasted.file_name)?;
        let size = bytes.len() as u64;
        if size > attachments::MAX_UPLOAD_BYTES {
            return Err(attachments::AttachmentError::TooLarge {
                size,
                limit: attachments::MAX_UPLOAD_BYTES,
            });
        }
        store_case_attachment(conn, pasted.case_id, pasted.slot.as_deref(), |conn| {
            attachments::add_bytes(
                conn,
                attachments::NewAttachment {
                    case_id: pasted.case_id,
                    session_id: None,
                    file_name: &pasted.file_name,
                    source: None,
                },
                &bytes,
            )
        })
    })
    .await
}

/// 附件內容從哪裡來：資料庫，或尚未移入的舊版檔案
enum AttachmentSource {
    Stored(i64),
    Legacy(PathBuf),
}

fn attachment_source(reference: &str, db_dir: &Path) -> attachments::Result<AttachmentSource> {
    use attachments::AttachmentError;
    if attachments::is_ref(reference) {
        return attachments::parse_ref(reference)
            .map(AttachmentSource::Stored)
            .ok_or(AttachmentError::Invalid("參照格式不正確"));
    }
    attachments::resolve_legacy_path(db_dir, reference)
        .filter(|path| path.is_file())
        .map(AttachmentSource::Legacy)
        .ok_or(AttachmentError::NotFound)
}

/// 讀出附件內容，供程式內預覽。內容只經過記憶體，不寫到磁碟。
#[tauri::command]
async fn read_attachment(
    reference: String,
    app_handle: AppHandle,
) -> Result<tauri::ipc::Response, String> {
    attachment_work(app_handle, move |conn, db_dir| {
        match attachment_source(&reference, db_dir)? {
            AttachmentSource::Stored(id) => attachments::read_all(conn, id),
            AttachmentSource::Legacy(path) => Ok(fs::read(path)?),
        }
    })
    .await
    .map(tauri::ipc::Response::new)
}

/// 另存檔案：把附件的內容寫到使用者在儲存對話框選的位置
#[tauri::command]
async fn save_attachment_as(
    reference: String,
    path: String,
    app_handle: AppHandle,
) -> Result<(), String> {
    // 先把內容讀進記憶體，寫檔時就不佔用資料庫：目的地可能是很慢的隨身碟或網路資料夾。
    // 很大的附件（只會來自 1.x）才邊讀邊寫
    let target = PathBuf::from(path);
    let direct = target.clone();
    let content = attachment_work(app_handle, move |conn, db_dir| {
        match attachment_source(&reference, db_dir)? {
            AttachmentSource::Stored(id) => {
                let info =
                    attachments::info(conn, id)?.ok_or(attachments::AttachmentError::NotFound)?;
                if info.size <= attachments::IN_MEMORY_BYTES {
                    return Ok(SaveContent::Bytes(attachments::read_all(conn, id)?));
                }
                attachments::save_as(&direct, |writer| attachments::write_to(conn, id, writer))?;
                Ok(SaveContent::Written)
            }
            AttachmentSource::Legacy(from) => Ok(SaveContent::File(from)),
        }
    })
    .await?;
    tauri::async_runtime::spawn_blocking(move || {
        match content {
            SaveContent::Written => Ok(()),
            SaveContent::Bytes(bytes) => attachments::save_as(&target, |writer| {
                writer.write_all(&bytes)?;
                Ok(bytes.len() as u64)
            }),
            SaveContent::File(from) => attachments::save_as(&target, |writer| {
                Ok(std::io::copy(&mut fs::File::open(from)?, writer)?)
            }),
        }
        .map_err(attachment_error)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// 另存檔案時要寫出的內容
enum SaveContent {
    Bytes(Vec<u8>),
    /// 尚未移入資料庫的舊版檔案
    File(PathBuf),
    /// 已經寫好了
    Written,
}

/// 開啟附件時暫時取出的檔案放在這裡；程式啟動與結束時清空
fn opened_attachments_dir(app_handle: &AppHandle) -> Option<PathBuf> {
    app_handle
        .path()
        .app_cache_dir()
        .ok()
        .map(|dir| dir.join("opened-attachments"))
}

fn clear_opened_attachments(app_handle: &AppHandle) {
    if let Some(dir) = opened_attachments_dir(app_handle) {
        attachments::clear_extracted(&dir);
    }
}

/// 以外部程式開啟附件：取出成唯讀的暫存檔後，交給系統預設的程式
#[tauri::command]
async fn open_attachment(reference: String, app_handle: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;

    let folder = opened_attachments_dir(&app_handle).ok_or("無法取得暫存資料夾")?;
    let mut random = [0u8; 8];
    getrandom::fill(&mut random).map_err(|e| e.to_string())?;
    let folder = folder.join(
        random
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>(),
    );

    let path = attachment_work(
        app_handle.clone(),
        move |conn, db_dir| match attachment_source(&reference, db_dir)? {
            AttachmentSource::Stored(id) => attachments::extract_read_only(conn, id, &folder),
            AttachmentSource::Legacy(path) => Ok(path),
        },
    )
    .await?;
    app_handle
        .opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| {
            eprintln!("開啟附件失敗: {}", e);
            "ATTACHMENT_NO_PROGRAM".to_string()
        })
}

/// 刪除附件，並清空指向它的個案欄位
#[tauri::command]
async fn delete_attachment(
    case_id: i64,
    reference: String,
    app_handle: AppHandle,
) -> Result<(), String> {
    attachment_work(app_handle, move |conn, db_dir| {
        attachments::remove(conn, db_dir, case_id, &reference)
    })
    .await
}

/// 改變附件屬於哪一次晤談；沒有給紀錄編號時只屬於個案
#[tauri::command]
async fn set_attachment_session(
    id: i64,
    session_id: Option<i64>,
    app_handle: AppHandle,
) -> Result<(), String> {
    attachment_work(app_handle, move |conn, _| {
        attachments::assign_session(conn, id, session_id)
    })
    .await
}

/// 舊版附件移入的結果
#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct LegacyAttachmentReport {
    imported: usize,
    missing: usize,
    failed: usize,
    /// 已移入、原檔仍在磁碟上的數量
    originals: usize,
    /// 是否要詢問使用者刪除原檔
    ask_to_delete: bool,
}

#[derive(Debug, Serialize, Clone)]
struct LegacyAttachmentProgress {
    done: usize,
    total: usize,
}

fn current_db_dir(app_handle: &AppHandle) -> Result<PathBuf, String> {
    let db_file_path = app_handle.state::<DbPath>().0.lock().unwrap().clone();
    db_file_path
        .parent()
        .map(Path::to_path_buf)
        .ok_or("無法取得資料庫目錄".to_string())
}

fn with_connection<T>(
    app_handle: &AppHandle,
    action: impl FnOnce(&Connection) -> Result<T, String>,
) -> Result<T, String> {
    let state = app_handle.state::<DbConnection>();
    let conn_lock = state.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    action(conn)
}

/// 把舊版放在資料庫旁的附件逐一移入資料庫。登入後由前端呼叫，
/// 期間以 legacy-attachments-progress 事件回報進度。每移入一個就釋放資料庫，
/// 其他動作不會被整批卡住。原檔不刪除，另由使用者決定。
#[tauri::command]
async fn import_legacy_attachments(
    app_handle: AppHandle,
) -> Result<LegacyAttachmentReport, String> {
    tauri::async_runtime::spawn_blocking(move || import_legacy_attachments_now(&app_handle))
        .await
        .map_err(|e| e.to_string())?
}

fn import_legacy_attachments_now(app_handle: &AppHandle) -> Result<LegacyAttachmentReport, String> {
    let db_dir = current_db_dir(app_handle)?;
    let pending = with_connection(app_handle, |conn| {
        attachments::pending_legacy(conn).map_err(|e| e.to_string())
    })?;

    let total = pending.len();
    let mut report = LegacyAttachmentReport {
        imported: 0,
        missing: 0,
        failed: 0,
        originals: 0,
        ask_to_delete: false,
    };
    let progress = |done: usize| {
        if total > 0 {
            let _ = app_handle.emit(
                "legacy-attachments-progress",
                LegacyAttachmentProgress { done, total },
            );
        }
    };
    progress(0);

    for (index, slot) in pending.iter().enumerate() {
        let outcome = with_connection(app_handle, |conn| {
            attachments::import_legacy_slot(conn, &db_dir, slot).map_err(|e| e.to_string())
        });
        match outcome {
            Ok(attachments::SlotOutcome::Imported(_)) => report.imported += 1,
            Ok(attachments::SlotOutcome::Missing) => report.missing += 1,
            Ok(_) => report.failed += 1,
            Err(error) => {
                // 只記下錯誤種類，不記檔名（檔名可能含個案姓名）
                eprintln!("移入舊版附件失敗（個案 {}）：{}", slot.case_id, error);
                report.failed += 1;
            }
        }
        progress(index + 1);
    }

    with_connection(app_handle, |conn| {
        report.originals = attachments::legacy_originals(conn, &db_dir)
            .map_err(|e| e.to_string())?
            .len();
        let keep = attachments::meta_get(conn, attachments::KEEP_LEGACY_ORIGINALS_KEY)
            .map_err(|e| e.to_string())?
            .is_some_and(|value| value == "1");
        report.ask_to_delete = report.originals > 0 && !keep;
        Ok(())
    })?;
    println!(
        "舊版附件：移入 {}，找不到 {}，未處理 {}，原檔 {}",
        report.imported, report.missing, report.failed, report.originals
    );
    Ok(report)
}

/// 刪除已移入資料庫的舊版附件原檔，回傳刪除的數量
#[tauri::command]
fn delete_legacy_attachment_originals(
    app_handle: AppHandle,
    db_conn: State<DbConnection>,
) -> Result<usize, String> {
    let db_dir = current_db_dir(&app_handle)?;
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    let removed = attachments::delete_legacy_originals(conn, &db_dir).map_err(|e| e.to_string())?;
    // 刪過之後若又有原檔（例如還原舊備份），仍會再詢問
    attachments::meta_set(conn, attachments::KEEP_LEGACY_ORIGINALS_KEY, "0")
        .map_err(|e| e.to_string())?;
    Ok(removed)
}

/// 舊版附件資料夾的位置，以及其中已移入資料庫的檔案數
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LegacyAttachmentFolder {
    path: String,
    count: usize,
    /// 刪除附件或個案時是否一併刪除原檔
    sync_deletion: bool,
}

/// 設定頁用來決定是否顯示「舊版附件資料夾」，count 為 0 時不顯示。
/// 要逐一比對檔案內容，附件多時需要一段時間，所以不在主執行緒上執行。
#[tauri::command(async)]
fn legacy_attachment_folder(
    app_handle: AppHandle,
    db_conn: State<DbConnection>,
) -> Result<LegacyAttachmentFolder, String> {
    let db_dir = current_db_dir(&app_handle)?;
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    let originals = attachments::legacy_originals(conn, &db_dir).map_err(|e| e.to_string())?;
    Ok(LegacyAttachmentFolder {
        path: db_dir
            .join(attachments::LEGACY_DIR)
            .to_string_lossy()
            .to_string(),
        count: originals.len(),
        sync_deletion: attachments::deletes_originals(conn).map_err(|e| e.to_string())?,
    })
}

/// 設定頁的「同步刪除舊檔案」
#[tauri::command]
fn set_legacy_sync_deletion(enabled: bool, db_conn: State<DbConnection>) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    attachments::set_deletes_originals(conn, enabled).map_err(|e| e.to_string())
}

/// 使用者選擇保留舊版附件原檔：之後不再詢問，刪除附件時也不更動原檔
#[tauri::command]
fn keep_legacy_attachment_originals(db_conn: State<DbConnection>) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;
    attachments::meta_set(conn, attachments::KEEP_LEGACY_ORIGINALS_KEY, "1")
        .map_err(|e| e.to_string())
}

// --- 程式主入口 (保持不變) ---
fn main() {
    // ... 內容不變 ...
    tauri::Builder::default()
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            // 複製 OpenSSL DLL 到 exe 所在目錄（如果需要的話）
            #[cfg(target_os = "windows")]
            {
                use std::env;

                if let Ok(exe_path) = env::current_exe() {
                    if let Some(exe_dir) = exe_path.parent() {
                        // 從 resources 目錄複製 DLL（如果存在）
                        let resource_dir = app.path().resource_dir().ok();
                        if let Some(res_dir) = resource_dir {
                            let dlls = ["libcrypto-3-x64.dll", "libssl-3-x64.dll"];
                            for dll in &dlls {
                                let src = res_dir.join(dll);
                                let dst = exe_dir.join(dll);
                                if src.exists() && !dst.exists() {
                                    let _ = fs::copy(&src, &dst);
                                }
                            }
                        }
                    }
                }
            }

            let data_dir = get_data_dir(app.handle());
            if !data_dir.exists() {
                fs::create_dir_all(&data_dir).expect("無法建立資料夾");
            }

            // 遷移舊配置檔到 system 資料夾（向下相容）
            migrate_config_files_to_system(app.handle());

            let db_path = dbfile::locate(&data_dir);

            app.manage(DbPath(Mutex::new(db_path.clone())));
            app.manage(DbConnection(Mutex::new(None)));
            app.manage(ExitBackupStarted::default());
            app.manage(RecoveryHealth(Mutex::new("unknown")));
            app.manage(CopiedRecoveryCode(Mutex::new((0, None))));
            spawn_background_reclaim(app.handle().clone());
            // 上次開啟附件時解出的暫存檔
            clear_opened_attachments(app.handle());

            Ok(())
        })
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .invoke_handler(tauri::generate_handler![
            add_case,
            unlock_database,
            list_cases,
            get_case_details,
            update_case,
            delete_case,
            add_session,
            list_sessions,
            get_session_details,
            update_session,
            delete_session,
            load_draft,
            save_draft,
            discard_draft,
            import_legacy_drafts,
            today_data,
            dismiss_pending_record,
            get_schedule_preferences,
            sidebar_data,
            set_case_pinned,
            create_case_group,
            rename_case_group,
            delete_case_group,
            set_case_group_collapsed,
            reorder_case_groups,
            case_placement,
            set_case_groups,
            record_recent_case,
            clear_recent_cases,
            save_schedule_preferences,
            get_general_preferences,
            save_general_preferences,
            get_format_preferences,
            save_format_preferences,
            get_sidebar_preferences,
            save_sidebar_preferences,
            set_interface_zoom,
            add_appointment,
            list_appointments_by_date_range,
            get_case_appointments,
            update_appointment,
            delete_appointment,
            replace_week_appointments,
            list_events,
            add_event,
            update_event,
            delete_event,
            get_session_count,
            get_total_session_count,
            get_case_count,
            get_current_db_dir,
            get_default_db_dirs,
            database_in_folder,
            set_custom_db_dir,
            set_existing_db_path,
            reset_to_default_path,
            is_first_run,
            reset_first_run,
            change_database_password,
            has_recovery_code,
            recovery_code_health,
            issue_recovery_code,
            verify_recovery_code,
            reset_password_with_recovery_code,
            database_location,
            security_info,
            copy_recovery_code,
            recovery_code_save_dir,
            save_recovery_code_file,
            print_window,
            export_sessions,
            get_donation_prompt_shown,
            set_donation_prompt_shown,
            get_ui_state,
            save_ui_state_cmd,
            backup_database,
            restore_database,
            export_database_as_db,
            get_backup_settings,
            save_backup_settings,
            inspect_backup,
            check_and_auto_backup,
            backup_due_on_exit,
            auto_backup_on_exit,
            get_field_visibility_settings,
            save_field_visibility_settings,
            reset_field_visibility_to_defaults,
            list_case_attachments,
            add_attachment_file,
            add_attachment_bytes,
            read_attachment,
            save_attachment_as,
            open_attachment,
            delete_attachment,
            set_attachment_session,
            import_legacy_attachments,
            delete_legacy_attachment_originals,
            keep_legacy_attachment_originals,
            backup_summary,
            legacy_attachment_folder,
            set_legacy_sync_deletion
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|app_handle, event| {
            if let tauri::RunEvent::Exit = event {
                // macOS 按 Command+Q 時不經過關閉視窗，「每次關閉時」的備份在這裡補做
                if cfg!(target_os = "macos") {
                    let started = &app_handle.state::<ExitBackupStarted>().0;
                    let started = started.load(std::sync::atomic::Ordering::SeqCst);
                    if !started && backup_due_on_exit(app_handle.clone()) {
                        if let Err(e) = auto_backup_on_exit(app_handle.clone()) {
                            eprintln!("結束時備份失敗: {}", e);
                        }
                    }
                }
                // 結束時清掉開啟附件用的暫存檔
                clear_opened_attachments(app_handle);
                // 還原碼若還留在剪貼簿，結束前清掉
                clear_copied_recovery_code(app_handle, None);
            }
        });
}

#[cfg(test)]
mod docx_export_tests {
    use super::*;

    #[test]
    fn empty_columns_are_read_as_empty_values() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        let (text, number, kept_text, kept_number) = conn
            .query_row("SELECT NULL, NULL, '女', 1", [], |row| {
                Ok((
                    text_or_empty(row, 0)?,
                    integer_or_zero(row, 1)?,
                    text_or_empty(row, 2)?,
                    integer_or_zero(row, 3)?,
                ))
            })
            .unwrap();
        assert_eq!(text, "");
        assert_eq!(number, 0);
        assert_eq!(kept_text, "女");
        assert_eq!(kept_number, 1);
    }
    use docx::Block;

    // 虛構的測試資料，不對應任何真實個案
    fn sample_case() -> Case {
        serde_json::from_value(serde_json::json!({
            "id": 1,
            "client_id": "A-0001",
            "name": "測試個案",
            "gender": "女",
            "birth_date": "2000-01-01",
            "identifier_no": "X000000000",
            "phone": "0900-000-000",
            "email": "sample@example.com",
            "case_status": "晤談中",
            "risk_level": "低",
            "case_open_date": "2026-01-05",
            "case_source": "自行求助",
            "is_recorded": 0,
            "is_flexible_time": 0,
            "counseling_location": "第一晤談室",
            "occupation": "學生",
            "case_conceptualization": "（範例）個案近期因課業壓力出現睡眠困擾。\n初步以壓力調適與作息調整為方向。",
            "remarks": "含特殊字元的備註 <A&B> \"引號\"",
            "created_at": "2026-01-05 10:00:00"
        }))
        .unwrap()
    }

    fn session(
        title: Option<&str>,
        notes: Option<&str>,
        psychologist_notes: Option<&str>,
    ) -> Session {
        Session {
            id: 1,
            case_id: 1,
            session_date: "2026-01-05".to_string(),
            session_time: Some("14:00".to_string()),
            title: title.map(str::to_string),
            notes: notes.map(str::to_string),
            psychologist_notes: psychologist_notes.map(str::to_string),
            created_at: "2026-01-05 15:00:00".to_string(),
        }
    }

    fn sample_sessions() -> Vec<Session> {
        vec![
            session(
                Some("第一次晤談：建立關係與蒐集資料"),
                Some("（範例）個案準時到達，表示這兩週睡眠時間不固定，平均入睡時間約凌晨兩點。\n\n晤談中討論了目前的作息安排，以及考試前的準備方式。個案能清楚描述自己的狀況，並願意嘗試記錄睡眠日誌。\n\n下次晤談前的約定：\n\t1. 每日記錄就寢與起床時間\n\t2. 睡前一小時不使用手機"),
                Some("（範例）個案語速偏快，談到家人時停頓較多，後續可再了解。"),
            ),
            session(
                Some("第二次晤談"),
                Some("（範例）檢視睡眠日誌，入睡時間提前約四十分鐘。個案表示白天精神有改善。"),
                None,
            ),
            session(None, None, None),
        ]
    }

    fn paragraphs(document: &docx::Document) -> Vec<String> {
        document
            .blocks
            .iter()
            .filter_map(|block| match block {
                Block::Paragraph(p) => Some(p.runs.iter().map(|r| r.text.as_str()).collect()),
                Block::Table(_) => None,
            })
            .collect()
    }

    fn table_rows(document: &docx::Document) -> Vec<Vec<String>> {
        document
            .blocks
            .iter()
            .find_map(|block| match block {
                Block::Table(table) => Some(table),
                Block::Paragraph(_) => None,
            })
            .expect("應該有個案資訊表")
            .rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|cell| {
                        cell.paragraph
                            .runs
                            .iter()
                            .map(|r| r.text.as_str())
                            .collect()
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn sessions_are_laid_out_in_order() {
        let document = build_docx_document(None, None, &sample_sessions(), "2026-01-06 09:00");
        assert_eq!(
            paragraphs(&document),
            [
                "  TheraNotes",
                "諮商紀錄",
                "共 3 次晤談　　匯出於 2026-01-06 09:00",
                "第一次晤談：建立關係與蒐集資料",
                "2026-01-05　14:00",
                "諮商紀錄",
                sample_sessions()[0].notes.as_deref().unwrap(),
                "心理師札記",
                "（範例）個案語速偏快，談到家人時停頓較多，後續可再了解。",
                "第二次晤談",
                "2026-01-05　14:00",
                "諮商紀錄",
                "（範例）檢視睡眠日誌，入睡時間提前約四十分鐘。個案表示白天精神有改善。",
                "未命名",
                "2026-01-05　14:00",
            ]
        );
        assert_eq!(document.header_right, "");
        assert_eq!(document.footer_left, "由 TheraNotes 匯出　2026-01-06 09:00");
    }

    #[test]
    fn case_fields_go_into_the_table() {
        let case = sample_case();
        let document = build_docx_document(Some(&case), None, &[], "2026-01-06 09:00");
        let rows = table_rows(&document);

        // 短欄位兩組並排
        assert_eq!(rows[0], ["個案代號", "A-0001", "姓名", "測試個案"]);
        // 內容較長或有換行的欄位獨占一列，內容保持原樣
        let long = rows
            .iter()
            .find(|row| row[0] == "個案概念化")
            .expect("應該有個案概念化");
        assert_eq!(long.len(), 2);
        assert_eq!(long[1], case.case_conceptualization.clone().unwrap());
        // 每個欄位都只出現一次
        let names: Vec<&String> = rows.iter().flat_map(|row| row.iter().step_by(2)).collect();
        let mut unique = names.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(names.len(), unique.len());

        assert_eq!(document.header_right, "個案代號 A-0001");
        assert!(paragraphs(&document)[2].starts_with("個案代號 A-0001　　共 0 次晤談"));
    }

    #[test]
    fn hidden_fields_stay_out_of_the_export() {
        let case = sample_case();
        let settings = FieldVisibilitySettings {
            show_phone: false,
            ..FieldVisibilitySettings::default()
        };
        let document = build_docx_document(Some(&case), Some(&settings), &[], "2026-01-06 09:00");
        let rows = table_rows(&document);
        assert!(!rows.iter().flatten().any(|text| text == "電話"));
        assert!(!rows
            .iter()
            .flatten()
            .any(|text| text.contains("0900-000-000")));
    }

    #[test]
    fn exported_file_is_a_readable_docx() {
        let path = std::env::var("THERANOTES_DOCX_SAMPLE")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| {
                std::env::temp_dir()
                    .join(format!("theranotes-docx-test-{}.docx", std::process::id()))
            });
        generate_docx_export(
            Some(&sample_case()),
            None,
            &sample_sessions(),
            path.to_str().unwrap(),
        )
        .unwrap();
        let bytes = std::fs::read(&path).unwrap();
        if std::env::var("THERANOTES_DOCX_SAMPLE").is_err() {
            let _ = std::fs::remove_file(&path);
        }

        let files = docx::read_zip_for_tests(&bytes);
        let document = String::from_utf8(files["word/document.xml"].clone()).unwrap();
        docx::assert_balanced_for_tests(&document);
        assert!(document.contains("含特殊字元的備註 &lt;A&amp;B&gt; &quot;引號&quot;"));
        assert!(document.contains("<w:tab/>"));
        // 標誌圖是真正的 PNG
        assert_eq!(&files["word/media/logo.png"][..8], b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn pdf_export_uses_the_same_fields_and_sessions() {
        let case = sample_case();
        let sessions = sample_sessions();
        let data = build_pdf_data(Some(&case), None, &sessions, "2026-01-06 09:00");
        assert_eq!(data.header_right, "個案代號 A-0001");
        assert_eq!(data.fields[0].name, "個案代號");
        assert_eq!(data.fields[0].lines, vec!["A-0001"]);
        assert_eq!(data.fields.len(), export_case_fields(&case, None).len());
        assert_eq!(data.sessions.len(), sessions.len());
        assert!(data.fields.iter().any(|f| f.wide && f.lines.len() > 1));

        let path = std::env::var("THERANOTES_PDF_SAMPLE")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir().join("theranotes-export-test.pdf"));
        generate_pdf_export(Some(&case), None, &sessions, path.to_str().unwrap()).unwrap();
        assert!(std::fs::read(&path).unwrap().starts_with(b"%PDF"));
    }
}

#[cfg(test)]
mod field_visibility_tests {
    use super::*;

    #[test]
    fn default_settings_do_not_change_when_merged() {
        let defaults = FieldVisibilitySettings::default();
        assert_eq!(
            serde_json::to_value(defaults.clone()).unwrap(),
            serde_json::to_value(defaults.merged()).unwrap()
        );
    }

    #[test]
    fn a_partly_enabled_group_counts_as_enabled() {
        let old = FieldVisibilitySettings {
            show_recurr_day_of_week: true,
            show_recurr_start_time: false,
            show_phone: false,
            ..FieldVisibilitySettings::default()
        };
        let merged = old.merged();
        assert!(merged.show_recurr_day_of_week && merged.show_recurr_start_time);
        assert!(!merged.show_phone);
    }

    #[test]
    fn settings_saved_by_1_x_show_the_attachments_page() {
        let mut old = serde_json::to_value(FieldVisibilitySettings::default()).unwrap();
        let fields = old.as_object_mut().unwrap();
        fields.remove("show_attachments");
        fields.insert("show_attachment_1".into(), false.into());
        fields.insert("show_phone".into(), true.into());
        let loaded: FieldVisibilitySettings = serde_json::from_value(old).unwrap();
        assert!(loaded.show_attachments);
        assert!(loaded.show_phone);
    }
}
