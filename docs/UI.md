# 2.0 介面：外框、頁面與共用元件

_English summary at the end._

2.0 的畫面以設計畫布為準（畫面與文字都經維護者核對過），樣式來自 TheraNotes 設計系統。這份文件說明新介面的外框怎麼組成、頁面放在哪裡，以及寫新畫面時要用的共用元件。

## 外框與頁面

登入後，`src/routes/+layout.svelte` 把頁面放進 `AppShell`：左邊是側欄，右邊是目前的頁面。程式用網址 `#` 後面那段決定顯示哪一頁（SvelteKit 的 hash 路由），Tauri 只需要提供 `index.html`。

| 網址              | 頁面                     | 檔案                                                   | 之後由誰取代       |
| ----------------- | ------------------------ | ------------------------------------------------------ | ------------------ |
| `#/`              | 今日                     | `src/routes/+page.svelte`                              | 已完成（#66）      |
| `#/cases`         | 個案                     | `src/routes/cases/+layout.svelte`（`src/lib/case/ClientList.svelte`） | 已完成（#67）      |
| `#/cases/12`      | 單一個案                 | `src/routes/cases/[id=integer]/+page.svelte`（`src/lib/case/CasePage.svelte`） | 已完成（#68） |
| `#/cases/12/records/new`、`#/cases/12/records/34` | 撰寫、編輯紀錄 | `src/routes/cases/[id=integer]/records/`（`src/lib/case/RecordEditor.svelte`） | 已完成（#68） |
| `#/calendar`      | 行事曆                   | `src/routes/calendar/+page.svelte`（`src/lib/calendar/CalendarPage.svelte`） | 已完成（#70）      |
| `#/settings/一類` | 設定（一般、外觀與語言、側欄、表單欄位、紀錄範本、備份與加密、快捷鍵） | `src/routes/settings/[[section=settingsSection]]/+page.svelte`（畫面在 `src/lib/settings/`） | 已完成（#75） |

- 連結的網址用 `$app/paths` 的 `resolve('/cases')` 產生（lint 會檢查），程式裡換頁用 `src/lib/navigation.ts` 的函式（`openCase(id)`、`goToCalendar()` 等）。
- 新增頁面時，在 `src/routes/` 加資料夾，側欄項目在 `src/lib/shell/Sidebar.svelte`。
- 網址參數的檢查（個案編號只接受正整數、設定分類只接受已有的分類）在 `src/params.ts`。
- 開啟程式先到「今日」。哪一天有哪些晤談、哪些紀錄待補，由 `src/lib/today/schedule.ts` 依個案的固定時段與行事曆的調整推算（只做計算，有測試）；後端 `today.rs` 只提供紀錄日期、已有的紀錄筆數與被隱藏的待補紀錄。
- 個案頁在 `src/lib/case/`：`CasePage`（頁首與四個分頁）、`RecordList`（紀錄由新到舊）、`RecordEditor`（左邊撰寫、右邊參照上次紀錄）、`FieldPanel`（一組欄位，沒填的寫「未填寫」，敏感欄位先遮蔽）。哪些欄位放哪一塊、遮蔽與排序的規則在 `caseView.ts`（只做計算，有測試）。`CaseForm`（`#/cases/new`）只用來新增個案，分類、預設值與送出前的整理在 `caseForm.ts`（只做計算，有測試）；已有的個案沒有編輯表單，在個案頁點選資料直接修改。存放檔案的欄位只有家庭圖，用 `AttachmentField`。
- 點資料直接修改：每一項資料是 `CaseValue`，正在修改哪一項、儲存與復原在 `caseEdit.svelte.ts`，後端 `case_edit.rs` 一次只更新指定的欄位，並回傳修改前的內容供復原。規則：
  - Enter、Tab 與按別處都會儲存，Tab 接著修改下一項；Esc 不儲存。注音組字中的按鍵不算（`isInputMethodKey()`）。長篇文字的 Enter 是換行，另有「儲存」按鈕。內容沒有變就不寫入，也不顯示訊息。
  - 切換到別的程式時不儲存也不關閉；換頁、換個案與關閉程式前會先存好。存不了時留在原處並說明原因；已經離開那一頁時改用訊息說明。
  - Ctrl Z 只復原在這一位個案的頁面做的修改（`showUndoable` 的 `caseId`）。長篇文字取消後按「復原」，會回到那個欄位所在的分頁或個案。
  - 固定晤談時段的星期、時間、隔週要一起改，用 `ScheduleEditor` 小視窗，行事曆的「變更固定時段…」開的是同一個。按「儲存」才存入；改到一半就離開頁面、改開另一位個案的或關閉程式時也會存入原本那一位，只填了一半的則說明沒有更新。
  - 新增個案欄位時，要在 `case_edit.rs` 允許修改的欄位與 `caseFields.ts` 一併加上。
