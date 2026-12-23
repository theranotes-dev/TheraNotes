// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app_menu;

use chrono::{DateTime, Local};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_clipboard_manager::ClipboardExt;
use theranotes_lib::attachments;
use theranotes_lib::backup_settings::{
    BackupChoices, BackupFailure, BackupSchedule, BackupSettings,
};
use theranotes_lib::device_settings::{Database, DeviceSettings};
use theranotes_lib::export;
use theranotes_lib::open_file;
use theranotes_lib::restore;
use theranotes_lib::security;
use theranotes_lib::tndb::convert as dbfile;
use theranotes_lib::tndb::recovery;
use zeroize::Zeroizing;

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
    /// 固定時段每幾週一次：1 是每週，2 是隔週
    #[serde(default = "every_week")]
    recurr_interval_weeks: i64,
    /// 隔週時，其中一次有晤談的日期
    #[serde(default)]
    recurr_anchor_date: Option<String>,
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
    /// 紀錄標籤，寫法同個案標籤：`#睡眠 #家庭`
    session_tags: Option<String>,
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
    custom_db_dir: Option<String>, // 儲存資料夾路徑，而非檔案路徑
    /// 資料庫的檔名。2.0 才開始記錄，沒有時依 `dbfile::locate` 在資料夾裡找
    custom_db_file: Option<String>,
    donation_prompt_shown: Option<bool>, // 是否已顯示過贊助提示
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

/// 表單欄位的設定，存在資料庫裡（舊的設定檔登入時已移入，見 `legacy_settings`）
fn load_field_visibility_settings(conn: &Connection) -> FieldVisibilitySettings {
    theranotes_lib::preferences::load_form_fields(conn)
        .and_then(|fields| serde_json::from_value::<FieldVisibilitySettings>(fields).ok())
        .unwrap_or_default()
        .merged()
}

fn save_field_visibility(
    conn: &Connection,
    settings: &FieldVisibilitySettings,
) -> Result<(), String> {
    let fields = serde_json::to_value(settings).map_err(|e| e.to_string())?;
    theranotes_lib::preferences::save_form_fields(conn, &fields).map_err(|e| e.to_string())
}

fn load_settings(app_handle: &AppHandle) -> AppSettings {
    let settings_path = get_settings_path(app_handle);
    if settings_path.exists() {
        let content = fs::read_to_string(&settings_path).unwrap_or_default();
        let mut settings: AppSettings = serde_json::from_str(&content).unwrap_or(AppSettings {
            custom_db_dir: None,
            custom_db_file: None,
            donation_prompt_shown: None,
        });
        // 先前存下的磁碟最上層少了結尾的斜線
        settings.custom_db_dir = settings.custom_db_dir.as_deref().map(dbfile::folder_path);
        settings
    } else {
        AppSettings {
            custom_db_dir: None,
            custom_db_file: None,
            donation_prompt_shown: None,
        }
    }
}

