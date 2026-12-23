// 行事曆：個案每週的調整與其他行程
pub mod calendar;
// 備份檔的格式、命名與依份數清理
pub mod backups;
// 自動備份的設定檔與時機判斷
pub mod backup_settings;

pub mod device_settings;

pub mod legacy_settings;
// 從備份檔還原資料庫
pub mod restore;
// 變更資料庫位置時的複製
pub mod relocate;
// 附件存入加密資料庫
pub mod attachments;
// 匯出諮商紀錄；docx 與 pdf 是兩種格式的排版
mod docx;
pub mod export;
mod pdf;
// 匯出檔的文字，與介面共用字串檔
pub mod strings;
// 表單草稿存入加密資料庫
pub mod drafts;
// 密碼與還原碼的日期紀錄、還原碼檔案的預設儲存位置
pub mod security;
// 待補紀錄範圍、晤談預設長度等跟著資料庫走的設定
pub mod preferences;
// 今日頁的資料查詢與待補紀錄的隱藏
pub mod today;
// 搜尋所有諮商紀錄
pub mod search;
// 側欄的釘選、自訂群組與最近開啟
pub mod sidebar;
// 直接修改個案狀態
pub mod case_status;
// 在個案頁點選資料直接修改
pub mod case_edit;
// 每位個案各自調整要顯示的欄位
pub mod case_fields;
// 使用者自訂的紀錄範本
pub mod templates;
// 宣告 migrations 模組供 lib 使用
pub mod migrations;
// .tndb 單一檔案資料庫格式（2.0）
pub mod tndb;
// 升級前備份與失敗回復
pub mod upgrade;
// 從檔案總管或 Finder 開啟 .tndb 檔案
pub mod open_file;

// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![greet])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