- 每位個案顯示哪些欄位：設定頁「表單欄位」是預設，個案頁的「調整欄位」（`FieldChooser.svelte`，規則在 `caseFields.ts`）存這位個案與預設不同的選擇，在資料庫的 `case_fields`（後端 `case_fields.rs`）。沒有調整過的欄位跟著預設變動。隱藏欄位不會刪除內容。已填寫的結案日期一定顯示。
- 附件在 `src/lib/case/`：`AttachmentsTab`（附件分頁：加入與清單）、`AttachmentViewer`（開啟附件）、`AttachmentPreview`（圖片與 PDF 預覽）、`DeleteAttachmentDialog`，共用的規則在 `attachments.ts`，後端是 `src-tauri/src/attachments.rs`。規則：
  - 清單以 `attachments` 資料表為準，每位個案不限數量，每份附件屬於個案資料或某一次紀錄。1.x 的 `attachment_1` 到 `attachment_3` 只保留舊資料，新的檔案不再寫進去；只有家庭圖的欄位仍存參照。刪除附件時，指向它的欄位一併清空。
  - 加入檔案的進度放在分頁之外（`uploads.svelte.ts`，一位個案一份）。加入途中切換個案時，剩下的檔案仍存到原本的個案；切到同一位個案的其他分頁時，加入後清單與數量仍會更新（由 `CasePage` 登記重新讀取）。
  - 預覽的內容只經過記憶體，不寫到磁碟。其他類型取出成唯讀的暫存檔，交給系統預設的程式開啟，關閉程式與下次啟動時清除。
  - 讀取要加入的檔案、寫出另存的檔案時不佔用資料庫，檔案在很慢的磁碟時其他畫面仍可操作。
  - 從 1.x 移入的附件，留在磁碟上的原檔與程式不再有關聯：刪除附件或個案時只刪資料庫裡的內容，原檔不動，對話框也不提。在設定頁「備份與加密」開啟「同步刪除舊檔案」（預設關閉，存在 `app_meta` 的 `legacy_attachments.sync_deletion`）後，原檔才一併刪除，並在確認的對話框說明；內容改過、或其他附件與個案還在用的原檔仍不刪。還沒移入的附件，磁碟上的檔案就是附件本身，刪除時一併刪除。原檔被其他程式擋住時，資料庫與檔案都維持原狀，對話框留著並說明原因。
- 匯出諮商紀錄是 `src/lib/case/ExportDialog.svelte`，選擇與檔名的規則在 `exportRecords.ts`（只做計算，有測試），內容與檔案由後端 `src-tauri/src/export.rs` 產生（Word 在 `docx.rs`，PDF 在 `pdf.rs`）。規則：
  - 心理師札記預設不匯出；由刪除個案的視窗開啟時，預設全部紀錄並包含札記，匯出結果顯示在那個視窗裡（操作訊息會被視窗蓋住）。
  - 個案基本資料只匯出有內容、且表單欄位設定為顯示的欄位，名稱用欄位的全名。刪除個案前的匯出例外：隱藏的欄位有內容也匯出，刪除後才不會找不回來。日期依設定的日期格式；檔名的日期一律是 2026-12-19 的寫法。
  - 先在記憶體產生完整的內容才寫檔，失敗時原本的檔案不變。
- PDF 用 pdf.js 顯示（`src/lib/pdf/`），第一次開啟 PDF 時才載入。它另外需要的字型、文字對照表與解碼器由 `vite-pdf-assets.js` 從 `node_modules` 複製到 `pdfjs/`。內容安全政策不允許 WebAssembly，所以只用純 JavaScript 的解碼器。
- 個案清單（`ClientList`）由 `src/routes/cases/+layout.svelte` 放在個案頁左邊，`#/cases` 與 `#/cases/12` 都看得到；新增個案與撰寫紀錄時收起來。清單寬度在 300px 以下時，狀態篩選收成一個選單。搜尋、狀態篩選與排序的規則在 `clientList.ts`（只做計算，有測試）。搜尋框有焦點時列出常用標籤。
- 側欄與個案清單可以收合（`src/lib/shell/panes.svelte.ts`，按鈕是 `PaneToggle`，快捷鍵 Ctrl B 與 Ctrl Shift B）。收合記在這台電腦。視窗變窄時依序讓出空間：
  - 1181px 以上：側欄與清單都展開。
  - 761 至 1180px：側欄收成一排圖示，清單仍在內容旁邊（原本寬 280px，最窄 240px，寬度與寬畫面分開記）。
  - 760px 以下：兩欄都收合。
  - 因視窗變窄而收合時不記錄，放大後恢復。這時按展開，會暫時蓋在內容上方，選了東西、按別處或按 Esc 後收回。沒有開著個案時，清單一定看得到。
  - 個案頁的寬度放不下摘要時（以內容的寬度判斷，不是視窗），摘要收成紀錄上方的一列。
- 側欄中間的釘選、自訂群組與最近開啟在 `src/lib/shell/SidebarGroups.svelte`，資料與修改在 `sidebarData.svelte.ts`（側欄與個案頁共用），後端是 `src-tauri/src/sidebar.rs`（釘選是 `cases.pin_order`，群組是 `case_groups`、`case_group_members`，最近開啟是 `cases.last_opened_at`）。個案要釘選或加入群組，可以拖到側欄（從個案清單、最近開啟或其他群組），或從右鍵選單與個案頁的「更多操作」；拖到側欄以外放開就移出群組或取消釘選。放在哪裡會有什麼結果，規則在 `caseDrop.ts`（只做計算，有測試），拖曳的狀態在 `caseDrag.svelte.ts`。群組排序也可以用「更多操作」的上移、下移。區塊的上下順序、哪些不顯示、最近開啟幾位、名稱顯示姓名或個案代號，依設定頁「側欄」（`src/lib/settings/SidebarSettings.svelte`，存在 `preferences.rs` 的 `SidebarPreferences`）；區塊順序的規則在 `sidebarLayout.ts`：設定存區塊的位置，群組彼此的先後仍以群組本身的順序為準，兩邊一起存。同一個資料夾裡，元件的測試與規則的測試檔名不可只差大小寫（Windows 與 macOS 會當成同一個檔案），規則的測試一律命名為 `名稱.logic.test.ts`。
- 行事曆在 `src/lib/calendar/`：`CalendarPage`（一週的格子、本週調整、時間不固定的個案）、`RescheduleDialog`（本週改期或排定）、`EventDialog`（其他行程）、`RepeatScopeDialog`（移動重複的行程時詢問範圍）、`AdjustOnceDialog`（不用拖曳，只調整其中一次）。格子上每一格放什麼、重疊時怎麼並排、改期與請假要寫回哪些資料，規則在 `week.ts`（只做計算，有測試）；個案每週的調整沿用 1.x 的 `appointments`（一位個案一週一筆），由後端 `calendar.rs` 的 `replace_week_appointments` 整週換掉，所以每個動作都能用「復原」寫回原本的資料。
  - 拖曳移動、調整上下緣與在空白處新增，會得到什麼時間由 `drag.ts` 計算（每 15 分鐘一格，一場晤談平常的長度也會對齊），滑鼠位置換成日期與時間在 `gridPointer.ts`。請假的晤談不能拖曳。固定時段的晤談拖曳後只改這一週，拖回原本的時段等於還原。
  - 其他行程可以只改重複中的一次：存在 `event_exceptions`（原本是哪一天、改到哪一天幾點），前端是行程的 `exceptions`。每一次落在哪一天、移動整個系列時怎麼一起改，規則在 `repeat.ts`（只做計算，有測試）。`update_event` 會整份換掉 `exceptions`，改寫行程時一律由 `inputOf()` 帶上原本的內容。