fn save_settings(app_handle: &AppHandle, settings: &AppSettings) -> Result<(), String> {
    let settings_path = get_settings_path(app_handle);
    let content = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    // 先寫到旁邊的暫存檔再換過去：寫到一半中斷時，不會連資料庫的位置都忘了
    let tmp = settings_path.with_extension("json.tmp");
    fs::write(&tmp, content)
        .and_then(|_| fs::rename(&tmp, &settings_path))
        .map_err(|e| {
            let _ = fs::remove_file(&tmp);
            e.to_string()
        })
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
const WRONG_PASSWORD: &str = theranotes_lib::upgrade::WRONG_PASSWORD;
/// 還原碼不正確時回傳給前端的代碼。
const RECOVERY_CODE_INCORRECT: &str = "RECOVERY_CODE_INCORRECT";

/// 資料庫需要升級，但還沒有經過使用者確認。
const UPGRADE_CONFIRMATION_REQUIRED: &str = "UPGRADE_CONFIRMATION_REQUIRED";
/// 找不到資料庫檔案。
const DB_FILE_NOT_FOUND: &str = "DB_FILE_NOT_FOUND";
/// 還沒登入，或連線已因還原、改用其他資料庫而關閉
const NOT_SIGNED_IN: &str = "NOT_SIGNED_IN";
/// 所選資料夾無法使用：建立不了，或那個位置是一個檔案
const FOLDER_UNUSABLE: &str = "FOLDER_UNUSABLE";
/// 其他無法開啟資料庫的原因，說明在 detail。
const UNLOCK_FAILED: &str = "UNLOCK_FAILED";

/// 無法解鎖資料庫。畫面上的文字由前端依代碼與語言顯示。
#[derive(Debug, Serialize)]
struct UnlockFailure {
    code: &'static str,
    /// 升級沒有完成時，升級前的資料保留在哪裡（原本的 .db 或升級前的備份）
    kept: Option<String>,
    /// 系統回報的原因
    detail: Option<String>,
}

impl UnlockFailure {
    fn new(code: &'static str) -> Self {
        Self {
            code,
            kept: None,
            detail: None,
        }
    }

    fn other(error: impl std::fmt::Display) -> Self {
        Self {
            detail: Some(error.to_string()),
            ..Self::new(UNLOCK_FAILED)
        }
    }
}

impl From<theranotes_lib::upgrade::UpgradeFailure> for UnlockFailure {
    fn from(failure: theranotes_lib::upgrade::UpgradeFailure) -> Self {
        Self {
            code: failure.code(),
            kept: failure
                .kept()
                .map(|path| path.to_string_lossy().to_string()),
            detail: failure.detail(),
        }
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
    /// 檔案在，但裡面沒有資料庫（例如同步沒有完成），無法登入
    empty: bool,
    /// 檔案內是否有還原資料，也就是能不能用還原碼重設密碼
    recovery_available: bool,
    /// 檔案不在時，預設的資料夾裡若另有資料庫就告訴使用者。1.x 在所選的資料夾不見之後
    /// 會不加說明地改用那裡，所以有些人的資料其實在那裡。
    fallback: Option<FallbackDatabase>,
}

#[derive(Serialize)]
struct FallbackDatabase {
    path: String,
    /// 最後修改時間（本地時間，`YYYY-MM-DDTHH:MM:SS`）
    modified: Option<String>,
}

fn fallback_database(app_handle: &AppHandle, current: &Path) -> Option<FallbackDatabase> {
    let path = dbfile::locate(&app_handle.path().app_data_dir().ok()?);
    if path == current || !path.exists() || is_empty_database(&path) {
        return None;
    }
    let modified = fs::metadata(&path).and_then(|m| m.modified()).ok();
    Some(FallbackDatabase {
        path: path.to_string_lossy().to_string(),
        modified: modified.map(|time| {
            DateTime::<Local>::from(time)
                .format("%Y-%m-%dT%H:%M:%S")
                .to_string()
        }),
    })
}

/// 還沒登入而檔案不在時，重新判斷資料庫的位置。啟動時硬碟還沒接上的話，那時分辨不出
/// 裡面是 `.tndb` 還是舊版的 `.db`。
fn refresh_database_path(app_handle: &AppHandle) -> PathBuf {
    let state = app_handle.state::<DbPath>();
    let path = state.0.lock().unwrap().clone();
    if path.exists() {
        return path;
    }
    let connection = app_handle.state::<DbConnection>();
    let connection = connection.0.lock().unwrap();
    let saved = saved_database_path(app_handle);
    if connection.is_some() || !saved.exists() {
        return path;
    }
    *state.0.lock().unwrap() = saved.clone();
    saved
}

/// 檔案裡沒有資料庫。讀不到時當作有內容，由開啟資料庫的步驟回報原因。
fn is_empty_database(path: &Path) -> bool {
    dbfile::is_empty_database(path).unwrap_or(false)
}

/// 目前設定的資料庫位置。不需要登入，也不會開啟資料庫。
#[tauri::command(async)]
fn database_location(app_handle: AppHandle) -> DatabaseLocation {
    let path = refresh_database_path(&app_handle);
    let exists = path.exists();
    let empty = exists && is_empty_database(&path);
    let recovery_available = !empty
        && dbfile::has_tndb_extension(&path)
        && recovery::read_header_file(&path)
            .is_ok_and(|(header, _)| header.slots.iter().any(Option::is_some));
    DatabaseLocation {
        exists,
        empty,
        fallback: if exists {
            None
        } else {
            fallback_database(&app_handle, &path)
        },
        path: path.to_string_lossy().to_string(),
        recovery_available,
    }
}

/// 以密碼開啟（或建立）資料庫，需要時升級到最新的結構。
///
/// 升級大的資料庫需要一段時間，所以不在主執行緒上執行，畫面才能顯示進行中。
#[tauri::command(async)]
fn unlock_database(
    password: String,
    app_handle: AppHandle,
    db_path: State<DbPath>,
    db_conn: State<DbConnection>,
    create_if_not_exists: Option<bool>,
    confirm_upgrade: Option<bool>,
) -> Result<(), UnlockFailure> {
    // 升級既有資料庫前需要使用者確認（升級後無法再以舊版開啟）。尚未確認時回傳
    // UPGRADE_CONFIRMATION_REQUIRED，由介面詢問後帶 confirm_upgrade 再呼叫一次。
    let upgrade_confirmed = confirm_upgrade.unwrap_or(false);
    // 開啟與升級的期間不能同時還原、搬移或再登入一次
    let _work = begin_whole_file_work();
    // 密碼用畢後從記憶體清除
    let password = Zeroizing::new(password);
    let mut current_path = db_path.0.lock().unwrap().clone();
    let should_create = create_if_not_exists.unwrap_or(false);

    // 檔案在但沒有內容：SQLite 會當成新的資料庫，任何密碼都能開啟。使用者沒有要建立新的
    // 資料庫時不能開啟，否則看起來像是資料全部不見了
    let settle_empty = |path: &Path| {
        if !path.exists() || !is_empty_database(path) {
            return Ok(());
        }
        if !should_create {
            return Err(UnlockFailure::new(dbfile::DATABASE_EMPTY));
        }
        dbfile::discard_empty_database(path)
            .map(|_| ())
            .map_err(UnlockFailure::other)
    };
    settle_empty(&current_path)?;

    // v1.6.x 的 .db：先升級成 .tndb（原檔保留不動），之後都使用 .tndb
    if !dbfile::has_tndb_extension(&current_path) {
        if current_path.exists() {
            let original = current_path.clone();
            let already_converted = original.with_extension("tndb").exists();
            if !already_converted && !upgrade_confirmed {
                // 先確認密碼正確，才詢問是否升級
                dbfile::check_legacy_password(&original, &password).map_err(|e| match e {
                    dbfile::UpgradeError::WrongPasswordOrCorrupt => {
                        UnlockFailure::new(WRONG_PASSWORD)
                    }
                    other => UnlockFailure::other(other),
                })?;
                return Err(UnlockFailure::new(UPGRADE_CONFIRMATION_REQUIRED));
            }
            current_path = theranotes_lib::upgrade::upgrade_legacy(&original, &password, None)?;
            println!("已將舊版資料庫升級為: {}", current_path.display());
        } else {
            current_path = current_path.with_extension("tndb");
        }
        // .db 旁邊可能已有同名的 .tndb
        settle_empty(&current_path)?;
        *db_path.0.lock().unwrap() = current_path.clone();
    }

    // 檢查資料庫檔案是否存在
    let db_exists = current_path.exists();

    // 如果檔案不存在且不允許創建,返回錯誤
    if !db_exists && !should_create {
        return Err(UnlockFailure::new(DB_FILE_NOT_FOUND));
    }

    let conn = dbfile::open_file(&current_path).map_err(UnlockFailure::other)?;
    conn.pragma_update(None, "key", password.as_str())
        .map_err(UnlockFailure::other)?;
    if !db_exists {
        // 新資料庫：漸進式回收必須在建立第一張資料表之前設定
        theranotes_lib::tndb::maintenance::prepare_new_database(&conn)
            .map_err(UnlockFailure::other)?;
    }

    // 如果是新創建的資料庫,需要驗證密碼是否設定成功
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))
        .map_err(|e| {
            if e.to_string().contains("unauthorized")
                || e.to_string().contains("file is not a database")
            {
                if db_exists {
                    UnlockFailure::new(WRONG_PASSWORD)
                } else {
                    UnlockFailure::other("密碼設定失敗")
                }
            } else {
                UnlockFailure::other(e)
            }
        })?;

    // 上次建立到一半就中斷的資料庫：SQLite 剛才已退回，裡面沒有任何內容
    if db_exists && !should_create && dbfile::has_no_content(&conn).map_err(UnlockFailure::other)? {
        return Err(UnlockFailure::new(dbfile::DATABASE_EMPTY));
    }

    if db_exists && !upgrade_confirmed {
        let pending =
            theranotes_lib::upgrade::pending_upgrade(&conn).map_err(UnlockFailure::other)?;
        if pending.is_some() {
            return Err(UnlockFailure::new(UPGRADE_CONFIRMATION_REQUIRED));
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
    // 升級前先留一份備份。任何一步失敗都整體退回，資料庫維持升級前的樣子。
    // （剛由 .db 升級的檔案已經是最新的結構，原本的 .db 就是備份。）
    let backup = theranotes_lib::upgrade::migrate_with_backup(
        &conn,
        &current_path,
        Some(&|| upgrade_backup_folders(&app_handle, &current_path)),
        None,
    )
    .map_err(|failure| {
        if db_exists {
            failure.into()
        } else {
            // 建立新資料庫，沒有要升級的資料
            UnlockFailure::other(failure.detail().unwrap_or_else(|| failure.to_string()))
        }
    })?;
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

    let database = Database {
        id: read_database_id(&current_path),
        path: current_path.clone(),
    };
    // 舊版放在資料庫旁邊的設定檔。移不過去時舊的檔案都還在，下次登入再試
    if let Err(e) = theranotes_lib::legacy_settings::settle(
        &device_settings(&app_handle),
        &conn,
        &database,
        &get_settings_path(&app_handle).with_file_name("field_visibility.json"),
    ) {
        eprintln!("移轉舊的設定檔失敗: {}", e);
    }
    // 在這台電腦啟用了自動備份：資料庫裡也要有紀錄（舊版啟用的還沒有，還原舊備份後也會不見）
    match device_settings(&app_handle).backup(&database) {
        Ok(settings) => {
            if let Some(schedule) = settings.schedule() {
                note_backup_schedule(&conn, Some(&schedule));
            }
        }
        Err(e) => eprintln!("讀取備份設定失敗: {}", e),
    }
    // 畫面重新載入後再次登入時，之前的連線還在，先補寫；換了資料庫時已沒有連線，直接清掉
    write_unwritten_drafts(&app_handle);
    app_handle
        .state::<theranotes_lib::drafts::Unwritten>()
        .clear();
    *db_conn.0.lock().unwrap() = Some(conn);
    println!("資料庫連線已存入全域狀態。");
    remember_database_file(&app_handle, &current_path);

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
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;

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
            created_at, recurr_interval_weeks, recurr_anchor_date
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
                recurr_interval_weeks: row.get(44)?,
                recurr_anchor_date: row.get(45)?,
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
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;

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
            created_at, recurr_interval_weeks, recurr_anchor_date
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
                recurr_interval_weeks: row.get(44)?,
                recurr_anchor_date: row.get(45)?,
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

/// 只有每週與隔週兩種，其他值當成每週
fn interval_weeks(weeks: i64) -> i64 {
    if weeks == 2 {
        2
    } else {
        1
    }
}

fn every_week() -> i64 {
    1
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
    recurr_interval_weeks: Option<i64>,
    recurr_anchor_date: Option<String>,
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
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;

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
            case_tags, remarks, attachment_1, attachment_2, attachment_3,
            recurr_interval_weeks, recurr_anchor_date
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30, ?31, ?32, ?33, ?34, ?35, ?36, ?37, ?38, ?39, ?40, ?41, ?42, ?43, ?44)",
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
            case_tags, remarks, attachment_1, attachment_2, attachment_3,
            interval_weeks(recurr_interval_weeks.unwrap_or(1)), recurr_anchor_date
        ],
    ).map_err(|e| e.to_string())?;

    println!("成功新增個案");
    // 回傳新個案的編號，前端接著把附件掛到這個個案
    Ok(conn.last_insert_rowid())
}

// 可能要逐一比對並刪除舊版的附件，不在主執行緒上執行
#[tauri::command(async)]
fn delete_case(
    id: i64,
    app_handle: AppHandle,
    db_conn: State<DbConnection>,
    unwritten: State<theranotes_lib::drafts::Unwritten>,
) -> Result<(), String> {
    let db_dir = current_db_dir(&app_handle)?;
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;

    // 附件先刪：舊版留在磁碟上的檔案刪不掉時就停在這裡，個案的其他資料都還在
    theranotes_lib::attachments::delete_for_case(conn, &db_dir, id).map_err(attachment_error)?;

    // 行事曆上這位個案的調整
    theranotes_lib::calendar::forget_case(conn, id).map_err(|e| e.code())?;

    // 先刪除這個個案與其紀錄留下的草稿（要在刪除紀錄之前）
    theranotes_lib::drafts::discard_for_case(conn, id).map_err(|e| e.to_string())?;
    unwritten.forget_case(id);
    theranotes_lib::today::forget_case(conn, id).map_err(|e| e.to_string())?;
    theranotes_lib::sidebar::forget_case(conn, id).map_err(|e| e.code())?;
    theranotes_lib::case_fields::forget_case(conn, id).map_err(|e| e.to_string())?;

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
        return Err("CASE_NOT_FOUND".to_string());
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
    session_tags: Option<String>,
    db_conn: State<DbConnection>,
) -> Result<i64, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;

    conn.execute(
        "INSERT INTO sessions (case_id, session_date, session_time, title, notes, psychologist_notes,
                               session_tags)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        rusqlite::params![
            case_id,
            session_date,
            session_time,
            title,
            notes,
            psychologist_notes,
            session_tags
        ],
    ).map_err(|e| e.to_string())?;

    println!("成功新增諮商紀錄，個案 ID: {}", case_id);
    Ok(conn.last_insert_rowid())
}

#[tauri::command]
fn list_sessions(case_id: i64, db_conn: State<DbConnection>) -> Result<Vec<Session>, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;

    let mut stmt = conn.prepare(
        "SELECT id, case_id, session_date, session_time, title, notes, psychologist_notes, session_tags, created_at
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
                session_tags: row.get(7)?,
                created_at: row.get(8)?,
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
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;

    let session = conn.query_row(
        "SELECT id, case_id, session_date, session_time, title, notes, psychologist_notes, session_tags, created_at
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
                session_tags: row.get(7)?,
                created_at: row.get(8)?,
            })
        }
    ).map_err(|e| e.to_string())?;

    Ok(session)
}

