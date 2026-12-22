<div align="center">

<img src="docs/logo.svg" alt="TheraNotes Logo" width="120">

# TheraNotes

**專為諮商工作者打造的個人紀錄系統，資料只存在你的電腦**

安全優先　本機優先　開源且永久免費

[![Version](https://img.shields.io/github/v/release/theranotes-dev/TheraNotes?label=version&color=blue)](https://github.com/theranotes-dev/TheraNotes/releases/latest)
[![License](https://img.shields.io/badge/license-GPL--3.0--or--later-green.svg)](LICENSE)
[![Tauri](https://img.shields.io/badge/Tauri-2.0-brightgreen.svg)](https://tauri.app/)
[![Svelte](https://img.shields.io/badge/Svelte-5.0-orange.svg)](https://svelte.dev/)

[官方網站](https://theranotes.net/) • [下載安裝](https://theranotes.net/TheraNotesDownload) • [路線圖](https://theranotes.net/roadmap) • [討論區](https://github.com/theranotes-dev/TheraNotes/discussions) • [贊助支持](https://portaly.cc/TheraNotes/support)

[English](README.md) | **繁體中文**

</div>

---

## 關於 TheraNotes

TheraNotes 是給諮商工作者管理個案與撰寫晤談紀錄的桌面應用程式。所有資料都存在你電腦上的加密資料庫，不需要帳號，也不上傳雲端。

| 個案總覽 | 多工分頁 | 紀錄匯出 |
| --- | --- | --- |
| ![個案總覽](docs/screenshots/case-overview.png) | ![個案資料多工分頁](docs/screenshots/case-tabs.png) | ![紀錄匯出](docs/screenshots/session-export.png) |

TheraNotes 由一位諮商工作者獨立開發，並與社群一起維護。

---

## 主要功能

- **安全優先**：SQLCipher（AES-256）加密資料庫，以首次啟動時設定的密碼保護。
- **本機優先**：完全離線運作，紀錄不會離開你的電腦。
- **開源且永久免費**：以 GPL-3.0-or-later 授權釋出，所有功能都免費。
- **個案管理**：基本資料、風險等級與通報狀態、個案狀態、固定晤談時段、標籤，每位個案最多三個附件。
- **自訂資料庫**：41 個個案欄位，自己決定表單要顯示哪些。
- **晤談紀錄**：晤談內容、評估、後續計畫與心理師札記，附結構化的預設範本。
- **多工分頁**：像瀏覽器分頁一樣同時開啟多位個案。
- **行事曆視圖**：依固定晤談時間把個案排在行事曆上。
- **搜尋與排序**：依姓名、代號、狀態、證號或標籤搜尋，依下次晤談時間、建立日期或姓名排序。
- **匯出**：個案資料與選定的晤談紀錄可匯出為 PDF、Word 或純文字。
- **備份與還原**：手動備份與定期自動備份。
- **自動儲存**：表單草稿自動儲存，意外關閉後可以復原。
- **鍵盤快捷鍵**：`Ctrl + S` 儲存、`Alt + 1` 回到總覽、`Alt + N` 新增個案、`Alt + F` 搜尋、`F1` 顯示說明。

規劃中：英文介面、統計儀表板、紀錄範本庫。詳見[路線圖](https://theranotes.net/roadmap)。

---

## 下載安裝

### Windows

支援 Windows 10 與 11（64 位元）。

- **[Microsoft Store](https://get.microsoft.com/installer/download/9NMC2R1T4QBX)**（建議）：安裝後會自動更新。
- **[GitHub Releases](https://github.com/theranotes-dev/TheraNotes/releases/latest)**：下載 `TheraNotes_x.x.x_x64-setup.exe`。這個版本不會自動更新，有新版時需要自行下載安裝。

### macOS（Beta 測試版）

到 [GitHub Releases](https://github.com/theranotes-dev/TheraNotes/releases/latest) 依 Mac 的晶片下載：Apple 晶片選 `aarch64`，Intel 晶片選 `x86_64`（或 `x64`）。

TheraNotes 尚未取得 Apple 的數位簽章，第一次開啟前需要手動放行，步驟請見[下載頁面](https://theranotes.net/TheraNotesDownload)。macOS 版目前無法匯出 PDF。

### 驗證下載的檔案

每個版本都附有 `SHA256SUMS.txt` 檢查碼與 GitHub 的來源證明，可以確認安裝檔沒有被竄改，而且確實由這個倉庫建置。驗證方式見 [docs/RELEASING.md](docs/RELEASING.md#使用者如何驗證下載的檔案)。

### 首次啟動

首次啟動時會請你設定資料庫密碼。**請妥善保管，密碼遺失無法復原。**

Windows 安裝檔版的資料預設存在 `%APPDATA%\com.orilee.theranotes\`，可以在「設定」頁面查看與變更位置。建議開啟自動備份，或定期把 `TheraNotes.db` 複製到安全的地方。

---

## 支持專案

<div align="center">

**TheraNotes 從一人獨立開發起步，永久免費。**<br>
如果它對你有幫助，贊助能讓它持續維護。

[![贊助 TheraNotes](https://img.shields.io/badge/%E8%B4%8A%E5%8A%A9%20TheraNotes-C85243?style=for-the-badge&logo=githubsponsors&logoColor=white)](https://portaly.cc/TheraNotes/support)
[![貢獻者宇宙](https://img.shields.io/badge/%E8%B2%A2%E7%8D%BB%E8%80%85%E5%AE%87%E5%AE%99-2B2B2B?style=for-the-badge)](https://theranotes.net/Contributor/Contributor)

每位贊助者與提交 PR 的貢獻者，都會在貢獻者宇宙裡有一顆星。<br>
把 TheraNotes 推薦給同事、回報問題，也是很大的幫助。

</div>

---

## 技術架構

- **前端**：SvelteKit 2 + Svelte 5、TypeScript、Tailwind CSS 3、Vite 6
- **桌面框架**：Tauri 2（Rust 2021）
- **資料庫**：SQLite + SQLCipher 加密

## 從原始碼建置

需要先安裝 [Node.js](https://nodejs.org/) 20 以上、[Rust](https://www.rust-lang.org/tools/install) stable，以及作業系統所需的 [Tauri 系統相依套件](https://tauri.app/start/prerequisites/)。

```bash
git clone https://github.com/theranotes-dev/TheraNotes.git
cd TheraNotes
npm install
npm run tauri dev      # 啟動開發版
npm run check          # 型別檢查
npm run tauri build    # 建置安裝檔
```

測試（包含資料庫遷移測試）在 `src-tauri` 目錄下執行 `cargo test`。

### Windows 需要 OpenSSL

資料庫加密使用 SQLCipher，在 Windows 上需要 OpenSSL 3（64 位元）。OpenSSL 的 DLL 不放在版本庫裡，建置前請自行準備：

1. 安裝 OpenSSL 3 的 Win64 完整版（例如 `choco install openssl`，或 [Win64 OpenSSL](https://slproweb.com/products/Win32OpenSSL.html) 的非 Light 版）。
2. 將環境變數 `OPENSSL_DIR` 設為安裝路徑，例如 `C:\Program Files\OpenSSL-Win64`。若建置時找不到 `libcrypto.lib`，請再把 `OPENSSL_LIB_DIR` 設為 `lib\VC\x64\MD` 的完整路徑。
3. 從安裝路徑的 `bin` 資料夾複製 `libcrypto-3-x64.dll` 與 `libssl-3-x64.dll` 到 `src-tauri/`。這兩個檔案會隨安裝檔一起打包，且已列在 `.gitignore` 中。

macOS 與 Linux 不需要這個步驟。正式發布的安裝檔由 GitHub Actions 建置，流程在 [.github/workflows/build.yml](.github/workflows/build.yml)。Microsoft Store 的套件（MSIX）也在同一個流程產生，說明見 [docs/MICROSOFT_STORE.md](docs/MICROSOFT_STORE.md)。

---

## 參與貢獻

歡迎回報問題、提出想法或貢獻程式碼。

TheraNotes 目前由一個人利用空餘時間維護，Issue、Discussion 與 Pull Request 的回覆可能需要幾天，謝謝你的耐心。

- 使用問題與想法：[GitHub Discussions](https://github.com/theranotes-dev/TheraNotes/discussions)
- 錯誤回報與功能需求：[GitHub Issues](https://github.com/theranotes-dev/TheraNotes/issues)
- 沒有 GitHub 帳號：使用官網的[回饋表單](https://docs.google.com/forms/d/e/1FAIpQLSdM1y54nR7YbaFn1nyK37_atsBqs0z_vznw3g25o7pQYu8Aiw/viewform)
- 想參與 2.0 開發：先讀 [2.0 貢獻者上手指南](docs/CONTRIBUTING_V2.zh-TW.md)
- 貢獻程式碼前請先閱讀[貢獻指南](.github/CONTRIBUTING.zh-TW.md)與[行為準則](.github/CODE_OF_CONDUCT.zh-TW.md)。專案的決策方式見 [GOVERNANCE.md](.github/GOVERNANCE.md)。
- 安全性漏洞請勿公開回報，請寄信到 [contact@theranotes.net](mailto:contact@theranotes.net)。

**請不要在 Issue、PR、截圖或測試資料中放入任何真實個案資料。**

---

## 授權

Copyright © 2025 Ori_Lee 與 TheraNotes 貢獻者

TheraNotes 是自由軟體，以 [GNU 通用公共授權條款第 3 版或任何後續版本](LICENSE)（SPDX：`GPL-3.0-or-later`）釋出。你可以自由使用、研究、修改與散布本軟體；散布修改後的版本時，必須以相同條款釋出並提供原始碼。本軟體不提供任何擔保，詳見授權條款全文。

TheraNotes 的名稱與 Logo 用於識別本專案。散布修改版時，請清楚標示它與官方版本不同。

本專案使用的第三方元件與其授權列於 [THIRD_PARTY_NOTICES.md](docs/THIRD_PARTY_NOTICES.md)。

## 致謝

感謝每一位使用 TheraNotes 的諮商工作者，你們的回饋讓這個專案持續進步。特別感謝 [Tauri](https://tauri.app/)、[Svelte](https://svelte.dev/) 與 [SQLCipher](https://www.zetetic.net/sqlcipher/)。

各版本的變更請見 [CHANGELOG.md](CHANGELOG.md)。聯絡信箱：[contact@theranotes.net](mailto:contact@theranotes.net)

<div align="center">

**Made with ❤️ by Ori_Lee**

</div>