- 關於頁（`#/about`）在 `src/lib/about/`：`AboutPage`、`NoticesDialog`（第三方授權，內容直接取自 `docs/THIRD_PARTY_NOTICES.md`，改那份文件即可）、`DonationReminder`。外部連結集中在 `links.ts`，一律用系統的瀏覽器開啟，開不了時顯示網址。版本號讀 `package.json`，不要另外寫死。贊助提示的規則沿用 1.x：晤談紀錄滿 20 筆後，登入時右下角出現愛心按鈕，按下才開啟對話框；關閉對話框（按鈕或 Esc）後不再出現，之後從關於頁贊助。撰寫紀錄與填寫個案表單時收起來。
- 固定時段分每週與隔週：`cases.recurr_interval_weeks`（1 或 2）與 `recurr_anchor_date`（其中一次有晤談的日期）。某一週有沒有輪到一律用 `today/schedule.ts` 的 `fixedSlotDate()` 判斷，不要只看星期幾。推算只看日期相差幾週，不受每週起始日影響。沒輪到的那一週不能請假；另外排定的晤談與時間不固定的個案相同。
- 紀錄標籤存在 `sessions.session_tags`，寫法與個案標籤相同（`#睡眠 #家庭`），一律用 `src/lib/utils/tagUtils.ts` 讀寫。標籤供自己整理用，一般匯出不含，只有刪除個案前的留存才寫進檔案。
- 搜尋分兩處：個案清單的搜尋框（Alt F）只找個案（姓名、代號、個案標籤）；`Ctrl F`（`src/lib/shell/SearchDialog.svelte`、`SearchPanel.svelte`）找個案、所有紀錄（標題、內容、紀錄標籤、心理師札記）、行程（名稱、備註、日期與時間）與功能，以 `#` 開頭時只找標籤。行程由前端比對（`src/lib/calendar/findEvents.ts`），重複的只列今天起最近的一次，選了就到行事曆那一天。日期與時間的寫法由 `whenQuery.ts` 讀出（「12/25」「115/12/25」「12月」「13:00」「下午2點」，可以再加上名稱），時間以行程進行中為準；沒有寫年份時，重複的行程取離今天最近的那一次。紀錄由後端 `src-tauri/src/search.rs` 逐筆比對，也可以用日期與時間找（沒有寫年份時每一年都找；時間以晤談進行中為準，長度用設定的預設長度；其餘的文字可以在紀錄裡，也可以是個案的姓名或代號），不建立索引，也不把搜尋的文字寫進記錄檔。新增頁面或設定分類時，記得讓它出現在 `SearchPanel` 的功能清單。
- 鍵盤快捷鍵集中在 `src/lib/shortcuts.ts`：設定頁「快捷鍵」、F1 視窗、畫面上標示的按鍵（`shortcutText()`）與實際的判斷（`matchShortcut()`，由 `src/lib/shell/Shortcuts.svelte` 執行）都讀這一份，不要在元件裡另外寫死按鍵。規則：
  - Windows 與 Linux 用 Ctrl 與 Alt，macOS 一律用 Command（標示為 ⌘）。macOS 按住 Option 是用來輸入特殊字元與全形字的，不可拿來當快捷鍵。
  - 行事曆自己的快捷鍵（T、J、K、C 與復原）是 `matchCalendarShortcut()`，由 `CalendarPage` 執行；正在輸入文字、開著對話框或選單、拖曳中都不作用。
  - 只有登入後才換頁或儲存；開著對話框時都不作用，但仍攔下瀏覽器內建的動作（尋找列、存檔、重新載入）。