#[tauri::command]
fn update_session(session_data: Session, db_conn: State<DbConnection>) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;

    conn.execute(
        "UPDATE sessions SET session_date = ?1, session_time = ?2, title = ?3, notes = ?4, psychologist_notes = ?5,
                             session_tags = ?6
         WHERE id = ?7",
        rusqlite::params![
            session_data.session_date,
            session_data.session_time,
            session_data.title,
            session_data.notes,
            session_data.psychologist_notes,
            session_data.session_tags,
            session_data.id
        ],
    ).map_err(|e| e.to_string())?;

    println!("成功更新諮商紀錄 ID: {}", session_data.id);
    Ok(())
}

#[tauri::command]
fn delete_session(
    id: i64,
    db_conn: State<DbConnection>,
    unwritten: State<theranotes_lib::drafts::Unwritten>,
) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;

    theranotes_lib::drafts::discard_for_session(conn, id).map_err(|e| e.to_string())?;
    unwritten.forget_session(id);
    theranotes_lib::attachments::detach_session(conn, id).map_err(|e| e.to_string())?;

    let rows_affected = conn
        .execute("DELETE FROM sessions WHERE id = ?1", rusqlite::params![id])
        .map_err(|e| e.to_string())?;

    if rows_affected == 0 {
        return Err("RECORD_NOT_FOUND".to_string());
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
    unwritten: State<theranotes_lib::drafts::Unwritten>,
) -> Result<Option<String>, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    let target = theranotes_lib::drafts::Target::new(&kind, case_id, session_id);
    if let Some(content) = unwritten.latest(target) {
        return Ok(Some(content));
    }
    theranotes_lib::drafts::load(conn, target).map_err(|e| e.to_string())
}

/// 每次輸入都呼叫，只放進記憶體；真正寫入由 save_draft 進行
#[tauri::command]
fn keep_draft(
    kind: String,
    case_id: Option<i64>,
    session_id: Option<i64>,
    content: String,
    unwritten: State<theranotes_lib::drafts::Unwritten>,
) -> Result<(), String> {
    let target = theranotes_lib::drafts::Target::new(&kind, case_id, session_id);
    unwritten.keep(target, content).map_err(|e| e.to_string())
}

#[tauri::command]
fn save_draft(
    kind: String,
    case_id: Option<i64>,
    session_id: Option<i64>,
    content: String,
    db_conn: State<DbConnection>,
    unwritten: State<theranotes_lib::drafts::Unwritten>,
) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    let target = theranotes_lib::drafts::Target::new(&kind, case_id, session_id);
    theranotes_lib::drafts::save(conn, target, &content).map_err(|e| e.to_string())?;
    unwritten.written(target, &content);
    Ok(())
}

#[tauri::command]
fn discard_draft(
    kind: String,
    case_id: Option<i64>,
    session_id: Option<i64>,
    db_conn: State<DbConnection>,
    unwritten: State<theranotes_lib::drafts::Unwritten>,
) -> Result<(), String> {
    let target = theranotes_lib::drafts::Target::new(&kind, case_id, session_id);
    unwritten.forget(target);
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::drafts::discard(conn, target).map_err(|e| e.to_string())
}

/// 程式結束前，把還沒寫入的草稿寫進資料庫
fn write_unwritten_drafts(app_handle: &AppHandle) {
    let unwritten = app_handle.state::<theranotes_lib::drafts::Unwritten>();
    // 正常關閉視窗時草稿都已寫入。這時不等資料庫的鎖，備份進行中選擇略過才會馬上結束
    if unwritten.is_empty() {
        return;
    }
    let db_conn = app_handle.state::<DbConnection>();
    let conn_lock = db_conn.0.lock().unwrap_or_else(|error| error.into_inner());
    let Some(conn) = conn_lock.as_ref() else {
        return;
    };
    let failed = unwritten.write_all(conn);
    if failed > 0 {
        eprintln!("結束時有 {} 份草稿寫不進去", failed);
    }
}

/// 把舊版留在 localStorage 的草稿（鍵名與內容）移進資料庫，回傳移入的份數。
/// 成功後前端才會清除 localStorage 裡的草稿。
#[tauri::command]
fn import_legacy_drafts(
    entries: Vec<(String, String)>,
    db_conn: State<DbConnection>,
) -> Result<usize, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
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
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::today::load(conn, &from, &to, &today).map_err(|e| e.to_string())
}

/// 搜尋所有個案的諮商紀錄。紀錄多時要讀一會兒，在背景執行緒做，輸入時畫面不會停住
#[tauri::command(async)]
fn search_records(
    query: String,
    when: Option<theranotes_lib::search::When>,
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::search::Found, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::search::records(conn, &query, when.as_ref()).map_err(|e| e.to_string())
}

/// 所有紀錄用過的標籤，一筆紀錄一個字串；新增標籤時用來建議
#[tauri::command(async)]
fn list_record_tags(db_conn: State<DbConnection>) -> Result<Vec<String>, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::search::record_tags(conn).map_err(|e| e.to_string())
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
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::today::dismiss(conn, case_id, &session_date, hidden_until.as_deref())
        .map_err(|e| e.to_string())
}

/// 復原隱藏待補紀錄
#[tauri::command]
fn restore_pending_record(
    case_id: i64,
    session_date: String,
    db_conn: State<DbConnection>,
) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::today::restore(conn, case_id, &session_date).map_err(|e| e.to_string())
}

/// 待補紀錄的範圍與每次晤談預設的長度
#[tauri::command]
fn get_schedule_preferences(
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::preferences::SchedulePreferences, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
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
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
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
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    Ok(theranotes_lib::preferences::load_general(conn))
}

/// 儲存後回傳實際存入的值（超出範圍的會收回範圍內）
#[tauri::command]
fn save_general_preferences(
    preferences: theranotes_lib::preferences::GeneralPreferences,
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::preferences::GeneralPreferences, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::preferences::save_general(conn, preferences).map_err(|e| e.to_string())
}

/// 設定頁「側欄」：區塊的順序與顯示、最近開啟筆數、名稱顯示方式、數字
#[tauri::command]
fn get_sidebar_preferences(
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::preferences::SidebarPreferences, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    Ok(theranotes_lib::preferences::load_sidebar(conn))
}

/// 儲存後回傳實際存入的值（認不得的區塊會拿掉）
#[tauri::command]
fn save_sidebar_preferences(
    preferences: theranotes_lib::preferences::SidebarPreferences,
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::preferences::SidebarPreferences, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::preferences::save_sidebar(conn, preferences).map_err(|e| e.to_string())
}

/// 設定頁「外觀與語言」：日期格式
#[tauri::command]
fn get_format_preferences(
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::preferences::FormatPreferences, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    Ok(theranotes_lib::preferences::load_format(conn))
}

#[tauri::command]
fn save_format_preferences(
    preferences: theranotes_lib::preferences::FormatPreferences,
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::preferences::FormatPreferences, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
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
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::sidebar::load(conn).map_err(|e| e.code())
}

#[tauri::command]
fn set_case_pinned(case_id: i64, pinned: bool, db_conn: State<DbConnection>) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::sidebar::set_pinned(conn, case_id, pinned).map_err(|e| e.code())
}

/// 新增群組並回傳編號
#[tauri::command]
fn create_case_group(name: String, db_conn: State<DbConnection>) -> Result<i64, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::sidebar::create_group(conn, &name).map_err(|e| e.code())
}

#[tauri::command]
fn rename_case_group(
    group_id: i64,
    name: String,
    db_conn: State<DbConnection>,
) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::sidebar::rename_group(conn, group_id, &name).map_err(|e| e.code())
}

/// 刪除群組；群組裡的個案不受影響
#[tauri::command]
fn delete_case_group(group_id: i64, db_conn: State<DbConnection>) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::sidebar::delete_group(conn, group_id).map_err(|e| e.code())
}

#[tauri::command]
fn set_case_group_collapsed(
    group_id: i64,
    collapsed: bool,
    db_conn: State<DbConnection>,
) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::sidebar::set_group_collapsed(conn, group_id, collapsed).map_err(|e| e.code())
}

#[tauri::command]
fn reorder_case_groups(group_ids: Vec<i64>, db_conn: State<DbConnection>) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::sidebar::reorder_groups(conn, &group_ids).map_err(|e| e.code())
}

/// 這位個案是否釘選、屬於哪些群組
#[tauri::command]
fn case_placement(
    case_id: i64,
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::sidebar::CasePlacement, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::sidebar::placement_of(conn, case_id).map_err(|e| e.code())
}

/// 這位個案目前的釘選與群組位置，變更前先記下來供復原
#[tauri::command]
fn case_sidebar_spot(
    case_id: i64,
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::sidebar::CaseSpot, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::sidebar::spot_of(conn, case_id).map_err(|e| e.code())
}

