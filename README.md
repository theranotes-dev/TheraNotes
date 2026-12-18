# TheraNotes

<div align="center">

![TheraNotes Logo](static/logo.png)

**安全、本機優先的個人諮商紀錄系統**

A secure, local-first personal counseling record system

[![Version](https://img.shields.io/github/v/release/theranotes-dev/TheraNotes?label=version&color=blue)](https://github.com/theranotes-dev/TheraNotes/releases/latest)
[![License](https://img.shields.io/badge/license-GPL--3.0--or--later-green.svg)](LICENSE)
[![Tauri](https://img.shields.io/badge/Tauri-2.0-brightgreen.svg)](https://tauri.app/)
[![Svelte](https://img.shields.io/badge/Svelte-5.0-orange.svg)](https://svelte.dev/)

[官方網站](https://theranotes.net/) • [下載安裝](https://theranotes.net/TheraNotesDownload) • [贊助支持](https://portaly.cc/TheraNotes/support)

**繁體中文** | [English](README.en.md)

</div>

---

## 📖 關於 TheraNotes

TheraNotes 是一款專為心理健康從業人員設計的**個人諮商紀錄管理系統**，提供安全的本機資料儲存、自動儲存功能，以及便捷的諮商紀錄管理。

### 💡 開發初衷

> 嗨，我是開發 TheraNotes 的製作者 Ori_Lee，
> 
> 我現在是一名碩三實習中的諮商心理師。在實習過程中，我發現當案量提升時，我們的大腦已經無法隨時記得每個案主的狀況。這對助人者是認知的耗竭、對案主是損害到接受有效晤談的權益、對學習而言也是進入無效能感。
> 
> 一開始我嘗試用 Google Sheets 記錄，但雲端儲存有資安風險；改用 Excel 後，又發現不適合儲存長篇文字。因此，**TheraNotes 誕生了**——一個本機優先、注重資料安全的個案管理系統。

### 📸 畫面預覽

| 個案總覽 | 多工分頁 | 紀錄匯出 |
| --- | --- | --- |
| ![個案總覽](docs/screenshots/case-overview.png) | ![個案資料多工分頁](docs/screenshots/case-tabs.png) | ![紀錄匯出](docs/screenshots/session-export.png) |

---

## ✨ 主要功能

### 🎯 核心特色

- **免費且開源**：以 GPL-3.0-or-later 授權釋出，無需付費即可使用完整功能，原始碼公開可供檢視
- **隱私至上**：所有資料完全本機儲存，不上傳雲端
- **專業設計**：為心理師量身打造的介面與工作流程
- **穩定可靠**：經過實際諮商場域測試與最佳化

### 🚧 未來計畫

- **✅行事曆視圖**：個案依固定晤談時間排序在行事曆上一目了然
- **✅使用者自訂設定**：
  - ✅自訂資料庫檔案儲存位置
  - ✅修改資料庫密碼功能
- **✅個案紀錄匯出**：支援匯出個案資料為 PDF、DOC、TXT 等格式
- **多語系支援**：提供英文介面選項
- **✅資料備份與還原**：
  - ✅一鍵備份整個資料庫到指定位置
  - ✅自動定期備份（可設定頻率）
  - ✅備份加密（使用相同或獨立密碼）
  - ✅備份還原功能
- **✅附件管理**：讓使用者可以上傳相關文件
- **統計儀表板**：個案統計圖表、晤談次數統計等
- **範本管理系統**：自訂諮商紀錄範本、範本庫管理

### 🔐 資料安全

- **本機加密儲存**：使用 SQLCipher 加密資料庫
- **無雲端同步**：所有資料完全儲存在本機
- **密碼保護**：首次啟動時設定資料庫密碼

### 📝 個案管理

- **完整的個案資料**：姓名、代號、性別、出生日期、證號等基本資料
- **風險評估**：風險等級、通報狀態追蹤
- **個案狀態**：晤談中、結案、暫停等狀態管理
- **定期晤談設定**：記錄固定晤談時段（如每週三下午 2:00）
- **備註欄位**：彈性記錄其他重要資訊

### 📋 諮商紀錄

- **晤談紀錄撰寫**：包含晤談內容、評估、後續計畫
- **心理師札記**：記錄對晤談的想法、困惑、督導意見
- **預設模板**：提供結構化的紀錄模板，提升記錄效率
- **紀錄編輯與刪除**：完整的資料庫功能

### 🔍 搜尋與排序

- **快速搜尋**：支援姓名、代號、狀態、證號等多欄位搜尋
- **智慧排序**：依下次晤談時間、建立日期、姓名排序
- **即時過濾**：搜尋結果即時顯示，並統計符合筆數

### 💾 自動儲存

- **表單自動儲存**：所有表單內容自動儲存至 localStorage
- **意外保護**：即使意外關閉，下次開啟會詢問是否恢復
- **獨立儲存空間**：每個表單/個案有獨立的自動儲存空間

### ⌨️ 鍵盤快捷鍵

- **Ctrl + 滾輪**：縮放畫面（50%-200%）
- **Ctrl + S**：快速儲存表單
- **Alt + 1**：回到個案總覽
- **Alt + N**：跳轉到新增個案
- **Alt + F**：搜尋個案
- **F1 或 Ctrl + /**：顯示快捷鍵說明
- **Esc**：關閉彈窗/取消操作

### 🎨 使用者介面

- **響應式設計**：適應不同螢幕尺寸
- **溫暖配色**：舒適的米色和暖灰色調
- **清晰的視覺層次**：卡片式設計，資訊一目了然
- **無障礙支援**：鍵盤操作友善

---

## 📥 下載安裝

### Windows

- **作業系統**：Windows 10/11 (64-bit)
- **硬碟空間**：約 50 MB
- **記憶體**：建議 4 GB 以上

建議從 [Microsoft Store](https://get.microsoft.com/installer/download/9NMC2R1T4QBX) 安裝，之後會自動更新。

不使用 Microsoft Store 的話，可以到 [GitHub Releases](https://github.com/theranotes-dev/TheraNotes/releases) 下載安裝檔 `TheraNotes_x.x.x_x64-setup.exe`。這個版本不會自動更新，有新版時需要自行下載安裝。

### macOS（Beta 測試版）

到 [GitHub Releases](https://github.com/theranotes-dev/TheraNotes/releases) 依 Mac 的晶片下載 `.dmg`：Apple 晶片選 `aarch64`，Intel 晶片選 `x64`。

TheraNotes 尚未取得 Apple 的數位簽章，第一次開啟前需要手動放行，步驟請見[官方網站下載頁面](https://theranotes.net/TheraNotesDownload)。macOS 版目前無法匯出 PDF。

---

## 🚀 快速開始

### 首次使用

1. **安裝/解壓縮**應用程式
2. **啟動 TheraNotes**
3. **設定資料庫密碼**（請妥善保管，遺失無法復原）
4. 開始使用！

### 基本操作

#### 新增個案

1. 在個案總覽頁面，點擊「新增個案」區塊
2. 填寫個案基本資料
3. 按 **Ctrl + S** 或點擊「送出」儲存

#### 編輯個案

1. 點擊個案卡片
2. 在個案詳細頁面點擊「編輯個案資料」
3. 修改後按 **Ctrl + S** 儲存

#### 新增諮商紀錄

1. 進入個案詳細頁面
2. 點擊「新增諮商紀錄」
3. 填寫晤談內容和心理師札記
4. 按 **Ctrl + S** 儲存

#### 搜尋個案

- 按 **Alt + F** 快速聚焦搜尋框
- 輸入關鍵字（姓名、代號、狀態、證號）
- 即時顯示符合的個案

---

## 🛠️ 技術架構

TheraNotes 採用現代化技術，確保效能、安全性與使用者體驗：

### 前端技術

- **框架**：SvelteKit 2.9 + Svelte 5
- **樣式**：TailwindCSS 3.4
- **狀態管理**：Svelte Stores + Svelte 5 Runes
- **建置工具**：Vite 6

### 後端技術

- **桌面框架**：Tauri 2.0
- **程式語言**：Rust 2021
- **資料庫**：SQLite + SQLCipher（加密）

### 安全性

- **資料加密**：SQLCipher AES-256 加密
- **本機儲存**：所有資料完全本機化，不經網路傳輸
- **密碼保護**：資料庫層級的密碼驗證機制

---

## 🔒 隱私與安全

### 資料儲存

- **完全本機化**：所有資料儲存在您的電腦上
- **無網路連線**：應用程式不會連接網路（除了開啟外部連結）
- **加密保護**：使用業界標準的 SQLCipher AES-256 加密

### 資料位置

- **Windows 安裝檔版**：`%APPDATA%\com.orilee.theranotes\`
- 實際位置可以在「設定」頁面查看與變更

### 資料備份建議

1. 開啟自動備份或定期備份資料庫檔案（`TheraNotes.db`）
2. 將備份存放在安全的位置（加密硬碟、USB 等）
3. **重要**：請記住您的資料庫密碼，遺失無法復原

---

## 🧑‍💻 從原始碼建置

需要先安裝 [Node.js](https://nodejs.org/) 20 以上、[Rust](https://www.rust-lang.org/tools/install) stable，以及您的作業系統所需的 [Tauri 系統相依套件](https://tauri.app/start/prerequisites/)。

```bash
git clone https://github.com/theranotes-dev/TheraNotes.git
cd TheraNotes
npm install
npm run tauri dev      # 啟動開發版
npm run check          # 型別檢查
npm run tauri build    # 建置安裝檔
```

資料庫遷移的測試在 `src-tauri` 目錄下執行 `cargo test --lib`。

### Windows 需要 OpenSSL

資料庫加密使用 SQLCipher，在 Windows 上需要 OpenSSL 3（64 位元）。OpenSSL 的 DLL 不放在版本庫裡，建置前請自行準備：

1. 安裝 OpenSSL 3 的 Win64 完整版（例如 `choco install openssl`，或 [Win64 OpenSSL](https://slproweb.com/products/Win32OpenSSL.html) 的非 Light 版）。
2. 將環境變數 `OPENSSL_DIR` 設為安裝路徑，例如 `C:\Program Files\OpenSSL-Win64`。若建置時找不到 `libcrypto.lib`，請再把 `OPENSSL_LIB_DIR` 設為 `lib\VC\x64\MD` 的完整路徑。
3. 從安裝路徑的 `bin` 資料夾複製 `libcrypto-3-x64.dll` 與 `libssl-3-x64.dll` 到 `src-tauri/`。這兩個檔案會隨安裝檔一起打包，且已列在 `.gitignore` 中。

macOS 與 Linux 不需要這個步驟。正式發布的安裝檔由 GitHub Actions 建置，流程在 [.github/workflows/build.yml](.github/workflows/build.yml)。Microsoft Store 的套件（MSIX）也在同一個流程產生，說明見 [docs/MICROSOFT_STORE.md](docs/MICROSOFT_STORE.md)。

---

## 🤝 參與貢獻

TheraNotes 是開源專案，歡迎回報問題、提出想法或貢獻程式碼。

- 使用問題與想法：[GitHub Discussions](https://github.com/theranotes-dev/TheraNotes/discussions)
- 錯誤回報與功能需求：[GitHub Issues](https://github.com/theranotes-dev/TheraNotes/issues)
- 貢獻程式碼前請先閱讀[貢獻指南](.github/CONTRIBUTING.md)與[行為準則](.github/CODE_OF_CONDUCT.md)。專案的決策方式見 [GOVERNANCE.md](.github/GOVERNANCE.md)。
- 安全性漏洞請勿公開回報，請寄信到 [contact@theranotes.net](mailto:contact@theranotes.net)。

**請不要在 Issue、PR、截圖或測試資料中放入任何真實個案資料。**

---

## 📄 授權

Copyright © 2025 Ori_Lee 與 TheraNotes 貢獻者

TheraNotes 是自由軟體，以 [GNU 通用公共授權條款第 3 版或任何後續版本](LICENSE)（SPDX：`GPL-3.0-or-later`）釋出。您可以自由使用、研究、修改與散布本軟體；散布修改後的版本時，必須以相同條款釋出並提供原始碼。本軟體不提供任何擔保，詳見授權條款全文。

TheraNotes 的名稱與 Logo 用於識別本專案。散布修改版時，請清楚標示它與官方版本不同。

本專案使用的第三方元件與其授權列於 [THIRD_PARTY_NOTICES.md](docs/THIRD_PARTY_NOTICES.md)。

---

## 💖 支持專案

TheraNotes 是免費的開源軟體。如果這個專案對您有幫助，歡迎：

- 📢 推薦給您的同事或朋友
- 🐛 回報問題或建議功能
- 💝 [贊助支持](https://portaly.cc/TheraNotes/support) - 請開發者喝杯咖啡 ☕

---

## 📮 聯絡方式

- **開發者**：Ori_Lee
- **Email**：[contact@theranotes.net](mailto:contact@theranotes.net)
- **官方網站**：[https://theranotes.net/](https://theranotes.net/)
- **原始碼**：[https://github.com/theranotes-dev/TheraNotes](https://github.com/theranotes-dev/TheraNotes)
- **贊助支持**：[https://portaly.cc/TheraNotes/support](https://portaly.cc/TheraNotes/support)

---

## 🙏 致謝

感謝所有使用 TheraNotes 的心理師和實習生們。你們的回饋讓這個專案持續進步。

特別感謝以下開源專案：

- [Tauri](https://tauri.app/) - 讓桌面應用開發變得簡單
- [Svelte](https://svelte.dev/) - 優雅的前端框架
- [SQLCipher](https://www.zetetic.net/sqlcipher/) - 提供安全的資料加密

---

## 📝 更新日誌

各版本的變更請見 [CHANGELOG.md](CHANGELOG.md)。

---

<div align="center">

**用心製作 | Made with ❤️ by Ori_Lee**

如果這個專案對您有幫助，歡迎 [贊助支持](https://portaly.cc/TheraNotes/support) 💝

</div>