- 紀錄範本存在資料庫的 `record_templates`（後端 `templates.rs`）。管理在設定頁「紀錄範本」（`TemplateSettings.svelte`，改了就存），撰寫頁的「範本」按鈕可以套用或存為範本（`SaveTemplateDialog.svelte`），規則在 `src/lib/case/recordTemplates.ts`（只做計算，有測試）。存為範本時，內容若出現個案的姓名或代號會先提醒。預設的範本只在新增紀錄時帶入，不影響已有的紀錄。
- 個案狀態可以在個案頁的狀態標籤、個案清單與側欄的右鍵選單直接修改（`src/lib/case/caseActions.svelte.ts`，後端 `case_status.rs` 只改狀態與結案日期）。改為結案時，結案日期空白才填入今天。
- 撰寫紀錄時附加的檔案，儲存紀錄後才加入並歸屬於那一筆；草稿只記住檔案位置。
- 設定頁的新畫面在 `src/lib/settings/`：每個分類由幾個 `SettingsPane`（標題加幾列）組成，一列用 `SettingRow`（左邊名稱與說明，右邊控制項）。設定改了就存，沒有「儲存」按鈕，存不了時在上方說明、控制項回到原本的值。一次改掉許多設定的按鈕（例如表單欄位的「快速套用」），操作訊息附「復原」。表單欄位的分類與快速套用的內容在 `settings/formFields.ts`，新增個案欄位時要一併加上。跟著資料庫走的設定在後端 `preferences.rs`（存在 `app_meta`），前端從 `src/lib/preferences.svelte.ts` 讀寫。開啟程式後先顯示哪一頁由 `AppShell` 在登入後決定，「上次離開的畫面」記在這台電腦（`settings/startPage.ts`）。
- 備份與還原在 `src/lib/settings/`：`BackupSettings`（設定頁）、`BackupDialog`（立即備份）、`RestoreDialog`（還原，登入前「找不到資料庫」也用它），關閉程式時的備份畫面是 `src/lib/shell/ClosingBackup.svelte`。前端只送使用者能選的項目，時間紀錄由後端自己記。規則：
  - 程式不在 `.tndb` 旁邊建立任何資料夾。表單欄位的設定存在資料庫裡（`preferences.rs`）；備份設定存在這台電腦的程式資料夾（`databases.json`，後端 `device_settings.rs`），每個資料庫各一份，以檔案位置與識別碼辨認。
  - 沒有選過備份位置時（`backup_dir` 是 null），備份放在這台電腦的隱藏資料夾：Windows 是 `%USERPROFILE%\.theranotes\backups`，macOS 是 `~/Library/Application Support/TheraNotes Backups`，每個資料庫一個子資料夾。不放在程式資料夾（AppData），因為解除安裝時勾選刪除資料，或移除 Microsoft Store 版時會一併刪掉。位置由 `main.rs` 的 `default_backup_root` 決定。
  - 選過位置時，備份放在所選資料夾底下的 `backups/`。所選的資料夾不存在時回報 `BACKUP_FOLDER_MISSING`，不會自己建立，以免外接磁碟沒接時備份到別處。
  - 舊版在 `.tndb` 旁的 `system/`：登入時把設定移到新的位置，讀回來確認無誤才刪除程式自己建立的檔案（`legacy_settings.rs`）。資料夾裡還有 1.x 的 `.db` 時先保留，舊版程式可能還在用。舊的 `backups/` 完全不動，設定頁會說明還有幾份、在哪裡。
  - 還原時檔案視窗先打開備份所在的資料夾（`restore_start_folder`）。
  - 備份期間不擋住其他操作：先整份複製，再與資料庫逐位元組比對，中途有人寫入就重來，試過三次才擋住寫入（`tndb/convert.rs` 的 `copy_open_database`）。備份、匯出、還原、修改密碼一次只進行一項（`main.rs` 的 `WHOLE_FILE_WORK`）。
  - 自動備份失敗會記在設定裡，今日頁與設定頁都會說明；下一次自動或手動備份成功後清除。
  - 還原（`restore.rs`）先檢查檔案、備份目前的資料，再把備份複製到資料庫旁邊並比對內容，最後才換掉資料庫檔案。任何一步失敗，目前的資料都不變。
  - 還原前的資料存成 `TheraNotes_before_restore_…`，不算在保留份數內，也不會自動清理。備份資料夾無法使用時改放在資料庫旁，並告訴使用者位置。
  - 登入前看不到備份的內容。登入失敗後，登入畫面會多出「由備份還原」，所以還原了密碼不同或損毀的備份，仍可換回還原前的資料。
  - 變更資料庫位置：先複製並比對（`relocate.rs`），成功才改設定、關閉連線；失敗時不在新位置留下檔案，目前的資料庫照常使用。
  - 不能做到一半的工作（備份、匯出、還原、修改密碼、變更資料庫位置、加入附件）用 `src/lib/shell/closeGuard.ts` 的 `withoutClosing()` 包起來，期間不接受關閉視窗。在背景進行、畫面上看不出來的（加入附件），第二個參數給一句說明，按關閉時會顯示。
  - macOS 按 Command+Q 不會經過關閉視窗，「每次關閉時」的備份改在程式結束的事件裡執行（沒有畫面）。
  - 好幾個資料庫可以選同一個備份資料夾，清理舊備份只算同一個資料庫的（`convert.rs` 的 `database_id`）。還原的備份來自另一個資料庫時會說明。
  - 同一個資料庫有複本時（識別碼相同、兩個檔案都在），兩者的備份分辨不出屬於哪一個。無法確定原檔還在不在時（外接磁碟沒接，或搬到另一個磁碟）也當成有複本，寧可多留幾份備份，也不清掉另一個檔案的。每個檔案建立過的備份記在 `created`，這時只清理自己建立的（`device_settings.rs` 的 `has_copy`）。1.x 的 `.db` 升級後留在旁邊的原檔不算複本。
  - 自動備份的頻率與份數也存一份在資料庫裡（`preferences.rs` 的 `backup.schedule`）。資料庫啟用過自動備份、但這台電腦還沒決定時（換了電腦或重新安裝），今日頁會說明並提供「啟用自動備份」與「這台電腦不備份」。不自動啟用：在借來的電腦上開啟時，不能不聲不響地留下一份。
  - `databases.json` 讀不到時不當成沒有設定，也不寫入；內容讀不懂時改名為 `databases.json.damaged` 留著，再重新開始。
  - 備份與記下結果要在同一次 `begin_whole_file_work()` 裡完成，中途才不會換成另一個資料庫。
  - 還原時資料庫所在的資料夾已不在：尚未登入且預設的資料夾沒有資料庫時改放在那裡，還原前先說明（`restore.rs` 的 `destination`）。