/// 復原釘選與群組的變更
#[tauri::command]
fn restore_case_sidebar_spot(
    case_id: i64,
    spot: theranotes_lib::sidebar::CaseSpot,
    db_conn: State<DbConnection>,
) -> Result<(), String> {
    let mut conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_mut().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::sidebar::restore_spot(conn, case_id, &spot).map_err(|e| e.code())
}

/// 側欄拖曳個案後的新內容與順序，回傳原本的內容供復原
#[tauri::command]
fn arrange_sidebar_blocks(
    blocks: Vec<theranotes_lib::sidebar::BlockCases>,
    db_conn: State<DbConnection>,
) -> Result<Vec<theranotes_lib::sidebar::BlockCases>, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::sidebar::arrange_blocks(conn, &blocks).map_err(|e| e.code())
}

#[tauri::command]
fn set_case_groups(
    case_id: i64,
    group_ids: Vec<i64>,
    db_conn: State<DbConnection>,
) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::sidebar::set_case_groups(conn, case_id, &group_ids).map_err(|e| e.code())
}

#[tauri::command]
fn record_recent_case(case_id: i64, db_conn: State<DbConnection>) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::sidebar::record_recent(conn, case_id).map_err(|e| e.code())
}

#[tauri::command]
fn clear_recent_cases(db_conn: State<DbConnection>) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::sidebar::clear_recent(conn).map_err(|e| e.code())
}

// --- 直接修改個案狀態 ---

/// 改變個案的狀態。`today` 是使用者當地的日期，改成結案而結案日期空白時填入。
#[tauri::command]
fn change_case_status(
    case_id: i64,
    status: String,
    today: String,
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::case_status::StatusChange, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::case_status::change(conn, case_id, &status, &today).map_err(|e| e.code())
}

#[tauri::command]
fn restore_case_status(
    case_id: i64,
    value: theranotes_lib::case_status::CaseStatus,
    db_conn: State<DbConnection>,
) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::case_status::restore(conn, case_id, &value).map_err(|e| e.code())
}

// --- 點選個案資料直接修改、調整欄位 ---

/// 只寫入指定的欄位，回傳這些欄位修改前的內容（復原時再傳回來）
#[tauri::command]
fn update_case_fields(
    case_id: i64,
    changes: theranotes_lib::case_edit::Fields,
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::case_edit::Fields, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::case_edit::save(conn, case_id, &changes).map_err(|e| e.code())
}

/// 這位個案與預設不同的欄位選擇
#[tauri::command]
fn list_case_field_choices(
    case_id: i64,
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::case_fields::Choices, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::case_fields::list(conn, case_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn save_case_field_choices(
    case_id: i64,
    choices: theranotes_lib::case_fields::Choices,
    db_conn: State<DbConnection>,
) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    if theranotes_lib::case_fields::save(conn, case_id, &choices).map_err(|e| e.to_string())? {
        Ok(())
    } else {
        Err(theranotes_lib::case_fields::CASE_NOT_FOUND.to_string())
    }
}

// --- 紀錄範本 ---

#[tauri::command]
fn list_record_templates(
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::templates::RecordTemplates, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::templates::list(conn).map_err(|e| e.code())
}

#[tauri::command]
fn add_record_template(
    template: theranotes_lib::templates::TemplateInput,
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::templates::RecordTemplate, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::templates::add(conn, &template).map_err(|e| e.code())
}

#[tauri::command]
fn update_record_template(
    id: i64,
    template: theranotes_lib::templates::TemplateInput,
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::templates::RecordTemplate, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::templates::update(conn, id, &template).map_err(|e| e.code())
}

#[tauri::command]
fn delete_record_template(
    id: i64,
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::templates::DeletedTemplate, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::templates::delete(conn, id).map_err(|e| e.code())
}

#[tauri::command]
fn restore_record_template(
    deleted: theranotes_lib::templates::DeletedTemplate,
    db_conn: State<DbConnection>,
) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::templates::restore(conn, &deleted).map_err(|e| e.code())
}

/// 設定新增紀錄時使用的範本；沒有給編號就是從空白開始
#[tauri::command]
fn set_default_record_template(
    id: Option<i64>,
    db_conn: State<DbConnection>,
) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::templates::set_default(conn, id).map_err(|e| e.code())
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
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;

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
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;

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
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;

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
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;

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
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;

    let rows_affected = conn
        .execute(
            "DELETE FROM appointments WHERE id = ?1",
            rusqlite::params![id],
        )
        .map_err(|e| e.to_string())?;

    if rows_affected == 0 {
        return Err("APPOINTMENT_NOT_FOUND".to_string());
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
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::calendar::replace_week(conn, case_id, &from, &to, &rows).map_err(|e| e.code())
}

#[tauri::command]
fn list_events(
    from: String,
    to: String,
    db_conn: State<DbConnection>,
) -> Result<Vec<theranotes_lib::calendar::CalendarEvent>, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::calendar::list_events(conn, &from, &to).map_err(|e| e.code())
}

#[tauri::command]
fn add_event(
    event: theranotes_lib::calendar::EventInput,
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::calendar::CalendarEvent, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::calendar::add_event(conn, &event).map_err(|e| e.code())
}

#[tauri::command]
fn update_event(
    id: i64,
    event: theranotes_lib::calendar::EventInput,
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::calendar::CalendarEvent, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::calendar::update_event(conn, id, &event).map_err(|e| e.code())
}

#[tauri::command]
fn delete_event(
    id: i64,
    db_conn: State<DbConnection>,
) -> Result<theranotes_lib::calendar::CalendarEvent, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    theranotes_lib::calendar::delete_event(conn, id).map_err(|e| e.code())
}

// --- 匯出諮商紀錄 ---

/// 把選擇的紀錄寫成 Word、PDF 或純文字檔，回傳匯出的筆數。
/// 排版與寫檔時不佔用資料庫，其他操作照常進行。
#[tauri::command]
async fn export_sessions(request: export::Request, app_handle: AppHandle) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let failed = |error: export::ExportError| {
            eprintln!("匯出紀錄失敗：{error}");
            error.code()
        };
        let content = with_connection(&app_handle, |conn| {
            let settings = serde_json::to_value(load_field_visibility_settings(conn))
                .map_err(|e| e.to_string())?;
            let shown_fields = settings.as_object().cloned().unwrap_or_default();
            let dates = theranotes_lib::preferences::load_format(conn).date_format;
            let now = Local::now().naive_local();
            export::collect(conn, &request, &shown_fields, dates, now).map_err(failed)
        })?;
        export::write(&content, request.format, Path::new(&request.output_path)).map_err(failed)?;
        Ok(content.sessions.len())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn get_session_count(case_id: i64, db_conn: State<DbConnection>) -> Result<i64, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;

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
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;

    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))
        .map_err(|e| e.to_string())?;

    Ok(count)
}

#[tauri::command]
fn get_case_count(db_conn: State<DbConnection>) -> Result<i64, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;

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

/// 資料庫檔案的位置。記得檔名時，即使檔案暫時不在（例如外接硬碟沒接）也回傳那個路徑，
/// 由登入前的畫面說明，不可悄悄改用另一個資料庫。
fn saved_database_path(app_handle: &AppHandle) -> PathBuf {
    let settings = load_settings(app_handle);
    dbfile::saved_path(
        settings.custom_db_dir.as_deref(),
        settings.custom_db_file.as_deref(),
        &app_handle.path().app_data_dir().unwrap(),
    )
}

/// 記下自訂位置裡實際使用的檔名：1.x 的設定沒有記，`.db` 升級或還原後副檔名也會變。
/// 沒有記對的話，`.tndb` 暫時不在時會改用旁邊的舊檔案。存不進去不影響使用，下次登入再記。
fn remember_database_file(app_handle: &AppHandle, path: &Path) {
    let mut settings = load_settings(app_handle);
    let name = file_name_of(path);
    let in_custom_dir = settings
        .custom_db_dir
        .as_deref()
        .is_some_and(|dir| path.parent() == Some(Path::new(dir)));
    if !in_custom_dir || settings.custom_db_file == name {
        return;
    }
    settings.custom_db_file = name;
    if let Err(e) = save_settings(app_handle, &settings) {
        eprintln!("記錄資料庫檔名失敗: {}", e);
    }
}

/// 目前資料庫的識別碼。登入與還原時由 [`read_database_id`] 讀一次，之後都用記下來的：
/// macOS 與 Linux 上，使用中另外開啟再關閉同一個檔案會解除 SQLite 的鎖；而且外接硬碟被拔除時
/// 仍要知道是哪一個資料庫，備份失敗才能記在正確的地方。
fn current_database_id(app_handle: &AppHandle) -> Option<String> {
    let path = app_handle.state::<DbPath>().0.lock().unwrap().clone();
    let known = DATABASE_ID
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .filter(|(known, _)| *known == path);
    match known {
        Some((_, id)) => Some(id),
        None => read_database_id(&path),
    }
}

/// 資料庫的路徑與識別碼
static DATABASE_ID: Mutex<Option<(PathBuf, String)>> = Mutex::new(None);

/// 由檔案讀出識別碼並記下來。只在沒有進行中的讀寫時呼叫。
fn read_database_id(path: &Path) -> Option<String> {
    let id = dbfile::database_id(path);
    *DATABASE_ID.lock().unwrap_or_else(|e| e.into_inner()) =
        id.clone().map(|id| (path.to_path_buf(), id));
    id
}

