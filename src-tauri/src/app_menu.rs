//! macOS 畫面最上方的選單列。
//!
//! 內容與 Tauri 預設的選單相同，有兩點不同：
//! - 「結束」改為關閉視窗。系統內建的結束不經過關閉視窗，剛輸入的草稿、
//!   不能中斷的工作與「每次關閉時」的備份都來不及處理。
//! - 文字跟著介面語言切換。
//!
//! 從 Dock 結束、登出與關機仍由系統直接結束程式，見 main.rs 的 `RunEvent::Exit`。

// 只有 macOS 會用到，其他平台仍編譯，改壞時才會早點發現
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use tauri::menu::{
    AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu, HELP_SUBMENU_ID, WINDOW_SUBMENU_ID,
};
use tauri::{AppHandle, Manager, Runtime};

const QUIT: &str = "quit";

pub fn build<R: Runtime>(app: &AppHandle<R>, zh: bool) -> tauri::Result<Menu<R>> {
    let name = app.package_info().name.clone();
    let text = |zh_tw: &str, en: &str| (if zh { zh_tw } else { en }).replace("{name}", &name);
    let about = AboutMetadata {
        name: Some(name.clone()),
        version: Some(app.package_info().version.to_string()),
        copyright: app.config().bundle.copyright.clone(),
        authors: app.config().bundle.publisher.clone().map(|it| vec![it]),
        ..Default::default()
    };
    let separator = || PredefinedMenuItem::separator(app);
    let close = || PredefinedMenuItem::close_window(app, Some(&text("關閉視窗", "Close Window")));

    let app_menu = Submenu::with_items(
        app,
        &name,
        true,
        &[
            &PredefinedMenuItem::about(
                app,
                Some(&text("關於 {name}", "About {name}")),
                Some(about),
            )?,
            &separator()?,
            &PredefinedMenuItem::services(app, Some(&text("服務", "Services")))?,
            &separator()?,
            &PredefinedMenuItem::hide(app, Some(&text("隱藏 {name}", "Hide {name}")))?,
            &PredefinedMenuItem::hide_others(app, Some(&text("隱藏其他", "Hide Others")))?,
            &separator()?,
            &MenuItem::with_id(
                app,
                QUIT,
                text("結束 {name}", "Quit {name}"),
                true,
                Some("CmdOrCtrl+Q"),
            )?,
        ],
    )?;
    let file = Submenu::with_items(app, text("檔案", "File"), true, &[&close()?])?;
    let edit = Submenu::with_items(
        app,
        text("編輯", "Edit"),
        true,
        &[
            &PredefinedMenuItem::undo(app, Some(&text("還原", "Undo")))?,
            &PredefinedMenuItem::redo(app, Some(&text("重做", "Redo")))?,
            &separator()?,
            &PredefinedMenuItem::cut(app, Some(&text("剪下", "Cut")))?,
            &PredefinedMenuItem::copy(app, Some(&text("拷貝", "Copy")))?,
            &PredefinedMenuItem::paste(app, Some(&text("貼上", "Paste")))?,
            &PredefinedMenuItem::select_all(app, Some(&text("全選", "Select All")))?,
        ],
    )?;
    let view = Submenu::with_items(
        app,
        text("顯示方式", "View"),
        true,
        &[&PredefinedMenuItem::fullscreen(
            app,
            Some(&text("進入全螢幕", "Enter Full Screen")),
        )?],
    )?;
    let window = Submenu::with_id_and_items(
        app,
        WINDOW_SUBMENU_ID,
        text("視窗", "Window"),
        true,
        &[
            &PredefinedMenuItem::minimize(app, Some(&text("縮到最小", "Minimize")))?,
            &PredefinedMenuItem::maximize(app, Some(&text("縮放", "Zoom")))?,
            &separator()?,
            &close()?,
        ],
    )?;
    let help =
        Submenu::with_id_and_items(app, HELP_SUBMENU_ID, text("輔助說明", "Help"), true, &[])?;
    Menu::with_items(app, &[&app_menu, &file, &edit, &view, &window, &help])
}

/// 選單的「結束」：關閉主視窗，由前端存好草稿、做完備份後才真的關閉
pub fn on_event<R: Runtime>(app: &AppHandle<R>, event: tauri::menu::MenuEvent) {
    if event.id() != QUIT {
        return;
    }
    match app.get_webview_window("main") {
        Some(window) => {
            // 縮到 Dock 時先叫回來，不能關閉的原因才看得到
            if window.is_minimized().unwrap_or(false) {
                let _ = window.unminimize();
            }
            if window.close().is_err() {
                app.exit(0);
            }
        }
        None => app.exit(0),
    }
}