- 從檔案總管或 Finder 對 `.tndb` 點兩下：`src/lib/shell/OpenedFile.svelte` 處理，後端在 `src-tauri/src/open_file.rs`（判斷檔案能不能直接使用）與 `main.rs` 的 `take_opened_file`。
  - 還沒登入時直接改用那個檔案，已登入時先詢問。解鎖與升級（`authFlow.occupied`）、還原碼等只顯示一次的內容還在畫面上（`holdScreen()`）、`withoutClosing()` 的工作進行時先等。
  - 改用之後，資料庫位置就是那個檔案，資料夾與檔名都記在設定裡。所以備份檔改用還原，暫存資料夾裡的檔案（例如直接從壓縮檔開啟）與不能寫入的檔案不開啟，並說明原因。
  - 那個資料庫還沒有備份設定時，沿用原本資料庫的選擇。表單欄位的設定跟著資料庫走。
  - 選過的資料夾或檔案不在時顯示「找不到資料庫」，不改用預設位置的另一個資料庫（`convert.rs` 的 `saved_path`）。1.x 的設定沒有檔名，登入成功後補記。 預設的資料夾裡另有資料庫時，在同一個畫面列出位置與最後修改時間，由使用者決定（1.x 會不加說明地改用那裡）。
  - 同時只開一個 TheraNotes（single-instance plugin），再次啟動時把檔案交給已開著的那一個。
  - 檔案類型的登記在 `tauri.conf.json` 的 `fileAssociations`（Windows 安裝檔、macOS）與 `packaging/msix/AppxManifest.template.xml`（Microsoft Store），兩處要一致。
- 介面縮放、紀錄內文字級、減少動態效果記在這台電腦（`src/lib/appearance/display.svelte.ts`，登入前的畫面也套用），日期格式跟著資料庫。縮放用 webview 本身的縮放（後端指令 `set_interface_zoom`），macOS 11 以前不支援時改用 CSS 縮放。顯示諮商紀錄內文的地方，字級寫成 `calc(原本的字級 + var(--record-text-step))`。程式捲動畫面時用 `scrollBehavior()`，開了減少動態效果就不做平滑捲動。
- 畫面上年月日都寫出來的日期用 `formatYmd()`，依設定頁的日期格式（2026-12-19、2026/12/19、115/12/19）。日期欄位一律用 `DateField`，不用系統內建的 `type="date"`。
- 「一週」從設定的每週起始日（週一或週日）算起：要找某天所在那一週用 `today/schedule.ts` 的 `startOfWeek()`，不要自己寫死週一；固定時段（`recurr_day_of_week`，1 是週一、7 是週日）在某一週的日期用 `weekdayDate()`，星期按鈕的排列用 `weekdaysInOrder()`。個案每週一筆的調整也以這一週為單位，所以改到週日或從週日改出的改期，換起始日後會歸到相鄰的一週，設定頁會提醒使用者確認。
- 操作導覽在 `src/lib/tour/`：步驟與要標示的項目寫在 `steps.ts`，說明卡片的位置由 `layout.ts` 計算，`Tour.svelte` 負責顯示。規則：
  - 要標示的項目加上 `data-tour="名稱"`，並等內容讀取完才加；導覽會等它出現才換到下一步，最多等兩秒。只標示沒有資料時也存在的項目，第一次使用時才看得到。
  - 登入後第一次自動出現，等其他視窗都關閉才顯示。看完或略過都算看過（`localStorage` 的 `theranotes.tour2Seen`）。
  - 可由設定「一般」、關於、今日頁（沒有個案時）與 F1 視窗重新觀看，這時直接從第一步開始。
  - 移動或改名這些項目、調整側欄時，同時檢查導覽的六個步驟。

## 登入前的畫面（`src/lib/auth/`）

還沒解鎖資料庫時，`+layout.svelte` 顯示 `AuthScreen.svelte`，由它決定要顯示哪一個畫面：

| 畫面 | 元件 | 畫布 |
| --- | --- | --- |
| 首次設定（歡迎、資料庫位置、設定密碼） | `SetupWizard.svelte` | A20、A21、A22 |
| 登入 | `LoginForm.svelte` | A8 |
| 找不到資料庫 | `DatabaseNotFound.svelte` | A23 |
| 以還原碼重設密碼 | `RecoverCodeStep.svelte`、`RecoverPasswordStep.svelte` | A30、A55、A48 |
| 保存還原碼 | `SaveRecoveryCode.svelte` | A25、A31 |

- 外框用 `AuthLayout.svelte`，共用的文字樣式在 `auth.css`。密碼欄位用 `PasswordField.svelte`（顯示／隱藏、強度條）。
- 還原碼本體（複製、下載文字檔、列印、勾選已保存）是 `RecoveryCodePanel.svelte`，設定頁的修改密碼與重新產生還原碼對話框（`src/lib/settings/`）也用它。
- 還原碼只在發放當下顯示一次，前端不保存。複製後由後端在 60 秒後清除剪貼簿（仍是還原碼時才清）；下載文字檔的預設位置由後端決定，會避開資料庫所在的資料夾。
- 還沒有還原碼的資料庫（例如由 1.6.x 升級的）在登入後會先發放一組，保存後才進入程式。
- 檔案在但沒有內容（0 位元組，或只有檔頭）時，SQLite 會當成新的資料庫，任何密碼都能開啟。登入時先擋下（`DATABASE_EMPTY`），登入畫面說明原因並提供「由備份還原」；在首次設定選「全新開始」才會在原位置建立新的。
- 後端以代碼回報可預期的錯誤（`WRONG_PASSWORD`、`RECOVERY_CODE_INCORRECT`、`DB_FILE_NOT_FOUND`、`DATABASE_EMPTY`、`UPGRADE_CONFIRMATION_REQUIRED`），文字由前端依語言顯示。解鎖失敗時回傳 `{ code, kept, detail }`（`unlockFailure.ts`）。

### 從舊版升級

1. 密碼正確、資料庫需要升級時，`UpgradeDialog.svelte` 先詢問，確認後才升級。升級在背景執行，期間不能關閉視窗。
2. 沒有完成時（`UPGRADE_FAILED`、`UPGRADE_DISK_FULL`）留在同一個對話框說明，並可再試一次。資料一律維持升級前的樣子：
   - 1.x 的 `.db`：轉換與升級都在 `TheraNotes.upgrading.tndb` 進行，全部完成才改名成 `TheraNotes.tndb`。中途失敗、斷電或被強制關閉時，下次開啟的仍是原本的 `.db`，也仍可用舊版開啟。
   - `.tndb`：結構在同一個交易裡退回。升級前的備份放在預設的備份位置（隱藏資料夾），放不進去時才放在資料庫旁邊。