/// 目前的資料庫
fn current_database(app_handle: &AppHandle) -> Database {
    let path = app_handle.state::<DbPath>().0.lock().unwrap().clone();
    let device = device_settings(app_handle);
    Database {
        id: current_database_id(app_handle).or_else(|| device.known_id(&path)),
        path,
    }
}

fn device_settings(app_handle: &AppHandle) -> DeviceSettings {
    DeviceSettings::new(app_handle.path().app_config_dir().unwrap())
}

/// 目前資料庫的備份設定與紀錄
fn load_backup_settings(app_handle: &AppHandle) -> std::io::Result<BackupSettings> {
    device_settings(app_handle).backup(&current_database(app_handle))
}

fn update_backup_settings(app_handle: &AppHandle, change: impl FnOnce(&mut BackupSettings)) {
    let database = current_database(app_handle);
    if let Err(e) = device_settings(app_handle).update_backup(&database, change) {
        eprintln!("記錄備份結果失敗: {}", e);
    }
}

/// 預設的備份位置，平常看不到，還原時檔案視窗會直接開在這裡。
///
/// 不放在程式資料夾（AppData）：安裝版解除安裝時可以選擇刪除那裡的資料，Microsoft Store 版
/// 解除安裝時則一定會刪除，備份不能跟著不見。
fn default_backup_root(app_handle: &AppHandle) -> PathBuf {
    if cfg!(windows) {
        let home = app_handle.path().home_dir().unwrap();
        home.join(".theranotes").join("backups")
    } else {
        // macOS 的「資源庫」平常也看不到；移除程式時不會動到這裡
        let data = app_handle.path().data_dir().unwrap();
        data.join("TheraNotes Backups")
    }
}

/// 目前資料庫在預設的備份位置裡的資料夾
fn default_backup_folder(app_handle: &AppHandle) -> PathBuf {
    let root = default_backup_root(app_handle);
    theranotes_lib::backups::own_folder(&root, &current_database(app_handle))
}

/// 備份檔實際所在的資料夾：所選資料夾底下的 `backups`，沒有選過時是預設的位置
fn backups_folder(app_handle: &AppHandle, chosen: Option<&Path>) -> PathBuf {
    match chosen {
        Some(folder) => folder.join(theranotes_lib::backups::SUBDIR),
        None => default_backup_folder(app_handle),
    }
}

/// 備份之前確認 [`backups_folder`] 可以使用。所選的資料夾不在時不自己建立，
/// 外接磁碟沒接時才不會備份到別處
fn prepare_backups_folder(
    app_handle: &AppHandle,
    chosen: Option<&Path>,
) -> std::io::Result<PathBuf> {
    match chosen {
        Some(folder) if !folder.is_dir() => return Err(std::io::ErrorKind::NotFound.into()),
        Some(_) => {}
        None => theranotes_lib::backups::prepare_root(&default_backup_root(app_handle))?,
    }
    Ok(backups_folder(app_handle, chosen))
}

/// 放升級前備份的資料夾：預設的備份位置，放不進去時放在資料庫旁邊
fn upgrade_backup_folders(app_handle: &AppHandle, database: &Path) -> Vec<PathBuf> {
    let root = default_backup_root(app_handle);
    let own = theranotes_lib::backups::own_folder(&root, &Database::at(database));
    let prepared =
        theranotes_lib::backups::prepare_root(&root).and_then(|()| fs::create_dir_all(&own));
    let mut folders = Vec::new();
    match prepared {
        Ok(()) => folders.push(own),
        Err(e) => eprintln!("無法建立預設的備份資料夾: {}", e),
    }
    folders.extend(database.parent().map(Path::to_path_buf));
    folders
}

fn file_name_of(path: &Path) -> Option<String> {
    path.file_name()?.to_str().map(str::to_owned)
}

// --- 新增的 Tauri Commands ---

#[tauri::command]
fn is_first_run(app_handle: AppHandle) -> Result<bool, String> {
    // 預設位置已有資料庫時（例如第一次開啟就先還原備份）不必再設定一次
    let settings_path = get_settings_path(&app_handle);
    Ok(!settings_path.exists() && !saved_database_path(&app_handle).exists())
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

/// 資料夾裡會使用的資料庫：先找與目前同名的，再找預設的檔名
fn database_in(dir: &Path, current: &Path) -> PathBuf {
    file_name_of(current)
        .map(|name| dbfile::locate_named(dir, &name))
        .filter(|path| path.exists())
        .unwrap_or_else(|| dbfile::locate(dir))
}

/// 變更資料庫位置前查看新資料夾：已經有資料庫時回傳該檔案的完整路徑。
/// 變更後會改用那個資料庫，目前的資料庫不會複製過去。
#[tauri::command]
fn database_in_folder(dir: String, db_path: State<DbPath>) -> Option<String> {
    let dir = PathBuf::from(dbfile::folder_path(&dir));
    if dir.as_os_str().is_empty() || !dir.is_dir() {
        return None;
    }
    let current = db_path.0.lock().unwrap().clone();
    let path = database_in(&dir, &current);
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
    let new_dir = dbfile::folder_path(&new_dir);
    let new_dir_buf = PathBuf::from(&new_dir);

    // 驗證是否為有效的資料夾，如果不存在則建立
    if !new_dir_buf.exists() {
        fs::create_dir_all(&new_dir_buf).map_err(|e| {
            eprintln!("無法建立資料夾 {}: {}", new_dir_buf.display(), e);
            FOLDER_UNUSABLE
        })?;
    } else if !new_dir_buf.is_dir() {
        return Err(FOLDER_UNUSABLE.to_string());
    }

    // 複製期間不能有其他指令讀寫資料庫，也不能備份
    let _work = begin_whole_file_work();
    let mut connection = db_conn.0.lock().unwrap();
    let old = current_database(&app_handle);
    let old_path = old.path.clone();

    // 目標資料夾已有資料庫（.tndb 優先，其次舊版 .db）就用它
    let mut new_db_path = database_in(&new_dir_buf, &old_path);
    let mut copied = false;
    if move_existing && old_path.exists() {
        // 介面會先說明那裡已有資料庫；走到這裡表示是剛剛才出現的，不擅自改用
        if new_db_path.exists() {
            return Err("FOLDER_HAS_DATABASE".to_string());
        }
        // 沿用原本的檔名，尚未升級的 .db 會在下次登入時升級
        new_db_path = theranotes_lib::relocate::copy_to(&old_path, &new_dir_buf).map_err(|e| {
            match e.kind() {
                std::io::ErrorKind::StorageFull => BACKUP_DISK_FULL.to_string(),
                _ => {
                    eprintln!("複製資料庫檔案失敗: {}", e);
                    "DATABASE_COPY_FAILED".to_string()
                }
            }
        })?;
        copied = true;
        println!("已複製資料庫檔案到: {}", new_db_path.display());
    }

    // 更新設定檔（儲存資料夾路徑）
    let mut settings = load_settings(&app_handle);
    settings.custom_db_dir = Some(new_dir);
    settings.custom_db_file = file_name_of(&new_db_path);
    if let Err(e) = save_settings(&app_handle, &settings) {
        if copied {
            let _ = fs::remove_file(&new_db_path);
        }
        return Err(e);
    }

    *connection = None;
    *db_path.0.lock().unwrap() = new_db_path.clone();
    let device = device_settings(&app_handle);
    let carried = if copied {
        device.moved(&old, &new_db_path)
    } else {
        device.switched(&old, &Database::at(&new_db_path))
    };
    if let Err(e) = carried {
        eprintln!("沿用備份設定失敗: {}", e);
    }
    Ok(())
}

/// 改用另一個資料庫檔案，並記住位置與檔名。進行中的備份、還原會先做完，所以不在主執行緒上執行。
#[tauri::command(async)]
fn set_existing_db_path(
    app_handle: AppHandle,
    db_file_path: String,
    db_path: State<DbPath>,
    db_conn: State<DbConnection>,
) -> Result<(), String> {
    let db_file_buf = PathBuf::from(&db_file_path);

    // 檔案不存在，或選到的是資料夾
    if !db_file_buf.is_file() {
        return Err(DB_FILE_NOT_FOUND.to_string());
    }

    // 驗證副檔名：2.0 的 .tndb，或 v1.6.x 的 .db（登入時會升級）
    let is_legacy_db = db_file_buf
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("db"));
    if !dbfile::has_tndb_extension(&db_file_buf) && !is_legacy_db {
        return Err("NOT_A_DATABASE_FILE".to_string());
    }
    if theranotes_lib::upgrade::is_staging_file(&db_file_buf) {
        return Err("UNFINISHED_UPGRADE".to_string());
    }

    // 取得檔案所在的資料夾路徑
    let parent_dir = db_file_buf.parent().ok_or(FOLDER_UNUSABLE)?;

    let _work = begin_whole_file_work();
    let mut connection = db_conn.0.lock().unwrap();
    let old = current_database(&app_handle);

    // 先存設定：存不進去時目前的資料庫照常使用
    let mut settings = load_settings(&app_handle);
    settings.custom_db_dir = Some(parent_dir.to_string_lossy().to_string());
    settings.custom_db_file = file_name_of(&db_file_buf);
    save_settings(&app_handle, &settings)?;

    // 關閉現有連線，更新全域路徑（使用完整檔案路徑）
    *connection = None;
    *db_path.0.lock().unwrap() = db_file_buf.clone();
    if let Err(e) = device_settings(&app_handle).switched(&old, &Database::at(&db_file_buf)) {
        eprintln!("沿用備份設定失敗: {}", e);
    }
    Ok(())
}

