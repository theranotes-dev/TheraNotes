# 發布流程

這份文件給維護者看：發布新版時會發生什麼事、你需要按哪些按鈕，以及出問題時怎麼處理。

## 一眼看完

1. 平常把 PR 合併到 `main`。標題是 `feat:` 或 `fix:` 的變更會累積到「發布 PR」。
2. 想發布時，合併發布 PR。
3. 等大約 20 到 30 分鐘，GitHub 會通知你核可。按下核可，新版就公開了。
4. 到 Partner Center 上傳 MSIX（見 [MICROSOFT_STORE.md](MICROSOFT_STORE.md)）。

在你按下核可之前，使用者看不到任何東西。中間任何一步失敗，都不會留下半成品。

## 每一步發生什麼事

### 發布 PR

[release-please](https://github.com/googleapis/release-please) 會依 `main` 上的 commit 自動開一個標題像 `chore(main): release 1.6.7` 的 PR，並在每次有新的 commit 時更新它。這個 PR 只改版本號與 `CHANGELOG.md`。

- `fix:` 讓修補版號加一（1.6.6 到 1.6.7），`feat:` 讓次版號加一（1.6.6 到 1.7.0），標題帶 `!` 的破壞性變更讓主版號加一。
- `docs:`、`ci:`、`chore:`、`build:`、`refactor:`、`test:` 不會出現在更新日誌，也不會單獨促成發布。

發布 PR 每次更新，都會自動跑一輪完整檢查，並且在 Windows、macOS（Apple 晶片與 Intel）三個平台實際建置安裝檔。`CI passed` 通過，代表這一版在三個平台都建得出來。沒通過就不要合併。

### 合併之後

合併發布 PR 會啟動 [Release Please](https://github.com/theranotes-dev/TheraNotes/actions/workflows/release-please.yml) workflow，依序執行：

1. **建立 tag 與草稿 Release。** 草稿只有維護者看得到。
2. **Build。** 三個平台各自建置安裝檔。任何一個平台失敗，流程就停在這裡。
3. **Checksums, provenance and upload。** 確認三個安裝檔都在，產生 `SHA256SUMS.txt`，簽署來源證明，全部上傳到草稿。
4. **Publish the release。** 這一步會暫停，等你核可。核可後會再核對一次檔案與檢查碼，然後把草稿公開。

### 核可

流程走到最後一步時，GitHub 會寄通知給你，workflow 頁面上方也會出現「Review deployments」按鈕。

1. 打開 [Releases](https://github.com/theranotes-dev/TheraNotes/releases)，點進標示 Draft 的那一版，看一下更新說明與附件（一個 `.exe`、兩個 `.dmg`、一個 `SHA256SUMS.txt`）。
2. 想先試裝的話，直接從草稿下載安裝檔。
3. 回到 workflow 頁面，按 **Review deployments**，勾選 `release`，按 **Approve and deploy**。

想放棄這一版，就按 Reject，然後刪掉草稿 Release 與對應的 tag。

## 出問題時

**發布 PR 的檢查是紅的。**
點進失敗的那一項看原因。通常是 `main` 上最近合併的變更在某個平台建不起來。開 PR 修掉，發布 PR 會自動更新並重跑。

**發布 PR 的檢查一直沒有出現。**
到 [Actions → Release Please](https://github.com/theranotes-dev/TheraNotes/actions/workflows/release-please.yml) 找最近一次執行，看 `Start checks on the release PR` 有沒有成功。也可以到 Actions → CI 按 Run workflow，分支選 `release-please--branches--main`，勾選 full-build。

**合併後 Build 失敗。**
Release 還是草稿，使用者不受影響。如果只是暫時性的問題（例如下載逾時），到那次執行的頁面按 **Re-run failed jobs**。如果是程式碼的問題，刪掉草稿 Release 與 tag，修好後發下一個修補版。

**MSIX 步驟失敗。**
發布時 MSIX 失敗不會擋下安裝檔。處理方式見 [MICROSOFT_STORE.md](MICROSOFT_STORE.md) 的疑難排解。

## 使用者如何驗證下載的檔案

每個 Release 都附有 `SHA256SUMS.txt`，也有 GitHub 的來源證明（artifact attestation），證明安裝檔是由這個倉庫的 workflow 從對應的 commit 建置出來的。

比對檢查碼：

```bash
# macOS / Linux
shasum -a 256 TheraNotes_1.6.7_aarch64.dmg
```

```powershell
# Windows
Get-FileHash .\TheraNotes_1.6.7_x64-setup.exe -Algorithm SHA256
```

輸出的雜湊值應該與 `SHA256SUMS.txt` 裡同一個檔名的那一行相同。

驗證來源證明（需要 [GitHub CLI](https://cli.github.com/)）：

```bash
gh attestation verify TheraNotes_1.6.7_x64-setup.exe --repo theranotes-dev/TheraNotes
```

## 2.0 的預發布版（next 分支）

2.0 在 `next` 分支開發，`main` 繼續維護 1.6.x。兩個分支各有自己的發布 PR，流程相同，差別只有：

- `next` 的發布 PR 標題像 `chore(next): release 2.0.0-alpha.1`，分支是 `release-please--branches--next`。
- 設定檔是 `.github/release-please-config.next.json`。版號維持在 `2.0.0-alpha.N`，每次發布 N 加一。
- 公開時標為 Pre-release，不會取代「Latest」，官網與下載頁的連結不受影響。
- 預發布版不上傳 Microsoft Store。

幾個需要手動處理的時機：

- **第一次發布 alpha 之後**：把 `release-please-config.next.json` 裡的 `"release-as": "2.0.0-alpha.1"` 刪掉，之後才會自動變成 alpha.2、alpha.3。
- **進入 beta**：把 `"prerelease-type"` 改成 `beta`，並暫時加上 `"release-as": "2.0.0-beta.1"`，發布後再刪掉。
- **把 main 的修正帶進 next**：開一個從 `main` 到 `next` 的 PR。版本號相關的檔案（`.github/.release-please-manifest.json`、`package.json`、`package-lock.json`、`src-tauri/Cargo.toml`、`src-tauri/Cargo.lock`、`src-tauri/tauri.conf.json`、`About.svelte` 的版本字串、`CHANGELOG.md`）有衝突時一律保留 `next` 的內容。
- **2.0.0 正式發布**：把 `next` 合併回 `main`，由 `main` 的發布 PR 發出 2.0.0。

Dependabot 只對 `main` 開 PR；2.0 的大版本升級在 `next` 上手動進行。

## 自動化檢查總覽

| Workflow | 什麼時候跑 | 做什麼 |
| --- | --- | --- |
| CI | 每個 PR、每次推送到 `main` 或 `next` | 型別檢查、前端建置、Rust 格式與 clippy、三個平台的測試、版本號一致性、workflow 語法、相依套件審查。全部通過才會有 `CI passed`。 |
| PR checks | 每個 PR | PR 標題符合 Conventional Commits、每個 commit 有 DCO 簽署。 |
| Build | PR 改到建置設定時、發布時 | 建置三個平台的安裝檔與 MSIX。 |
| CodeQL | 每個 PR、每次推送到 `main` 或 `next`、每週一 | 靜態分析，結果在 Security → Code scanning。 |
| Dependency audit | 每週一 | 檢查現有相依套件的已知漏洞，結果彙整在一個固定的 Issue。 |
| Release Please | 每次推送到 `main` 或 `next` | 維護發布 PR；合併後執行上面的發布流程。 |

Dependabot 每週一會為有新版的相依套件開 PR。CI 通過就可以合併；大版本更新可能需要改程式碼，拿不準時先放著。

## 倉庫設定

這些設定在 GitHub 的設定頁，不在程式碼裡。換倉庫或重建時需要重新設定。

- **Rules → Rulesets → main protection**：必要檢查為 `CI passed`、`Conventional PR title`、`DCO sign-off`。目標分支除了預設分支，還要包含 `next`。
- **Rules → Rulesets**：一條保護 `v*` tag 的規則，禁止刪除與改寫。
- **Environments → release**：Required reviewers 設為維護者，不要勾選 Prevent self-review。沒有這個設定，發布會跳過核可直接公開。
- **Code security**：開啟 Dependabot alerts、Dependabot security updates、Secret scanning 與 Push protection。
- **Actions → General**：允許 GitHub Actions 建立 PR（release-please 需要）。