3. 進入程式後，`src/lib/shell/LegacyAttachmentMove.svelte` 把 1.x 的附件移入資料庫（畫布 A52）。不到 0.3 秒就做完時不顯示進度。
4. 移入後以 `LegacyCleanupDialog.svelte` 詢問舊檔案的去留（A51）。選「先保留」後不再詢問，程式與原檔不再有關聯；之後仍可在設定頁清除。
5. 有檔案沒有移入（找不到或無法讀取）時一併說明。每次登入都會再試一次，但數量沒有變多就不再說。

## 樣式

- `src/lib/design/tokens.css`、`src/lib/design/theranotes.css` 從設計系統整份複製，**請勿手改**。設計系統更新時整份覆蓋；`theranotes.css` 要再拿掉開頭載入 Google Fonts 的 `@import`（程式的內容安全政策不允許連外，字型改用系統內建的中文字型）。這兩個檔案不經 Prettier 排版，保持與設計系統一致。
- 新畫面用設計系統的 `tn-` 類別與 tokens 變數（`var(--ink)`、`var(--space-4)`、`var(--text-h2)` 等），版面寫在元件自己的 `<style>` 裡。顏色、字級、間距不要寫死數值，從 tokens 取。
- **Tailwind**：只留給 1.x 的舊畫面。新畫面不用 Tailwind 類別；舊畫面全部換掉後（#75 前後）移除 Tailwind 與 `tailwind.config.js`。
  Tailwind 仍會掃描所有 `.svelte` 檔，所以新元件的類別名稱不可與 Tailwind 的類別同名（例如 `fixed`、`hidden`、`block`、`flex`、`grid`、`border`），否則會被套上 Tailwind 的樣式。取名時加上前綴，例如 `swatch-fixed`。
- 能復原的操作（釘選、群組、隱藏待補紀錄、改期）完成後，操作訊息附「復原」。復原要寫回原本的狀態，不是做一次相反的操作：釘選與群組用後端的 `case_sidebar_spot` 記下原本的位置，再以 `restore_case_sidebar_spot` 放回。畫面上只留最新一個「復原」，做了別的操作後不能再用舊的。
- 草稿用 `src/lib/drafts.ts`：只有真的寫進資料庫才顯示「草稿已自動儲存」，寫不進去時照實說明，並留著內容下次再試。離開表單時呼叫 `finish()`；關閉視窗前由 `ClosingBackup` 呼叫 `flushDrafts()`，存不進去就先不關閉，說明後再關閉一次才關閉。改回原本的內容時不留草稿。每次輸入也會先交給後端留在記憶體（`keep_draft`），程式不經過關閉視窗就結束時（macOS 從 Dock 結束、登出），由後端補寫。macOS 的選單列在 `src-tauri/src/app_menu.rs`，「結束」是關閉主視窗。
- 姓名、標題、代號可能很長，也可能是沒有空格的英文。放在彈性排列（flex）裡的文字要加 `min-width: 0`，再選擇折行（`overflow-wrap: anywhere`）或截短（省略號），不可超出版面或蓋住旁邊的內容。
- 需要等待的地方一律用 `<Loader>`；介面文字不用警示色嚇人，紅色（`danger`）只用於無法復原的動作。

## 共用元件（`src/lib/ui/`）

