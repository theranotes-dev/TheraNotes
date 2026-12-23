# Changelog

本檔案記錄 TheraNotes 各版本的變更。1.6.6 之後的版本由 [release-please](https://github.com/googleapis/release-please) 依 commit 訊息自動產生。

## [2.0.0-beta.4](https://github.com/theranotes-dev/TheraNotes/compare/v2.0.0-beta.3...v2.0.0-beta.4) (2026-12-23)


### ✨ 新功能 Features

* **cases:** default the report status of a new client to not applicable and explain a missing regular time ([7447743](https://github.com/theranotes-dev/TheraNotes/commit/74477431f11e7872db6d526a564397c8031752bc))
* **cases:** show an opened client in the list even when its status is filtered out ([7447743](https://github.com/theranotes-dev/TheraNotes/commit/74477431f11e7872db6d526a564397c8031752bc))
* **setup:** offer automatic backup as the last step of first-time setup ([7447743](https://github.com/theranotes-dev/TheraNotes/commit/74477431f11e7872db6d526a564397c8031752bc))
* **sidebar:** move pinned and grouped clients up or down from the right-click menu ([7447743](https://github.com/theranotes-dev/TheraNotes/commit/74477431f11e7872db6d526a564397c8031752bc))
* **today:** place the cards side by side in narrower windows ([7447743](https://github.com/theranotes-dev/TheraNotes/commit/74477431f11e7872db6d526a564397c8031752bc))


### 🐛 錯誤修正 Bug Fixes

* **about:** update the story behind TheraNotes in Chinese and English ([7447743](https://github.com/theranotes-dev/TheraNotes/commit/74477431f11e7872db6d526a564397c8031752bc))
* **calendar:** scroll to a newly added evening event, and say what to do when saving fails ([85060cd](https://github.com/theranotes-dev/TheraNotes/commit/85060cd221ed5bd0c0f472499c085e07175da397))
* **cases:** offer to reload when the client list cannot be read, and accept a full-width number sign for tags ([85060cd](https://github.com/theranotes-dev/TheraNotes/commit/85060cd221ed5bd0c0f472499c085e07175da397))
* **cases:** start typing right away in a new client, and suggest a client code that is not in use ([85060cd](https://github.com/theranotes-dev/TheraNotes/commit/85060cd221ed5bd0c0f472499c085e07175da397))
* **database:** do not open an empty database file as a new one ([#177](https://github.com/theranotes-dev/TheraNotes/issues/177)) ([671214a](https://github.com/theranotes-dev/TheraNotes/commit/671214aff656469f5dd2719fcfbe8dd51f2e89b4))
* **records:** make the delete button less prominent than edit ([7447743](https://github.com/theranotes-dev/TheraNotes/commit/74477431f11e7872db6d526a564397c8031752bc))
* **records:** show untitled records as untitled while editing ([85060cd](https://github.com/theranotes-dev/TheraNotes/commit/85060cd221ed5bd0c0f472499c085e07175da397))
* **setup:** keep keyboard focus in place between the steps of first-time setup ([85060cd](https://github.com/theranotes-dev/TheraNotes/commit/85060cd221ed5bd0c0f472499c085e07175da397))
* **ui:** explain a damaged database file and records that no longer exist ([85060cd](https://github.com/theranotes-dev/TheraNotes/commit/85060cd221ed5bd0c0f472499c085e07175da397))
* **ui:** keep very long names, titles and codes from covering other content ([85060cd](https://github.com/theranotes-dev/TheraNotes/commit/85060cd221ed5bd0c0f472499c085e07175da397))

## [2.0.0-beta.3](https://github.com/theranotes-dev/TheraNotes/compare/v2.0.0-beta.2...v2.0.0-beta.3) (2026-12-23)


### ✨ 新功能 Features

* **backup:** keep backups and settings out of the database's folder ([b5fee9f](https://github.com/theranotes-dev/TheraNotes/commit/b5fee9fe27b8568e8bf01c4a5f8df31f3ac55386))
* **clients:** choose which fields each client shows ([b5fee9f](https://github.com/theranotes-dev/TheraNotes/commit/b5fee9fe27b8568e8bf01c4a5f8df31f3ac55386))
* **clients:** edit a client's details in place ([b5fee9f](https://github.com/theranotes-dev/TheraNotes/commit/b5fee9fe27b8568e8bf01c4a5f8df31f3ac55386))
* **search:** find calendar events, and search events and session records by date and time ([b5fee9f](https://github.com/theranotes-dev/TheraNotes/commit/b5fee9fe27b8568e8bf01c4a5f8df31f3ac55386))
* **ui:** collapse the sidebar and the client list, and keep the list visible in narrow windows ([b5fee9f](https://github.com/theranotes-dev/TheraNotes/commit/b5fee9fe27b8568e8bf01c4a5f8df31f3ac55386))


### 🐛 錯誤修正 Bug Fixes

* **clients:** show the closing date in the client summary ([b5fee9f](https://github.com/theranotes-dev/TheraNotes/commit/b5fee9fe27b8568e8bf01c4a5f8df31f3ac55386))
* **ui:** remove the extra eye icon in password fields on Windows ([b5fee9f](https://github.com/theranotes-dev/TheraNotes/commit/b5fee9fe27b8568e8bf01c4a5f8df31f3ac55386))

## [2.0.0-beta.2](https://github.com/theranotes-dev/TheraNotes/compare/v2.0.0-beta.1...v2.0.0-beta.2) (2026-12-23)


### ✨ 新功能 Features

* **calendar:** move, resize and create events by dragging ([fdc1f28](https://github.com/theranotes-dev/TheraNotes/commit/fdc1f284cb6e5a53bb3908247f6acbaa92b03d08))
* **clients:** change a client's status from the status label ([fdc1f28](https://github.com/theranotes-dev/TheraNotes/commit/fdc1f284cb6e5a53bb3908247f6acbaa92b03d08))
* **settings:** add reusable record templates ([fdc1f28](https://github.com/theranotes-dev/TheraNotes/commit/fdc1f284cb6e5a53bb3908247f6acbaa92b03d08))
* **sidebar:** drag clients into and out of groups and pinned clients ([fdc1f28](https://github.com/theranotes-dev/TheraNotes/commit/fdc1f284cb6e5a53bb3908247f6acbaa92b03d08))
* **ui:** add right-click menus ([fdc1f28](https://github.com/theranotes-dev/TheraNotes/commit/fdc1f284cb6e5a53bb3908247f6acbaa92b03d08))
* **ui:** resize the sidebar and other side columns by dragging ([fdc1f28](https://github.com/theranotes-dev/TheraNotes/commit/fdc1f284cb6e5a53bb3908247f6acbaa92b03d08))


### 🐛 錯誤修正 Bug Fixes

* keep the last words when quitting on macOS, and other problems found in beta.1 ([#159](https://github.com/theranotes-dev/TheraNotes/issues/159)) ([b6185f7](https://github.com/theranotes-dev/TheraNotes/commit/b6185f7ce55d37a187908950b40698280aeaff4a))

## [2.0.0-beta.1](https://github.com/theranotes-dev/TheraNotes/compare/v2.0.0-alpha.2...v2.0.0-beta.1) (2026-12-22)


### ✨ 新功能 Features

* **app:** add the Shortcuts settings page and Alt R ([#150](https://github.com/theranotes-dev/TheraNotes/issues/150)) ([5d98c66](https://github.com/theranotes-dev/TheraNotes/commit/5d98c6636871422789f12569930d121a37489996))
* **app:** open a .tndb file by double-clicking it ([#149](https://github.com/theranotes-dev/TheraNotes/issues/149)) ([f197958](https://github.com/theranotes-dev/TheraNotes/commit/f197958c1a8f8246a1edf4de9c54e91c56d18f8e))
* **app:** rebuild messages, empty states and the About page on the 2.0 design ([#146](https://github.com/theranotes-dev/TheraNotes/issues/146)) ([22c3216](https://github.com/theranotes-dev/TheraNotes/commit/22c32163c16a987699440c2326bb5f3bf0ce780a))
* **calendar:** rebuild the week view on the 2.0 design ([#136](https://github.com/theranotes-dev/TheraNotes/issues/136)) ([054d4ed](https://github.com/theranotes-dev/TheraNotes/commit/054d4eda3142197793d09ab3820641a9d93b887f))
* **case:** add the client list column beside the client page ([#133](https://github.com/theranotes-dev/TheraNotes/issues/133)) ([44a0032](https://github.com/theranotes-dev/TheraNotes/commit/44a00324b42c64376eae9894563ac63dbeb22414))
* **case:** rebuild attachments on the 2.0 design ([#143](https://github.com/theranotes-dev/TheraNotes/issues/143)) ([9467061](https://github.com/theranotes-dev/TheraNotes/commit/9467061273e84e0541ac26b9b903d977b33b314a))
* **case:** rebuild exporting on the 2.0 design ([#144](https://github.com/theranotes-dev/TheraNotes/issues/144)) ([e35584a](https://github.com/theranotes-dev/TheraNotes/commit/e35584ac9ed0973adeef9ec3e54dec51da6a2b29))
* **case:** rebuild the client page and record editor on the 2.0 design ([#129](https://github.com/theranotes-dev/TheraNotes/issues/129)) ([c70dfc3](https://github.com/theranotes-dev/TheraNotes/commit/c70dfc3ac6cbabb89b6f03af3b05e4ec907a47b7))
* **case:** rebuild the new and edit client forms on the 2.0 design ([#131](https://github.com/theranotes-dev/TheraNotes/issues/131)) ([59e3513](https://github.com/theranotes-dev/TheraNotes/commit/59e351358f178e9e2d0cfb5a804aff2b4c13f5e7))
* **cases:** let a regular slot repeat every two weeks ([#147](https://github.com/theranotes-dev/TheraNotes/issues/147)) ([1728340](https://github.com/theranotes-dev/TheraNotes/commit/1728340b6e29b588b995839f1f8896e5900a7772))
* **cases:** tag records and search everything with Ctrl F ([#148](https://github.com/theranotes-dev/TheraNotes/issues/148)) ([ed26280](https://github.com/theranotes-dev/TheraNotes/commit/ed2628089d5841c45229ac382704b74a9a99f7ca))
* **i18n:** add the English interface and a language switch ([#156](https://github.com/theranotes-dev/TheraNotes/issues/156)) ([215a7de](https://github.com/theranotes-dev/TheraNotes/commit/215a7de5ca50c79eb682a948b4e457f194a20a7c))
* **settings:** add the Appearance settings page, a date field that follows the chosen format, and the new icon ([#138](https://github.com/theranotes-dev/TheraNotes/issues/138)) ([62e4b60](https://github.com/theranotes-dev/TheraNotes/commit/62e4b6015920cc47bc6452072df3707ea6b3efd2))
* **settings:** add the Sidebar settings page ([#140](https://github.com/theranotes-dev/TheraNotes/issues/140)) ([2a6f06f](https://github.com/theranotes-dev/TheraNotes/commit/2a6f06f8da293c09b8154150072943f465deea25))
* **settings:** let the week start on Sunday ([#139](https://github.com/theranotes-dev/TheraNotes/issues/139)) ([980afc7](https://github.com/theranotes-dev/TheraNotes/commit/980afc7c129cd0cb4ad6e7b27485602a5b1b2f4f))
* **settings:** rebuild backup, restore and encryption settings on the 2.0 design ([#142](https://github.com/theranotes-dev/TheraNotes/issues/142)) ([38e6711](https://github.com/theranotes-dev/TheraNotes/commit/38e6711db32c64184c03627f8d64f390f42df3a7))
* **settings:** rebuild the Form fields settings page ([#141](https://github.com/theranotes-dev/TheraNotes/issues/141)) ([463bb0e](https://github.com/theranotes-dev/TheraNotes/commit/463bb0e3e12084c0ef9bc21048f76293a71a5e64))
* **settings:** rebuild the General settings page on the 2.0 design ([#137](https://github.com/theranotes-dev/TheraNotes/issues/137)) ([127a774](https://github.com/theranotes-dev/TheraNotes/commit/127a7744c51fc163cae3a2f91c4ad3138917dd0c))
* **shell:** pin clients, custom groups and recently opened in the sidebar ([#134](https://github.com/theranotes-dev/TheraNotes/issues/134)) ([b21d9ef](https://github.com/theranotes-dev/TheraNotes/commit/b21d9ef2195042803b4851192d40be6e3200663e))
* **tour:** rebuild the guided tour for the 2.0 interface ([#153](https://github.com/theranotes-dev/TheraNotes/issues/153)) ([bc0685c](https://github.com/theranotes-dev/TheraNotes/commit/bc0685cce2672f3e4f4676afce942916bded7875))
* **upgrade:** show progress, explain failures and undo a failed upgrade ([#145](https://github.com/theranotes-dev/TheraNotes/issues/145)) ([4cd0f8a](https://github.com/theranotes-dev/TheraNotes/commit/4cd0f8a92b6137782072d85fd9bf29913baf2101))


### 🐛 錯誤修正 Bug Fixes

* **a11y:** make every screen usable by keyboard and screen reader ([#154](https://github.com/theranotes-dev/TheraNotes/issues/154)) ([6be4ff5](https://github.com/theranotes-dev/TheraNotes/commit/6be4ff5ed9cd22a8c41603114feac4612fd6e1d5))

## [2.0.0-alpha.2](https://github.com/theranotes-dev/TheraNotes/compare/v2.0.0-alpha.1...v2.0.0-alpha.2) (2026-12-21)


### 🐛 錯誤修正 Bug Fixes

* 依 alpha 實測調整登入頁、匯出提示與檔案選擇器起始位置 ([#124](https://github.com/theranotes-dev/TheraNotes/issues/124)) ([fe31ec5](https://github.com/theranotes-dev/TheraNotes/commit/fe31ec5ae7b906051fc304f36fd2f72effe3d17f))

## [2.0.0-alpha.1](https://github.com/theranotes-dev/TheraNotes/compare/v1.6.7...v2.0.0-alpha.1) (2026-12-21)


### ✨ 新功能 Features

* 2.0 資料庫結構（schema 版本 20）與整體可退回的遷移 ([#110](https://github.com/theranotes-dev/TheraNotes/issues/110)) ([c9baf3f](https://github.com/theranotes-dev/TheraNotes/commit/c9baf3ffae8d98584b943642111143c041c53ddd))
* PDF 匯出改用 Typst 排版並內附字型 ([#102](https://github.com/theranotes-dev/TheraNotes/issues/102)) ([c483a22](https://github.com/theranotes-dev/TheraNotes/commit/c483a2281ccbeb6967d7f1181b6df694ce33d9da))
* Word 匯出改為自行產生並重新設計版面 ([#100](https://github.com/theranotes-dev/TheraNotes/issues/100)) ([0d4efaa](https://github.com/theranotes-dev/TheraNotes/commit/0d4efaa352421d3424163caea04d28b5efe562c8))
* Word 匯出每次晤談換頁並加上大綱階層 ([#101](https://github.com/theranotes-dev/TheraNotes/issues/101)) ([7cc1cd3](https://github.com/theranotes-dev/TheraNotes/commit/7cc1cd332c066c4146c6c23ca4f19b70b34bbafb))
* 介面骨架改為側欄工作區與頁面路由 ([#122](https://github.com/theranotes-dev/TheraNotes/issues/122)) ([cc6762f](https://github.com/theranotes-dev/TheraNotes/commit/cc6762f11014ddb2fa83acafbed7d24bbf4a313f))
* 備份改為保留份數並顯示占用空間 ([#119](https://github.com/theranotes-dev/TheraNotes/issues/119)) ([32d2126](https://github.com/theranotes-dev/TheraNotes/commit/32d21269ee37fa2ae50cbb935fe2cbdb10aafc95))
* 加入 .tndb 單一檔案格式的讀寫層與檔頭 ([#103](https://github.com/theranotes-dev/TheraNotes/issues/103)) ([30509f2](https://github.com/theranotes-dev/TheraNotes/commit/30509f2c66b426bdd16fe41c34fb3ef5f4c5746a))
* 加入還原碼（產生、驗證、以還原碼重設密碼） ([#105](https://github.com/theranotes-dev/TheraNotes/issues/105)) ([569ec04](https://github.com/theranotes-dev/TheraNotes/commit/569ec04cef24386369dee1a507a7f903fe5821bd))
* 升級前詢問並自動備份，失敗時資料庫維持原狀 ([#115](https://github.com/theranotes-dev/TheraNotes/issues/115)) ([b76d0f9](https://github.com/theranotes-dev/TheraNotes/commit/b76d0f98f2ef36648b33d1562b4b7cb5d187db2c))
* 建立介面文字的多語架構 ([#121](https://github.com/theranotes-dev/TheraNotes/issues/121)) ([8ea7ff2](https://github.com/theranotes-dev/TheraNotes/commit/8ea7ff2328652fc7afea28cc37b5c9e4dde4c068))
* 登入、首次設定與還原碼畫面改用新介面 ([#123](https://github.com/theranotes-dev/TheraNotes/issues/123)) ([2ff3e77](https://github.com/theranotes-dev/TheraNotes/commit/2ff3e77d05a42c082083cf4102297742dd3b255a))
* 登入後比對並重建還原資料，密碼與還原碼用畢即清除 ([#109](https://github.com/theranotes-dev/TheraNotes/issues/109)) ([e2a1d69](https://github.com/theranotes-dev/TheraNotes/commit/e2a1d69a99b01e5cc3bb491b27d8a7a067f71ba4))
* 登入時將舊版 .db 升級為 .tndb，並提供匯出為 .db ([#104](https://github.com/theranotes-dev/TheraNotes/issues/104)) ([da381f8](https://github.com/theranotes-dev/TheraNotes/commit/da381f8ccce4649fb61e5bb2524ca629612af756))
* 背景自動整理資料庫（漸進式回收空間） ([#108](https://github.com/theranotes-dev/TheraNotes/issues/108)) ([5ad50ff](https://github.com/theranotes-dev/TheraNotes/commit/5ad50ff9514a108dc585508904a064b0b568e398))
* 草稿改存加密資料庫，不再以明文寫入 localStorage ([#116](https://github.com/theranotes-dev/TheraNotes/issues/116)) ([e104e28](https://github.com/theranotes-dev/TheraNotes/commit/e104e284cc0e0e45d788064b827347788d56e67e))
* 設定內容安全政策（CSP） ([#106](https://github.com/theranotes-dev/TheraNotes/issues/106)) ([affe3aa](https://github.com/theranotes-dev/TheraNotes/commit/affe3aafdb28e57a5f3f0a5ebc77183dfdc0ec10))
* 設定可刪除先前保留的舊版附件原檔 ([#118](https://github.com/theranotes-dev/TheraNotes/issues/118)) ([ea696c2](https://github.com/theranotes-dev/TheraNotes/commit/ea696c289d7cb41e57e8f573aa2c24a88db0b1aa))
* 附件改存加密資料庫，舊版明文附件登入後移入 ([#117](https://github.com/theranotes-dev/TheraNotes/issues/117)) ([95a5232](https://github.com/theranotes-dev/TheraNotes/commit/95a5232ac8c23b24b6354b747d5c9bfbf7583c69))


### 🐛 錯誤修正 Bug Fixes

* **deps:** 升級 rusqlite 至 0.44（SQLCipher 4.21、SQLite 3.54） ([#97](https://github.com/theranotes-dev/TheraNotes/issues/97)) ([676a2a3](https://github.com/theranotes-dev/TheraNotes/commit/676a2a3a923d6ef3d192351c965a903d66e1a420))
* 個案的代號、性別、生日等欄位為空值時，個案清單讀取失敗 ([#111](https://github.com/theranotes-dev/TheraNotes/issues/111)) ([058f1f5](https://github.com/theranotes-dev/TheraNotes/commit/058f1f5eed9e979ea17ae20862898d3461832074))

## [1.6.7](https://github.com/theranotes-dev/TheraNotes/compare/v1.6.6...v1.6.7) (2026-12-20)


### 🐛 錯誤修正 Bug Fixes

* macOS 匯出 PDF 改用系統內建的中文字型 ([#42](https://github.com/theranotes-dev/TheraNotes/issues/42)) ([532318b](https://github.com/theranotes-dev/TheraNotes/commit/532318bee971a7cfaa5890a243a5cfa15819afbd))
* 不再把個案姓名與匯出檔路徑寫進記錄訊息 ([#39](https://github.com/theranotes-dev/TheraNotes/issues/39)) ([fd6be41](https://github.com/theranotes-dev/TheraNotes/commit/fd6be41d86b474199707a6d2a7430edf3be1b27b))

## 1.6.6

- 更新應用程式圖標，以符合對比度要求

## 1.6.5

- 小型bugs修正

## 1.6.4

### 新功能

- ✨ **新增諮商紀錄自動帶入晤談時間功能**：新增晤談紀錄時，若個案有設定固定晤談時間，會自動帶入該時間，提升記錄效率
- ✨ **請假次數自動統計**：系統自動統計個案請假次數，方便追蹤個案出席狀況
- ✨ **個案欄位擴充**：新增「家庭背景」、「系級」欄位，提供更完整的個案資訊記錄

### 改進

- 🧹 **移除軟體更新相關功能**：刪除自動檢查更新、測試頻道與背景下載流程，改以手動下載更新檔維護
- 🔧 **匯出功能最佳化**：改進個案資料匯出功能，現在會根據使用者勾選的欄位動態匯出，且只顯示有資料的欄位，使匯出文件更簡潔
- 🔧 **設定檔路徑調整**：優化 UI 狀態、欄位設定、備份設定的儲存路徑，提升資料管理效率
- 🔧 **備份功能優化**：簡化備份機制，移除不必要的 calendar_adjustments 備份，提升備份效率

### 修復

- 🐛 **修復行事曆視圖更新問題**：
  - 修正將個案從非固定晤談時間改為固定晤談時間後，行事曆視圖不會立即渲染的問題
  - 修正更新個案固定晤談時間後，行事曆視圖的卡片位置不會正常更新的錯誤

## 1.6.3

- 修正：在個案諮商紀錄編輯模式時，如果點按分頁切換到其他個案，原先正在編輯的諮商紀錄畫面會留在畫面上的錯誤

## 1.6.2

### 新增

- ✨ 應用程式導覽頁面

## 1.6.1

### 修復

- 🐛 **修復無法新增個案的重大錯誤**：解決 v1.6.0 版本中導致無法成功新增個案的關鍵問題
- 🔧 確認下載功能正常運作

### 改進

## 1.6.0

### 🎯 重大更新：可配置欄位系統

#### 新功能

- ✨ **個案欄位大幅擴充**：從 17 個欄位增加至 41 個欄位
  
  - 聯絡方式：電話、Email、地址
  - 緊急聯絡人：姓名、關係、電話
  - 專業背景：職業、教育程度
  - 晤談資訊：晤談地點
  - 個案管理：開案日期、結案日期、結案原因、個案來源
  - 服務資訊：使用方案
  - 臨床資訊：個案概念化、精神科診斷、用藥資訊、病史
  - 相關人員：相關人員姓名、角色、專業人員聯絡資訊
  - 其他資訊：個案標籤、備註、附件 1-3

- ✨ **欄位配置系統**：使用者可以自訂表單顯示的欄位
  
  - 在設定頁面新增「表單欄位」分頁
  - 可以開啟/關閉 39 個可配置欄位（個案編號和姓名為必填）
  - 欄位按 10 個分類組織顯示
  - 支援全選/取消全選/恢復預設功能
  - 設定即時儲存，自動持久化

- ✨ **動態表單系統**：表單欄位根據設定動態渲染
  
  - 新增個案表單、編輯個案表單、個案詳細資料頁面全部支援動態顯示
  - 只顯示使用者啟用的欄位
  - 分類區塊根據可見欄位自動顯示/隱藏

- ✨ **附件管理功能**：支援上傳和管理個案相關文件
  
  - 每個個案可上傳最多 3 個附件
  - 支援格式：JPG, PNG, PDF, TXT, DOCX
  - 附件儲存在安全的本機資料夾
  - 支援預覽、下載和刪除附件

- ✨ **個案標籤功能**：使用 Hash-tag 方式管理個案標籤
  
  - 支援 #標籤 格式（例如：#大學生 #高風險）
  - 在個案總覽頁面顯示標籤列表
  - 點擊標籤快速搜尋相關個案
  - 搜尋功能支援標籤搜尋（列表視圖與日曆視圖）
  - 標籤按使用次數排序，預設顯示前 8 個，支援展開查看全部

- ✨ **貢獻者感謝頁面**：新增關於頁面中的貢獻者名單

#### 改進

- 🔧 **資料庫架構升級**：
  
  - 自動遷移系統，確保舊版資料完整升級
  - 向後兼容，所有新欄位都是選填

- 🔧 **設定頁面重構**：採用模組化 Tab 架構
  
  - 分為 3 個分頁：一般設定、備份與還原、表單欄位
  - 每個設定獨立管理，更易維護
  - Tab 切換流暢，提升使用體驗

- 🔧 **日曆視圖最佳化**：調整可選擇的時間範圍
  
  - 最晚可登記時間從 21:00 延長至 22:00

- 🎨 **使用者介面改進**：
  
  - 修改關於頁面之佈局
  - 最佳化個案詳細資料頁面顯示

## 1.5.4

### 新功能

- ✨ 完成不固定晤談時間個案的功能實作:支援針對不固定晤談時間的個案進行管理

### 改進

- 🔧 修改資料庫架構使其向上兼容,確保舊版資料可順利升級
- 🐛 修正更換資料庫路徑時的錯誤

## 1.5.3

### 新功能

- ✨ 介面新增不固定晤談時間按鈕,支援管理非定期個案

### 改進

- 🔧 完成資料庫遷移機制
- 🔧 Case 結構更新,最佳化個案資料架構
- 🔧 預約表結構更新,提升預約功能穩定性
- 🌐 更新官方網站地址

### 修復

- 🐛 修復關閉自動備份時無法正常關閉視窗的 BUG

## 1.5.2

### 改進

- 🔧 更新並最佳化刪除舊備份功能
- 🗑️ 改進備份管理機制，自動清理過期備份檔案

## 1.5.1

### 修復

- 🐛 修正關閉應用程式時自動備份不會正常運作的錯誤
- 🔧 改進關閉流程的備份觸發機制

## 1.5.0

### 新功能

- ✨ 實現資料庫備份功能：支援自動備份與手動備份
- ✨ 資料庫底層架構大更新，提升穩定性與效能

### 改進

- 🔧 修正一些小錯誤，提升整體穩定性

## 1.4.2

### 改進

- ✨ 改進使用者體驗：現在滑鼠左鍵雙擊可以自動編號個案代號
- 🎯 簡化個案代號輸入流程

## 1.4.1

### 改進

- 🔧 改進個案表單驗證邏輯：現在僅有姓名與案號為必填欄位
- ✨ 降低表單填寫門檻，提升使用便利性

## 1.4.0

### 新功能

- ✨ 新增日曆視圖功能：以行事曆方式檢視個案晤談時間
- 📅 支援依固定晤談時間在行事曆上顯示個案
- ⏱️ 預設 session 時長為 50 分鐘

## 1.3.0

### 新功能

- ✨ 新增記錄匯出功能：現在可以匯出 PDF、Word 或 TXT 文字檔了！
- ✨ 支援選擇是否連同個案資料一同匯出
- ✨ 支援選擇特定晤談次數進行匯出
- 🎨 美化 PDF 排版，提升匯出文件的可讀性
- 🔧 嘗試 MacOS 相容性打包發布

### 備註

- 📌 目前 PDF 匯出效果可能仍不盡人意，建議匯出文字格式編輯後再自行轉成 PDF

## 1.2.4

### 改進

- 🔧 改進登入頁面邏輯
- 🐛 修復已知問題

## 1.2.3

### 改進

- ✨ 改進首次開啟時的流程與用戶體驗
- ✨ 強化登入指引

## 1.2.0

### 新功能

- ✨ 新增隱藏已結案個案篩選按鈕

### 修復

- 🐛 修復在非首頁按下快速搜尋及快速新增個案快捷鍵無效的問題

## 1.1.0

### 新功能

- ✨ 新增首次開啟應用程式時的設定流程

## 1.0.0 (2025-10-05)

### 核心功能

- ✨ 完整的個案管理系統
- ✨ 諮商紀錄撰寫與管理
- ✨ 自動儲存功能
- ✨ 鍵盤快捷鍵支援
- ✨ 畫面縮放功能（50%-200%）
- ✨ 搜尋與排序功能
- ✨ 資料庫加密保護

### 技術

- 🔧 使用 Tauri 2.0 + Svelte 5
- 🔧 SQLCipher 加密資料庫
- 🔧 完整的安裝檔打包（MSI、NSIS、攜帶版）
