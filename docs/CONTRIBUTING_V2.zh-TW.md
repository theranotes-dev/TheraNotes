# 參與 2.0 開發：貢獻者上手指南

> English version: [CONTRIBUTING_V2.md](CONTRIBUTING_V2.md)

這份指南給想參與 TheraNotes 2.0 的人：2.0 怎麼分工、哪些 Issue 可以認領、怎麼認領，以及動手前要讀哪些設計稿與規範。一般的貢獻流程（分支、Commit 格式、DCO）見[貢獻指南](../.github/CONTRIBUTING.zh-TW.md)。

**請不要在 Issue、PR、截圖或測試資料中放入任何真實個案資料。** 需要示範資料時請用虛構內容。

## 2.0 是什麼

2.0 是整個介面的改版，加上資料保存方式的更新：

- 新介面：左邊側欄（今日、個案、行事曆、設定），開啟程式先看到「今日」。
- 資料庫改成單一加密檔案 `.tndb`，附件與草稿也加密存進資料庫；舊版資料升級時會先自動備份。
- 介面文字改由字串檔提供，之後可以切換繁體中文與英文。

2.0 在 `next` 分支開發，陸續發布 `2.0.0-alpha.N`、`2.0.0-beta.N` 預發布版，完成後發布 `2.0.0`。2.0 的 PR 一律開到 `next`。

## 兩個階段：地基與介面

| 階段 | 里程碑 | 內容 | 誰來做 |
| --- | --- | --- | --- |
| 地基 | [2.0.0-alpha](https://github.com/theranotes-dev/TheraNotes/milestone/1) | 資料庫格式、資料遷移、加密、備份、匯出、多語架構、介面骨架與共用元件 | 已完成，由維護者負責後續修正 |
| 介面 | [2.0.0-beta](https://github.com/theranotes-dev/TheraNotes/milestone/2) | 把每個畫面換成新設計，例如行事曆、設定頁、空白狀態、快捷鍵 | 開放認領 |

地基牽涉到使用者既有的資料，由維護者負責。介面的工作建立在地基之上：資料庫指令、路由、共用元件都已經有了，一個畫面通常只需要動前端。

已經完成的畫面可以當範例：今日頁（#66）、個案頁與寫紀錄（#68）、新增與編輯個案（#69）、登入與首次設定（#76）。

## 認領一個 Issue

1. **找可認領的 Issue**：標有 [`help wanted`](https://github.com/theranotes-dev/TheraNotes/issues?q=is%3Aissue+is%3Aopen+label%3A%22help+wanted%22) 而且還沒有指派人（Assignees 是空的）的 Issue。Issue 開頭寫著「尚未開放認領」的，請先不要開始。
2. **留言認領**：在 Issue 留言說你想做，簡單寫你打算怎麼做；畫面很大時可以提議拆成幾個 PR。
3. **等維護者指派**：維護者把你設為 Assignee 之後再開始，避免兩個人做同一件事。一次認領一個 Issue。
4. **早點開草稿 PR**：開始後一週內開一個 Draft PR 到 `next`，讓大家看得到進度，也方便早點討論方向。
5. **完成後**：把 PR 改成 Ready for review，標題照 Conventional Commits（例如 `feat(calendar): add the week view`），內文寫 `Closes #編號`。
6. **做不完也沒關係**：在 Issue 留言說一聲，維護者會取消指派，讓其他人接手。兩週沒有進度也沒有回覆的話，維護者可能會取消指派。

有疑問就在 Issue 留言，或到 [GitHub Discussions](https://github.com/theranotes-dev/TheraNotes/discussions) 發問。

## 設計稿

2.0 的每個畫面都畫在[介面設計畫布](https://claude.ai/artifact/K4KxTypHCLBHMf3AfXv916)上，每個畫面有編號（例如 A0 側欄、A8 登入）。Issue 與 [docs/UI.md](https://github.com/theranotes-dev/TheraNotes/blob/next/docs/UI.md) 用這些編號指出對應的畫面。

- **畫布上的畫面與文字是維護者核對過的定稿，照著做，不要自行改寫文字。** 覺得哪裡可以更好，在 Issue 提出，確認後再改。
- **現有功能一律保留。** 新介面換的是樣子與操作方式，1.x 能做的事 2.0 都要能做。
- **畫布沒畫到的狀態**（例如錯誤、極端的資料量），沿用現有 1.x 程式的行為，並在 PR 說明裡寫出你的做法。
- 新畫面與現有程式行為不同的地方，寫在各 Issue 的「要做的事」裡。不確定時在 Issue 問。

## 動手前要讀的

這些文件在 `next` 分支：

- [docs/UI.md](https://github.com/theranotes-dev/TheraNotes/blob/next/docs/UI.md)：外框與路由、頁面檔案的位置、共用元件（`Button`、`Dialog`、`showToast()`、`Alert`、`Loader` 等）與設計系統樣式的用法。
- [docs/I18N.md](https://github.com/theranotes-dev/TheraNotes/blob/next/docs/I18N.md)：介面文字一律來自字串檔，以及繁體中文的用字規範（書面語、介面內不稱「你」、不用驚嘆號）。
- [貢獻指南的開發環境](../.github/CONTRIBUTING.zh-TW.md#開發環境)：安裝、執行與 PR 前要跑的檢查。

幾個常被問到的規則：

- 新畫面用設計系統的 `tn-` 類別與 tokens 變數，不用 Tailwind；`src/lib/design/` 的檔案不要手改。
- 文字先加在 `zh-TW.json`。英文可以一起補，但翻譯在發布前會由維護者逐條核對。
- 畫面要能只用鍵盤操作。紅色只用在無法復原的動作。
- 計算規則（篩選、排序、排程）寫成獨立的函式並加測試，測試檔命名為 `名稱.logic.test.ts`。

## 送出 PR 前

- [ ] PR 開到 `next`，標題符合 Conventional Commits，每個 commit 都有 `Signed-off-by`。
- [ ] 跑過 `npm run check`、`npm run lint`、`npm test`；動到 Rust 的話也跑 `cargo clippy` 與 `cargo test`。
- [ ] 畫面與設計畫布一致，文字照畫布。
- [ ] 沒有寫死的介面文字。
- [ ] PR 說明附上畫面截圖，只用虛構資料。
- [ ] 寫出你實際測過的情境，以及沒測到的部分。