| 元件 | 用途 |
| --- | --- |
| `Button` | 按鈕。`variant`：`default`、`primary`（一個畫面最多一個）、`ghost`、`danger`（只用於無法復原的動作）；`size="lg"`；給 `href` 變成外觀相同的連結。預設 `type="button"`，不會誤送出表單。 |
| `TextField` | 標籤加輸入框。`hint` 是說明，`error` 是錯誤訊息（輸入框會標成無效並由螢幕閱讀器念出）。`bind:value`。 |
| `DateField` | 日期欄位，用法與 `TextField` 相同，`bind:value` 一律是 `YYYY-MM-DD`。依設定的日期格式顯示，也認得其他寫法（民國年、不同分隔、連著打）；右邊的按鈕開月曆。打了無法辨識的日期時 value 維持原本的值，表單儲存前要用 `dateGrid.ts` 的 `firstInvalidDate()` 擋下。 |
| `TimeField` | 時間欄位，`bind:value` 是 `14:00` 的寫法，沒填是空字串。不要直接用 `<input type="time">`：Mac 的 WebKit 在注音輸入法下打不進數字，打得快時還會變成別的時間。Windows 用內建的時間欄位；Mac 與 Linux 用自己做的「時」「分」兩格，數字連續打即可（1550 是 15:50，930 是 09:30），打字規則在 `timeInput.ts`（只做計算，有測試）。 |
| `isInputMethodKey()` | 處理 Enter 與 Esc 的輸入框，一律先用它（`composing.ts`）排除輸入法在用的按鍵。Mac 會先結束組字才送出按鍵，只看 `isComposing` 與 229 不夠。 |
| `Dialog` | 對話框，用瀏覽器內建的 `<dialog>`：開啟時背景不能操作，按 Esc 關閉（用輸入法組字時，Esc 只取消組字）。沒有標題的進行中畫面用 `label` 給螢幕閱讀器名稱。開著時全域快捷鍵不作用。刪除這類無法復原的確認用 `role="alertdialog"`，點背景不會關閉。按鈕放在 `actions`，取消在左、主要動作在右。 |
| `showToast()`、`Toaster` | 操作完成的訊息（畫布 A44）：右下角出現，數秒後或點畫面其他地方時消失。可以反悔的操作傳 `action: { label: '復原', run }`。`Toaster` 已放在外框，任何地方呼叫 `showToast()` 即可。 |
| `showProblem()` | 操作失敗、而畫面上沒有合適的位置放 `Alert` 時用（例如側欄排序、釘選）：右下角出現，留到使用者關閉。標題寫明哪件事沒有完成，不要只寫「無法儲存」。標題相同的只留最新一則；再做一次同樣的操作前先呼叫 `dismissProblem(標題)`。有對話框開著時，失敗訊息要放在對話框裡，右下角會被蓋住。失敗不用 `showToast()`，因為它會自己消失。 |
| `Alert` | 留在畫面上直到關閉的提示。操作失敗用 `tone="danger"`：標題寫結果，內文寫下一步，`actions` 放可以接著做的按鈕。 |
| `Loader` | 等待圖示（TheraNotes 標誌的鎖頭打開、鑰匙孔轉一圈）。`label` 寫正在做什麼；`size` 為 `sm`、`md`、`lg`；`inline` 讓文字放右邊。 |
| `DeleteButton` | 圓形的刪除鈕，只用在無法復原的動作；`label` 是給螢幕閱讀器的說明。 |
| `PathField` | 檔案或資料夾的路徑：可以直接輸入，也可以按「瀏覽」（`onbrowse` 裡開系統的檔案視窗）。 |
| `ProgressBar` | 進度條，`value` 是 0 到 100，沒給時表示不知道進度。放在 `Loader` 下方。 |
| `toggleMenu()`、`contextMenu()` | 選單，內容是一份 `{ heading, items }`，全程式共用 `MenuHost`（已放在外框）。按鈕用 `onclick={(event) => toggleMenu(event.currentTarget, 內容)}`；右鍵選單用 `oncontextmenu={contextMenu(() => 內容)}`，鍵盤的選單鍵與 Shift F10 也會開啟。項目可以有下一層、勾選、停用與按鍵提示。開啟時焦點在第一項，方向鍵移動，Esc 或 Tab 關閉，之後焦點回到原本的地方。右鍵選單裡的功能，在畫面上也要有另一個入口。輸入框維持系統的選單。 |
| `trackDrag()` | 拖曳的共同部分（`pointerDrag.ts`）：移動超過一小段距離才算拖曳，按 Esc 或切換視窗時取消，放開後不會觸發點選。用指標事件自己做，因為 Tauri 在 Windows 會攔下瀏覽器內建的拖放。拖曳途中換頁也算取消。每個拖曳都要另外有按鈕、選單或鍵盤的做法。 |
| `ColumnResizer` | 拖曳欄位的邊緣調整寬度，點兩下恢復；鍵盤用左右鍵。各欄的原本寬度、上下限與其他內容至少要留多寬都在 `columnWidths.svelte.ts`，寬度記在這台電腦。視窗變窄時欄位自動縮回，但不會比原本的寬度更窄；設了 `floor` 的欄位可以再縮到那個寬度。 |

```svelte
<script lang="ts">
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import { showToast } from '#lib/ui/toast.svelte.ts';
  import { t } from '#lib/i18n/index.svelte.ts';

  let confirming = $state(false);

  async function remove() {
    confirming = false;
    await deleteNote();
    showToast(t('note.deleted'));
  }
</script>

<Button variant="danger" onclick={() => (confirming = true)}>{t('note.delete')}</Button>

<Dialog bind:open={confirming} role="alertdialog" title={t('note.deleteConfirm.title')}>
  <p>{t('note.deleteConfirm.body')}</p>
  {#snippet actions()}
    <Button onclick={() => (confirming = false)}>{t('common.cancel')}</Button>
    <Button variant="danger" onclick={remove}>{t('note.deleteConfirm.action')}</Button>
  {/snippet}
</Dialog>
```

介面文字一律來自字串檔，寫法見 [I18N.md](I18N.md)。

## 無障礙

新增或修改畫面時檢查以下幾點（2.0 beta 前以 axe-core 與鍵盤走過所有畫面，見 #83）：

- 每一頁有一個 `<main>` 與一個 `<h1>`；標題依層級往下，不跳級。畫布上沒有標題的頁面（撰寫紀錄）用 `tn-sr-only` 的 `<h1>`。
- 所有功能只用鍵盤也能完成。需要拖曳的操作另外提供選單、按鈕或鍵盤的做法，例如釘選與群組裡個案的先後，右鍵選單有「上移」「下移」。
- 焦點要看得見；視窗或選單關閉後，焦點回到原本的按鈕。
- 換到下一個畫面而按下的按鈕已消失時（首次設定的各步驟、保存還原碼），焦點移到新畫面的標題或第一個欄位，不要掉回 `<body>`。送出後有欄位不正確時，焦點移到第一個不正確的欄位。
- 有文字的按鈕另外加 `aria-label` 時，開頭要包含畫面上看得到的文字，用語音操作的人才能照著念。
- 文字與底色的對比至少 4.5:1：次要文字用 `--ink-muted`，不要再加 `opacity` 變淡。
- 狀態不能只靠顏色區分，要有文字（例如「改期」「請假」）。
- 視窗較窄或介面放大時不可蓋住內容或讓按鈕跑出畫面。

## English summary