/// 從檔案總管或 Finder 開啟、介面還沒處理的資料庫檔案
#[derive(Default)]
struct OpenedFile(Mutex<Option<PathBuf>>);

/// 重新啟動時留給下一個程序的記號（見 [`file_to_open_at_start`]）
const RESTARTED_ENV: &str = "THERANOTES_RESTARTED";

/// 啟動時要開啟的檔案。變更資料庫位置後的重新啟動會帶著原本的啟動參數，
/// 這時不可再開啟一次，否則剛選好的位置又會被換掉。
fn file_to_open_at_start() -> Option<PathBuf> {
    if std::env::var_os(RESTARTED_ENV).is_some() {
        // 用過就移除，不可傳給由這裡開啟的其他程式
        std::env::remove_var(RESTARTED_ENV);
        return None;
    }
    let cwd = std::env::current_dir().unwrap_or_default();
    open_file::from_args(std::env::args_os(), &cwd)
}

/// 記下要開啟的檔案，通知介面來處理。這裡不檢查檔案，呼叫的地方不能等太久。
fn receive_file(app_handle: &AppHandle, path: PathBuf) {
    *app_handle.state::<OpenedFile>().0.lock().unwrap() = Some(path);
    let _ = app_handle.emit("database-file-opened", ());
}

fn show_main_window(app_handle: &AppHandle) {
    if let Some(window) = app_handle.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// 使用者開啟的資料庫檔案，以及能不能使用
#[derive(Serialize)]
struct OpenedDatabase {
    path: String,
    name: String,
    /// 就是目前的資料庫
    current: bool,
    /// 不能直接開啟的原因，可以開啟時是 null
    refusal: Option<&'static str>,
}

/// 取出使用者開啟的檔案，沒有時回傳 null。只檢查檔案，還沒有變更資料庫位置。
#[tauri::command(async)]
fn take_opened_file(opened: State<OpenedFile>, db_path: State<DbPath>) -> Option<OpenedDatabase> {
    let path = opened.0.lock().unwrap().take()?;
    // 網路磁碟可能很久才有回應，檢查時不可占著鎖
    let saved = db_path.0.lock().unwrap().clone();
    let current = open_file::is_same(&path, &saved);
    let refusal = if current {
        None
    } else {
        open_file::check(&path, &std::env::temp_dir()).err()
    };
    Some(OpenedDatabase {
        name: file_name_of(&path).unwrap_or_default(),
        path: path.to_string_lossy().to_string(),
        current,
        refusal: refusal.map(open_file::Refusal::code),
    })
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
    settings.custom_db_file = None;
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

/// 建一份備份，放在 [`backups_folder`]。備份期間仍可讀寫資料庫。
/// 進度以 backup-progress 事件回報（0 到 100）。
///
/// 呼叫前要先取得 [`begin_whole_file_work`]，記下結果後才放開：
/// 中途若改用另一個資料庫，結果會記到別的資料庫。
fn create_backup(app_handle: &AppHandle, chosen: Option<&Path>) -> Result<PathBuf, String> {
    let backups_dir =
        prepare_backups_folder(app_handle, chosen).map_err(|e| match (e.kind(), chosen) {
            (std::io::ErrorKind::NotFound, Some(_)) => BACKUP_FOLDER_MISSING.to_string(),
            _ => e.to_string(),
        })?;
    let current_db_path = app_handle.state::<DbPath>().0.lock().unwrap().clone();
    if !current_db_path.exists() {
        return Err(DB_FILE_NOT_FOUND.to_string());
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

/// 立即備份，回傳備份檔的位置。`backup_dir` 是 null 時放在預設的位置。檔案大時需要一段時間，所以不在主執行緒上執行。
#[tauri::command(async)]
fn backup_database(backup_dir: Option<String>, app_handle: AppHandle) -> Result<String, String> {
    let _work = begin_whole_file_work();
    let path = create_backup(&app_handle, backup_dir.as_deref().map(Path::new))?;
    // 備份已經完成，時間記不下來時不算失敗。先前自動備份失敗的說明也不再需要，
    // 問題若還在，下一次自動備份會再記錄。
    update_backup_settings(&app_handle, |settings| {
        settings.last_manual_backup_time = Some(Local::now().to_rfc3339());
        settings.last_failure = None;
        settings.add_created(path.clone());
    });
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
        return Err(DB_FILE_NOT_FOUND.to_string());
    }

    let mut dest = PathBuf::from(&dest_path);
    if dest.extension().is_none() {
        dest.set_extension("db");
    }
    if dbfile::has_tndb_extension(&dest) {
        return Err("EXPORT_EXTENSION".to_string());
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
    /// 備份來自另一個資料庫，還原後目前的資料庫會換成它的內容
    other_database: bool,
    /// 原本的資料夾不在，還原後會改放在這個位置
    new_location: Option<String>,
}

/// 還原前先看備份檔的內容。不能用來還原的檔案回傳錯誤代碼。
#[tauri::command(async)]
fn inspect_backup(
    path: String,
    app_handle: AppHandle,
    db_conn: State<DbConnection>,
) -> Result<BackupInfo, String> {
    let backup = PathBuf::from(&path);
    let current = refresh_database_path(&app_handle);
    restore::check(&backup, &current).map_err(|e| e.code().to_string())?;
    let target = restore_destination(&app_handle, &current, is_signed_in(&app_handle))
        .map_err(|e| e.code().to_string())?;
    let counts = match db_conn.0.lock().unwrap().as_ref() {
        Some(conn) => restore::counts(conn, &backup).map_err(|e| e.code().to_string())?,
        None => None,
    };
    Ok(BackupInfo {
        created_at: restore::created_at(&backup)
            .map(|time| time.format("%Y-%m-%dT%H:%M:%S").to_string()),
        cases: counts.map(|(cases, _)| cases),
        sessions: counts.map(|(_, sessions)| sessions),
        other_database: matches!(
            (dbfile::database_id(&backup), current_database_id(&app_handle)),
            (Some(backup), Some(current)) if backup != current
        ),
        new_location: (target.parent() != current.parent())
            .then(|| target.to_string_lossy().to_string()),
    })
}

fn restore_destination(
    app_handle: &AppHandle,
    current: &Path,
    signed_in: bool,
) -> Result<PathBuf, restore::RestoreError> {
    let default_dir = app_handle.path().app_data_dir().unwrap();
    restore::destination(current, signed_in, &default_dir)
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
/// 還原後一律是 `.tndb`。目前的資料會先備份；所選的備份資料夾無法使用而改放在預設的位置時，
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
    let current = refresh_database_path(&app_handle);
    restore::check(&backup, &current).map_err(RestoreFailure::before_closing)?;
    let target = restore_destination(&app_handle, &current, is_signed_in(&app_handle))
        .map_err(RestoreFailure::before_closing)?;
    let replaced = current_database(&app_handle);

    // 1. 先把備份的內容準備好，這時還沒有動到目前的資料庫
    let staged = restore::stage(&backup, &target).map_err(failed)?;

    // 2. 從這裡開始不讓其他指令讀寫資料庫，備份目前的資料
    let mut connection = db_conn.0.lock().unwrap();
    let mut safety = None;
    if current.exists() && !is_empty_database(&current) {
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
    if target.parent() != current.parent() {
        // 改放在預設的資料夾，之後都用這裡。記不下來就當作沒有還原，下次才不會找不到
        let mut settings = load_settings(&app_handle);
        settings.custom_db_dir = None;
        settings.custom_db_file = None;
        if let Err(detail) = save_settings(&app_handle, &settings) {
            let _ = fs::remove_file(&target);
            return Err(RestoreFailure {
                code: "RESTORE_FAILED",
                detail,
                signed_out: was_open,
            });
        }
    }
    remember_database_file(&app_handle, &target);
    let restored = Database {
        id: read_database_id(&target),
        path: target.clone(),
    };
    *db_path.0.lock().unwrap() = target;
    // 還原的可能是另一個資料庫，備份的選擇照舊
    if let Err(e) = device_settings(&app_handle).switched(&replaced, &restored) {
        eprintln!("沿用備份設定失敗: {}", e);
    }
    drop(connection);
    println!("資料庫還原完成");

    Ok(safety.map(|path| path.to_string_lossy().to_string()))
}

/// 還原前備份目前的資料，放在設定的備份資料夾；放不進去（例如外接硬碟沒接）時
/// 改放在預設的位置，並回傳檔案的位置。
fn backup_before_restore(
    app_handle: &AppHandle,
    current: &Path,
) -> std::io::Result<Option<PathBuf>> {
    // 讀不到設定時不擋下還原，備份改放在預設的位置
    let (settings, unread) = match load_backup_settings(app_handle) {
        Ok(settings) => (settings, false),
        Err(e) => {
            eprintln!("讀取備份設定失敗，改放在預設的位置: {}", e);
            (BackupSettings::default(), true)
        }
    };
    let chosen = settings.chosen_folder();
    let now = Local::now().naive_local();
    let create = |chosen: Option<&Path>| {
        let folder = prepare_backups_folder(app_handle, chosen)?;
        theranotes_lib::backups::create_before_restore(current, &folder, now)
    };
    match create(chosen) {
        Err(e) if chosen.is_some() => {
            eprintln!("無法備份到設定的資料夾，改放在預設的位置: {}", e);
            create(None).map(Some)
        }
        result => result.map(|path| unread.then_some(path)),
    }
}

/// 給設定頁的內容：備份的設定，以及預設位置在哪裡
#[derive(Serialize)]
struct BackupSettingsView {
    #[serde(flatten)]
    settings: BackupSettings,
    /// 沒有選過資料夾時，備份檔放在這裡
    default_folder: String,
    /// 這個資料庫啟用過自動備份，但在這台電腦還沒有決定要不要啟用（換了電腦，或重新安裝過）
    enabled_elsewhere: Option<BackupSchedule>,
}

impl BackupSettingsView {
    fn new(app_handle: &AppHandle, mut settings: BackupSettings) -> Self {
        // 介面用不到，不必每次都傳
        settings.created.clear();
        let enabled_elsewhere = settings
            .undecided()
            .then(|| {
                let connection = app_handle.state::<DbConnection>();
                let connection = connection.0.lock().unwrap();
                theranotes_lib::preferences::load_backup_schedule(connection.as_ref()?)
            })
            .flatten();
        Self {
            settings,
            default_folder: default_backup_folder(app_handle)
                .to_string_lossy()
                .to_string(),
            enabled_elsewhere,
        }
    }
}

/// 把自動備份的選擇也記在資料庫裡，換一台電腦時才能提醒。記不下來不影響這台電腦的備份
fn note_backup_schedule(conn: &Connection, schedule: Option<&BackupSchedule>) {
    if let Err(e) = theranotes_lib::preferences::save_backup_schedule(conn, schedule) {
        eprintln!("在資料庫記錄自動備份的選擇失敗: {}", e);
    }
}

#[tauri::command(async)]
fn get_backup_settings(app_handle: AppHandle) -> Result<BackupSettingsView, String> {
    let settings = load_backup_settings(&app_handle).map_err(|e| e.to_string())?;
    Ok(BackupSettingsView::new(&app_handle, settings))
}

#[tauri::command(async)]
fn save_backup_settings(
    app_handle: AppHandle,
    settings: BackupChoices,
) -> Result<BackupSettingsView, String> {
    let database = current_database(&app_handle);
    let mut applied = Ok(());
    let mut was_enabled = false;
    let saved = device_settings(&app_handle)
        .update_backup(&database, |current| {
            was_enabled = current.enabled;
            applied = current.apply(settings);
        })
        .map_err(|e| e.to_string())?;
    applied.map_err(|e| e.to_string())?;
    // 原本就沒有啟用時不改資料庫裡的：只是決定這台電腦不備份，其他電腦仍然啟用
    if saved.enabled || was_enabled {
        if let Some(conn) = app_handle
            .state::<DbConnection>()
            .0
            .lock()
            .unwrap()
            .as_ref()
        {
            note_backup_schedule(conn, saved.schedule().as_ref());
        }
    }
    Ok(BackupSettingsView::new(&app_handle, saved))
}

/// 還原時檔案視窗先打開的資料夾：目前的備份位置，那裡還沒有備份時看其他放過備份的地方。
#[tauri::command(async)]
fn restore_start_folder(app_handle: AppHandle) -> Option<String> {
    let settings = load_backup_settings(&app_handle).unwrap_or_default();
    let chosen = settings.chosen_folder();
    let database = app_handle.state::<DbPath>().0.lock().unwrap().clone();
    // 舊版沒有選過位置時，備份在資料庫旁邊
    let beside = database
        .parent()
        .map(|folder| backups_folder(&app_handle, Some(folder)));
    let own = default_backup_folder(&app_handle);
    let root = default_backup_root(&app_handle);
    [Some(backups_folder(&app_handle, chosen)), Some(own), beside]
        .into_iter()
        .flatten()
        .find(|folder| theranotes_lib::backups::has_backups(folder))
        .or_else(|| {
            [chosen.map(Path::to_path_buf), Some(root)]
                .into_iter()
                .flatten()
                .find(|folder| folder.is_dir())
        })
        .map(|folder| folder.to_string_lossy().to_string())
}

// --- 欄位可見性設定 Commands (v1.6.0) ---

#[tauri::command]
fn get_field_visibility_settings(
    db_conn: State<DbConnection>,
) -> Result<FieldVisibilitySettings, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    Ok(load_field_visibility_settings(conn))
}

#[tauri::command]
fn save_field_visibility_settings(
    db_conn: State<DbConnection>,
    settings: FieldVisibilitySettings,
) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    save_field_visibility(conn, &settings)
}

#[tauri::command]
fn reset_field_visibility_to_defaults(
    db_conn: State<DbConnection>,
) -> Result<FieldVisibilitySettings, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    let default_settings = FieldVisibilitySettings::default();
    save_field_visibility(conn, &default_settings)?;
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
    /// 使用預設位置時，舊版放在資料庫旁邊的備份。程式不會更動，由使用者決定何時刪除
    earlier: Option<EarlierBackups>,
}

#[derive(Serialize)]
struct EarlierBackups {
    folder: String,
    count: usize,
}

/// `backup_dir` 是 null 時查看預設的位置
#[tauri::command(async)]
fn backup_summary(
    backup_dir: Option<String>,
    app_handle: AppHandle,
) -> Result<BackupSummary, String> {
    let chosen = backup_dir.map(PathBuf::from);
    let summary = theranotes_lib::backups::summary(&backups_folder(&app_handle, chosen.as_deref()))
        .map_err(|e| e.to_string())?;
    let earlier = match &chosen {
        Some(_) => None,
        None => earlier_backups(&app_handle),
    };
    Ok(BackupSummary {
        count: summary.count,
        total_bytes: summary.total_bytes,
        // 預設的位置會在備份時建立
        folder_exists: chosen.is_none_or(|folder| folder.is_dir()),
        earlier,
    })
}

fn earlier_backups(app_handle: &AppHandle) -> Option<EarlierBackups> {
    let database = app_handle.state::<DbPath>().0.lock().unwrap().clone();
    let folder = backups_folder(app_handle, database.parent());
    let count = theranotes_lib::backups::summary(&folder).ok()?.count;
    (count > 0).then(|| EarlierBackups {
        folder: folder.to_string_lossy().to_string(),
        count,
    })
}

/// 執行一次自動備份並記下結果。成功後才清理，最多只留設定的份數。
/// 與 [`create_backup`] 相同，呼叫前要先取得 [`begin_whole_file_work`]。
fn run_automatic_backup(app_handle: &AppHandle, settings: &BackupSettings) -> Result<(), String> {
    let result = create_backup(app_handle, settings.chosen_folder());
    let now = Local::now().to_rfc3339();
    update_backup_settings(app_handle, |saved| match &result {
        Ok(path) => {
            saved.last_backup_time = Some(now);
            saved.last_failure = None;
            saved.add_created(path.clone());
        }
        Err(detail) => {
            saved.last_failure = Some(BackupFailure {
                at: now,
                detail: detail.clone(),
            });
        }
    });
    let created = result?;
    match remove_old_backups(app_handle, settings.keep_count, &created) {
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

/// 剛完成 `created`，清掉超過份數的舊備份。資料庫另有複本時只清理這個檔案自己建立的
fn remove_old_backups(
    app_handle: &AppHandle,
    keep: u32,
    created: &Path,
) -> std::io::Result<Vec<PathBuf>> {
    let database = current_database(app_handle);
    let device = device_settings(app_handle);
    let own = device
        .has_copy(&database)?
        .then(|| device.backup(&database).map(|settings| settings.created))
        .transpose()?;
    let backups_dir = created.parent().unwrap_or(Path::new("."));
    theranotes_lib::backups::prune(backups_dir, keep, created, own.as_deref())
}

fn is_signed_in(app_handle: &AppHandle) -> bool {
    app_handle
        .state::<DbConnection>()
        .0
        .lock()
        .unwrap()
        .is_some()
}

/// 登入後檢查是否該自動備份。有備份時回傳 true。
#[tauri::command(async)]
fn check_and_auto_backup(app_handle: AppHandle) -> Result<bool, String> {
    let _work = begin_whole_file_work();
    // 等待期間可能已改用另一個資料庫，要等它登入
    if !is_signed_in(&app_handle) {
        return Ok(false);
    }
    let settings = load_backup_settings(&app_handle).map_err(|e| e.to_string())?;
    if !settings.due_on_startup(Local::now()) {
        return Ok(false);
    }
    run_automatic_backup(&app_handle, &settings)?;
    Ok(true)
}

/// 關閉時是否要自動備份。這次沒有登入過就沒有新的內容，不必再備份一次。
#[tauri::command(async)]
fn backup_due_on_exit(app_handle: AppHandle) -> bool {
    is_signed_in(&app_handle)
        && load_backup_settings(&app_handle).is_ok_and(|settings| settings.due_on_exit())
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
    let _work = begin_whole_file_work();
    let settings = load_backup_settings(&app_handle).map_err(|e| e.to_string())?;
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
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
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
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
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
        return Err(DB_FILE_NOT_FOUND.to_string());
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
        return Err("PASSWORD_TOO_SHORT".to_string());
    }
    let current_path = db_path.0.lock().unwrap().clone();
    if !current_path.exists() {
        return Err(DB_FILE_NOT_FOUND.to_string());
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
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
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

/// 複製個案代號到剪貼簿。
#[tauri::command]
fn copy_text(text: String, app_handle: AppHandle) -> Result<(), String> {
    app_handle
        .clipboard()
        .write_text(text)
        .map_err(|e| e.to_string())
}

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
        return Err("RECOVERY_CODE_EXTENSION".to_string());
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

/// 存入附件；有指定欄位（家庭圖）時同時把參照寫進個案的該欄位，有指定紀錄時屬於那次紀錄。
/// 回傳參照。
fn store_case_attachment(
    conn: &Connection,
    case_id: i64,
    slot: Option<&str>,
    session_id: Option<i64>,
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
    if session_id.is_some() {
        attachments::assign_session(&transaction, id, session_id)?;
    }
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
    session_id: Option<i64>,
    app_handle: AppHandle,
) -> Result<String, String> {
    // 讀檔時不佔用資料庫：檔案在雲端或網路資料夾時可能很慢，其他畫面仍要能操作
    let (file_name, bytes) = tauri::async_runtime::spawn_blocking(move || {
        attachments::read_upload(Path::new(&path)).map_err(attachment_error)
    })
    .await
    .map_err(|e| e.to_string())??;
    attachment_work(app_handle, move |conn, _| {
        store_case_attachment(conn, case_id, slot.as_deref(), session_id, |conn| {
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
        store_case_attachment(conn, pasted.case_id, pasted.slot.as_deref(), None, |conn| {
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
    /// 已移入、原檔仍在磁碟上的數量（使用者已選擇保留時不計算，為 0）
    originals: usize,
    /// 是否要詢問使用者刪除原檔
    ask_to_delete: bool,
    /// 有檔案沒有移入，且這個數量還沒有告訴過使用者
    report_unmoved: bool,
    /// 舊版附件資料夾的位置
    folder: String,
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
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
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
        report_unmoved: false,
        folder: db_dir
            .join(attachments::LEGACY_DIR)
            .to_string_lossy()
            .to_string(),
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
        let keep = attachments::meta_get(conn, attachments::KEEP_LEGACY_ORIGINALS_KEY)
            .map_err(|e| e.to_string())?
            .is_some_and(|value| value == "1");
        // 計算原檔要逐一比對內容。已選擇保留的人不會再被詢問，不必每次登入都讀一遍
        if !keep {
            // 比對失敗（例如檔案正被其他程式使用）時不詢問，下次登入再說；其他結果仍要回報
            report.originals = match attachments::legacy_originals(conn, &db_dir) {
                Ok(originals) => originals.len(),
                Err(_) => {
                    eprintln!("無法比對舊版附件的原檔，下次登入時再詢問");
                    0
                }
            };
        }
        report.ask_to_delete = report.originals > 0;
        // 記不下來時寧可多說一次
        report.report_unmoved =
            attachments::note_unmoved(conn, report.missing + report.failed).unwrap_or(true);
        Ok(())
    })?;
    println!(
        "舊版附件：移入 {}，找不到 {}，未處理 {}，原檔 {}",
        report.imported, report.missing, report.failed, report.originals
    );
    Ok(report)
}

/// 刪除已移入資料庫的舊版附件原檔，回傳刪除的數量。
/// 要逐一比對檔案內容，附件多時需要一段時間，所以不在主執行緒上執行。
#[tauri::command(async)]
fn delete_legacy_attachment_originals(
    app_handle: AppHandle,
    db_conn: State<DbConnection>,
) -> Result<usize, String> {
    let db_dir = current_db_dir(&app_handle)?;
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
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
    /// 檔案還在，但沒有移入資料庫的附件數
    not_moved: usize,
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
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    let originals = attachments::legacy_originals(conn, &db_dir).map_err(|e| e.to_string())?;
    let not_moved = attachments::pending_legacy(conn)
        .map_err(|e| e.to_string())?
        .iter()
        .filter(|slot| {
            attachments::resolve_legacy_path(&db_dir, &slot.path).is_some_and(|path| path.is_file())
        })
        .count();
    Ok(LegacyAttachmentFolder {
        not_moved,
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
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    attachments::set_deletes_originals(conn, enabled).map_err(|e| e.to_string())
}

/// 使用者選擇保留舊版附件原檔：之後不再詢問，刪除附件時也不更動原檔
#[tauri::command]
fn keep_legacy_attachment_originals(db_conn: State<DbConnection>) -> Result<(), String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or(NOT_SIGNED_IN)?;
    attachments::meta_set(conn, attachments::KEEP_LEGACY_ORIGINALS_KEY, "1")
        .map_err(|e| e.to_string())
}

/// macOS 選單列的文字跟著介面語言切換；其他平台沒有選單列
#[tauri::command]
fn set_menu_language(app_handle: AppHandle, zh: bool) -> Result<(), String> {
    if cfg!(target_os = "macos") {
        let menu = app_menu::build(&app_handle, zh).map_err(|e| e.to_string())?;
        app_handle.set_menu(menu).map_err(|e| e.to_string())?;
    }
    Ok(())
}

// --- 程式主入口 (保持不變) ---
fn main() {
    // ... 內容不變 ...
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder
        .menu(|app| app_menu::build(app, true))
        .on_menu_event(app_menu::on_event)
        // 系統收回網頁的處理程序時（例如記憶體不足），視窗會一片空白，也無法從選單結束
        .on_web_content_process_terminate(|webview| {
            let _ = webview.reload();
        });
    builder
        // 必須是第一個 plugin。同時只開一個 TheraNotes：再次啟動時把檔案交給已開著的這一個
        .plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            if let Some(path) = open_file::from_args(args, Path::new(&cwd)) {
                receive_file(app, path);
            }
            show_main_window(app);
        }))
        .plugin(tauri_plugin_process::init())
        // 在 setup 之前就要有：macOS 可能很早就送來要開啟的檔案
        .manage(OpenedFile(Mutex::new(file_to_open_at_start())))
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

            let db_path = saved_database_path(app.handle());

            app.manage(DbPath(Mutex::new(db_path.clone())));
            app.manage(DbConnection(Mutex::new(None)));
            app.manage(theranotes_lib::drafts::Unwritten::default());
            app.manage(ExitBackupStarted::default());
            app.manage(RecoveryHealth(Mutex::new("unknown")));
            app.manage(CopiedRecoveryCode(Mutex::new((0, None))));
            spawn_background_reclaim(app.handle().clone());
            // 上次開啟附件時解出的暫存檔
            clear_opened_attachments(app.handle());

            Ok(())
        })
        .on_window_event(|window, event| {
            // 主視窗關閉就是結束程式，另外開啟的視窗（貢獻者宇宙）一起關閉
            if window.label() == "main" && matches!(event, tauri::WindowEvent::Destroyed) {
                for (label, other) in window.app_handle().webview_windows() {
                    if label != "main" {
                        let _ = other.destroy();
                    }
                }
            }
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
            delete_case,
            add_session,
            list_sessions,
            get_session_details,
            update_session,
            delete_session,
            load_draft,
            set_menu_language,
            keep_draft,
            save_draft,
            discard_draft,
            import_legacy_drafts,
            today_data,
            search_records,
            list_record_tags,
            dismiss_pending_record,
            restore_pending_record,
            get_schedule_preferences,
            sidebar_data,
            set_case_pinned,
            create_case_group,
            rename_case_group,
            delete_case_group,
            set_case_group_collapsed,
            reorder_case_groups,
            case_placement,
            case_sidebar_spot,
            restore_case_sidebar_spot,
            arrange_sidebar_blocks,
            change_case_status,
            restore_case_status,
            update_case_fields,
            list_case_field_choices,
            save_case_field_choices,
            list_record_templates,
            add_record_template,
            update_record_template,
            delete_record_template,
            restore_record_template,
            set_default_record_template,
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
            get_default_db_dirs,
            database_in_folder,
            set_custom_db_dir,
            set_existing_db_path,
            take_opened_file,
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
            copy_text,
            copy_recovery_code,
            recovery_code_save_dir,
            save_recovery_code_file,
            print_window,
            export_sessions,
            get_donation_prompt_shown,
            set_donation_prompt_shown,
            backup_database,
            restore_database,
            export_database_as_db,
            get_backup_settings,
            restore_start_folder,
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
            // macOS 以事件送來要開啟的檔案，Windows 與 Linux 則放在啟動參數
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Opened { urls } = &event {
                let file = urls
                    .iter()
                    .filter_map(|url| url.to_file_path().ok())
                    .find(|path| dbfile::has_tndb_extension(path));
                if let Some(path) = file {
                    receive_file(app_handle, path);
                    show_main_window(app_handle);
                }
            }
            if let tauri::RunEvent::Exit = event {
                // 若是重新啟動，接下來就會帶著同樣的啟動參數開啟新的程序
                std::env::set_var(RESTARTED_ENV, "1");
                // 不經過關閉視窗就結束時，剛輸入的草稿在這裡補寫（備份之前，備份才會包含它）
                write_unwritten_drafts(app_handle);
                // macOS 從 Dock 結束、登出或關機時不經過關閉視窗，「每次關閉時」的備份在這裡補做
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
mod empty_column_tests {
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
