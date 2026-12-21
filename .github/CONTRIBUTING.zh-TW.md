# 貢獻指南

> English version: [CONTRIBUTING.md](CONTRIBUTING.md)

感謝您有興趣參與 TheraNotes！TheraNotes 是為心理健康從業人員打造的本機優先諮商紀錄系統。不論是回報問題、提出想法、改善文件或貢獻程式碼，我們都很歡迎。

參與本專案即表示您同意遵守[行為準則](CODE_OF_CONDUCT.zh-TW.md)。

## ⚠️ 絕對不要提交真實個案資料

TheraNotes 處理的是高度敏感的心理治療資料。請不要在 Issue、Pull Request、Discussions、截圖、日誌、測試資料或資料庫檔案中放入任何真實個案資料或可識別個人的資訊。需要示範資料時，請使用虛構內容。

## 參與的方式

| 我想要…… | 請到 |
| --- | --- |
| 詢問使用問題、分享想法、一般討論 | [GitHub Discussions](https://github.com/theranotes-dev/TheraNotes/discussions) |
| 回報錯誤 | [Issue：問題回報](https://github.com/theranotes-dev/TheraNotes/issues/new?template=bug_report.yml) |
| 提出功能需求 | [Issue：功能需求](https://github.com/theranotes-dev/TheraNotes/issues/new?template=feature_request.yml) |
| 回報安全性漏洞 | 請勿公開回報，請寄信到 [contact@theranotes.net](mailto:contact@theranotes.net) |

第一次貢獻的話，可以從標有 [`good first issue`](https://github.com/theranotes-dev/TheraNotes/labels/good%20first%20issue) 的 Issue 開始。

較大的變更，例如新功能、資料庫結構或架構調整，請先開 Issue 或 Discussion 討論，確認方向後再動手，避免白費力氣。

## 開發環境

TheraNotes 使用 [Tauri 2](https://tauri.app/)（Rust）搭配 [SvelteKit](https://svelte.dev/)（Svelte 5、TypeScript）與 Tailwind CSS。

需要先安裝：

- [Node.js](https://nodejs.org/) 20 以上
- [Rust](https://www.rust-lang.org/tools/install) stable
- 您的作業系統所需的 [Tauri 系統相依套件](https://tauri.app/start/prerequisites/)

```bash
git clone https://github.com/<您的帳號>/TheraNotes.git
cd TheraNotes
npm install
npm run tauri dev    # 啟動開發版應用程式
npm run check        # 型別檢查
```

開 Pull Request 之前，請先在本機跑一次 CI 會跑的檢查。`CI passed` 這項檢查通過，PR 才能合併。

```bash
npm run check                                  # 型別檢查
npm run lint                                   # 前端靜態檢查（ESLint）
npm run format                                 # 格式化前端程式碼（Prettier）
npm test                                       # 執行前端測試（Vitest）
cd src-tauri
cargo fmt                                      # 格式化 Rust 程式碼
cargo clippy --all-targets -- -D warnings      # Rust 靜態檢查
cargo test                                     # 執行測試
```

部分 Rust 測試（資料庫寫入中途強制結束、大附件）預設只跑較小的次數與資料量。要更徹底時，可設定 `TNDB_CRASH_ITERS`（每項次數，預設 6）與 `THERANOTES_ATTACHMENT_TEST_MB`（總量，預設 256），或在 Actions 頁面手動執行 **CI** 並勾選 **thorough-tests**，它會在三個平台以 100 次與 1024 MB 執行。發布前請執行一次。

新畫面的文字一律來自字串檔，不直接寫在元件裡，寫法見 [docs/I18N.md](../docs/I18N.md)。

新畫面照設計畫布做，使用設計系統的元件；Tailwind 只留給 1.x 的舊畫面。外框、頁面與共用元件的寫法見 [docs/UI.md](../docs/UI.md)。

前端測試放在被測的檔案旁邊，檔名為 `*.test.ts`。`src/lib/utils/tagUtils.test.ts` 是純函式的範例，`src/lib/components/Tab.test.ts` 是元件的範例。測試請使用假資料。

ESLint 會把現有畫面裡既有的一些問題列為警告，不會擋下 PR，但請不要新增。

版本號由 release-please 更新，請不要手動修改。

## 提交 Pull Request 的流程

### 要開到哪個分支

| 分支 | 用途 | PR 開到這裡的情況 |
| --- | --- | --- |
| `main` | 目前的正式版（1.6.x） | 修正現行版本的錯誤、文件、CI |
| `next` | 2.0 的開發分支，發布 `2.0.0-alpha.N`、`2.0.0-beta.N` 預發布版 | 2.0 的功能與介面，也就是里程碑為 2.0.0-alpha、2.0.0-beta、2.0.0 的 Issue |

拿不準時，在 Issue 裡問一聲即可。下面步驟中的 `main`，做 2.0 的工作時請換成 `next`。

### 步驟

1. Fork 本倉庫，從 `main` 建立分支，例如 `fix/calendar-refresh`。
2. 完成變更並在本機測試。
3. 每個 commit 都加上簽署（見下方 DCO），commit 訊息遵循 Conventional Commits。
4. 推送到您的 fork 並對 `main` 開 Pull Request，依範本填寫說明。
5. 自動檢查通過且維護者核准後，就會合併。

請讓每個 PR 只處理一件事，這樣比較容易審查。

### Commit 訊息與 PR 標題：Conventional Commits

我們採用 [Conventional Commits](https://www.conventionalcommits.org/zh-hant/v1.0.0/) 格式，並用它自動產生 CHANGELOG 與版本號。

```
<類型>(<可省略的範圍>): <簡短描述>
```

| 類型 | 用途 | 對版本的影響 |
| --- | --- | --- |
| `feat` | 新功能 | 次版號（1.6.6 變 1.7.0） |
| `fix` | 錯誤修正 | 修訂號（1.6.6 變 1.6.7） |
| `docs` | 文件 | 無 |
| `refactor` | 重構，不改變行為 | 無 |
| `perf` | 效能改善 | 修訂號 |
| `test` | 測試 | 無 |
| `build`、`ci`、`chore` | 建置、CI、雜項 | 無 |

破壞性變更請在類型後加上 `!`（例如 `feat!: 變更資料庫格式`），或在訊息結尾加上 `BREAKING CHANGE: 說明`。這會提升主版號。

範例：

```
feat(calendar): 新增週檢視
fix: 修正匯出 PDF 時中文字型遺失
docs: 更新安裝說明
```

描述可以用中文或英文。PR 以 squash 方式合併，**PR 標題會成為 `main` 上的 commit 訊息**，所以 PR 標題也必須符合這個格式，CI 會檢查。

### DCO：為 commit 簽署

本專案採用 [Developer Certificate of Origin（DCO）1.1](https://developercertificate.org/)，不需要另外簽署貢獻者授權協議（CLA）。DCO 是一份簡短的聲明，表示您有權利提交這份貢獻，並同意它以本專案的授權條款釋出。

做法是在每個 commit 訊息加上一行 `Signed-off-by`，使用 `-s` 參數即可自動加入：

```bash
git commit -s -m "fix: 修正行事曆未即時更新"
```

產生的訊息結尾會有：

```
Signed-off-by: 您的名字 <you@example.com>
```

名字與 Email 來自您的 git 設定（`git config user.name`、`git config user.email`）。如果不想公開個人信箱，可以使用 GitHub 提供的 `noreply` 信箱。

忘記簽署的話可以這樣補上：

```bash
git commit --amend -s --no-edit          # 只有最後一個 commit
git rebase --signoff main                # 分支上的所有 commit
git push --force-with-lease
```

CI 會檢查 PR 中每個 commit 是否都有簽署。

### 資料庫與資料遷移

使用者的諮商紀錄是 TheraNotes 最重要的東西。任何會改變資料庫結構或資料格式的變更，都必須附上遷移方式，確保舊版資料升級後不會遺失，並在 PR 中說明您如何測試升級過程。

每個資料庫版本都有一份測試資料，CI 會把它們逐一升級到最新版並比對內容。新增遷移時必須補上新版本的測試資料，步驟見 [src-tauri/tests/fixtures/README.md](../src-tauri/tests/fixtures/README.md)。

### 相依套件與 Tauri 版本

Dependabot 每週會開相依套件更新的 PR。Tauri 是例外：`package.json` 裡的 `@tauri-apps/*` 與 `src-tauri/Cargo.toml` 裡的 `tauri`、`tauri-build`、`tauri-plugin-*`，大版本與小版本必須一致，否則 `tauri build` 會直接失敗。兩邊都用 `~` 鎖在同一個小版本，Dependabot 只會更新修補版本。

要升 Tauri 的小版本時，請在同一個 PR 裡兩邊一起做：

```bash
# 1. 把 package.json 與 src-tauri/Cargo.toml 裡的 ~ 版本改成新的小版本
npm install
cd src-tauri && cargo update tauri tauri-build tauri-plugin-shell tauri-plugin-opener tauri-plugin-process tauri-plugin-dialog
# 2. 確認可以建置，並實際開起來測過
npm run tauri build
```

## 版本發布

版本號遵循 [語意化版本（SemVer）](https://semver.org/lang/zh-TW/)。[release-please](https://github.com/googleapis/release-please) 會根據 `main`（正式版）與 `next`（2.0 預發布版）上的 commit 自動開出發布用的 PR，裡面包含更新後的版本號與 CHANGELOG。維護者合併該 PR 後，安裝檔會自動建置並在維護者核可後發布。貢獻者不需要手動修改版本號或 CHANGELOG。完整流程見 [docs/RELEASING.md](../docs/RELEASING.md)。

## 授權

TheraNotes 以 [GNU GPL 第 3 版或任何後續版本](../LICENSE)（SPDX：`GPL-3.0-or-later`）授權釋出。您提交的貢獻也會以相同條款授權。

## 治理

專案的決策方式請見 [GOVERNANCE.md](GOVERNANCE.md)。