- After sign-in, `src/routes/+layout.svelte` wraps every page in `AppShell` (sidebar on the left, the page on the right). Pages are chosen from the part of the URL after `#` (SvelteKit hash routing), so Tauri only serves `index.html`.
- Routes: `#/` Today, `#/cases`, `#/cases/<id>`, `#/calendar`, `#/settings/<general|appearance|sidebar|form|templates|backup|shortcuts>`, `#/about`. Most of them still show the 1.x screens until the screen issues (#66 to #75) replace them. The app opens on Today; its schedule logic lives in `src/lib/today/schedule.ts`.
- Before sign-in, `src/lib/auth/AuthScreen.svelte` shows first-run setup, sign-in, database-not-found, password reset by recovery code, and the save-recovery-code screen. The recovery code is shown once and never stored by the frontend; the clipboard is cleared 60 seconds after copying, and the text-file download never defaults to the database folder.
- The client page lives in `src/lib/case/`: `CasePage` (header and four tabs), `RecordList`, `RecordEditor` (writing on the left, earlier records on the right, on its own route `#/cases/<id>/records/new` or `/<record>`), and `FieldPanel`. Field grouping, masking and ordering rules are pure functions in `caseView.ts`. `CaseForm` (`#/cases/new`) only adds clients, with its rules in `caseForm.ts`. Existing clients are edited in place: each value is a `CaseValue`, `caseEdit.svelte.ts` holds what is being edited, and `src-tauri/src/case_edit.rs` writes only the changed fields and returns the previous values for undo. Which fields a client shows is the default from Settings plus that client's own choices (`FieldChooser`, `caseFields.ts`, the `case_fields` table). Exporting is `ExportDialog` with its rules in `exportRecords.ts`; the files are written by `src-tauri/src/export.rs`. Attachments are `AttachmentsTab`, `AttachmentViewer`, `AttachmentPreview` and `DeleteAttachmentDialog`, with rules in `attachments.ts` and storage in `src-tauri/src/attachments.rs`: the `attachments` table is the source of truth, any number per client, and only the genogram field still holds a reference. Upload progress lives outside the tab (`uploads.svelte.ts`) so that switching clients never sends a file to the wrong one. Previews stay in memory; other types are extracted read-only and cleared on exit and on the next start. PDFs are drawn by pdf.js (`src/lib/pdf/`, assets copied by `vite-pdf-assets.js`) without WebAssembly. The client list (`ClientList`, rules in `clientList.ts`) is placed beside the client page by `src/routes/cases/+layout.svelte` and stays beside it down to 761px. The sidebar and the list can be collapsed (`src/lib/shell/panes.svelte.ts`): the sidebar becomes a row of icons at 1180px and below, and below 761px both are collapsed and open over the page. Pinned clients, custom groups and recently opened clients live in `src/lib/shell/SidebarGroups.svelte` with state in `sidebarData.svelte.ts` and storage in `src-tauri/src/sidebar.rs`. Name pure-logic tests `name.logic.test.ts` so they never differ from a component test only by letter case.
- The About page (`#/about`) lives in `src/lib/about/` with the third-party notices dialog (it renders `docs/THIRD_PARTY_NOTICES.md`) and the sponsorship prompt: a heart button that appears after 20 records and stays until its dialog has been opened and closed once. The version number is read from `package.json`.
- Regular slots repeat weekly or fortnightly (`recurr_interval_weeks`, `recurr_anchor_date`). Always ask `fixedSlotDate()` in `today/schedule.ts` whether a week has the session.
- Record tags (`sessions.session_tags`) use the same `#tag` format as client tags; read and write them with `tagUtils.ts`. They are left out of exports except the copy kept before a client is deleted.
- Ctrl F searches clients, every record (private notes included), calendar events and actions; the client list's own box only finds clients. Records and events can also be found by date and time (`src/lib/calendar/whenQuery.ts` reads the wording). Records are matched in `src-tauri/src/search.rs` without an index, and the search text is never logged.
- Keyboard shortcuts are defined once in `src/lib/shortcuts.ts`; the settings page, the F1 window, the key hints on screen and the key matching all read it. Windows and Linux use Ctrl and Alt; macOS uses Command only, because Option is how special and full-width characters are typed there.
- Accessibility: one `<main>` and one `<h1>` per page, no skipped heading levels, everything reachable by keyboard (menus go through `toggleMenu()` and `contextMenu()`, and every drag has another way to do the same thing, except reordering clients inside a group), focus returns to the opener, accessible names start with the visible text, text contrast of at least 4.5:1, and state is never shown by colour alone.
- Dragging uses pointer events through `trackDrag()` (`src/lib/ui/pointerDrag.ts`), because Tauri intercepts the browser's own drag and drop on Windows. On the calendar, `drag.ts` turns a drag into a time and `repeat.ts` handles repeating events: a single changed occurrence is stored in `event_exceptions`, and `update_event` replaces the whole list. Side columns are resized with `ColumnResizer`; their widths live in `columnWidths.svelte.ts` and are kept on this computer.
- Record templates live in the `record_templates` table (`src-tauri/src/templates.rs`). They are managed in Settings and applied or saved from the record editor; rules are in `src/lib/case/recordTemplates.ts`.
- The guided tour lives in `src/lib/tour/`. Steps point at elements marked with `data-tour`; add the attribute only once the content has loaded, and check all six steps when moving or renaming those elements.
- Undo writes the previous state back instead of doing the opposite action. Drafts are reported as saved only when they really reached the database, and they are written before the window closes; if that fails, the first attempt to close is refused with an explanation.
- Build links with `resolve()` from `$app/paths` (lint enforces it), and navigate from code with the helpers in `src/lib/navigation.ts`. Route parameter matchers live in `src/params.ts`.
- `src/lib/design/` is copied verbatim from the TheraNotes design system. Do not edit it by hand; overwrite it when the design system changes and drop the Google Fonts `@import` from `theranotes.css` (the content security policy blocks remote fonts). Prettier skips this folder.
- New screens use the design system's `tn-` classes and token variables, with layout in the component's own `<style>`. Tailwind stays only for the 1.x screens and will be removed once they are all replaced.
- Shared components in `src/lib/ui/`: `Button`, `TextField`, `DateField` (shows dates in the format chosen in settings; never use `type="date"`; check forms with `firstInvalidDate()` before saving), `Dialog` (native `<dialog>`; use `role="alertdialog"` for irreversible confirmations), `showToast()` with `Toaster` (finished actions only; it disappears by itself), `showProblem()` (a failure with no better place on the page; stays until closed and names the action that failed), `Alert` (stays until dismissed; use `tone="danger"` for failures with a next step), `Loader` (use it wherever the user waits), and `DeleteButton` (the round delete button for irreversible actions).
