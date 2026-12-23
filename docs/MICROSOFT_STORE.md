# Microsoft Store 上架流程（MSIX）

TheraNotes 在 Microsoft Store 以 MSIX 套件上架。這份文件說明套件怎麼產生、發布新版時要做什麼，以及哪些設定不能改。

## 發布新版時要做的事

打包已經自動化。合併 release-please 的發布 PR 之後（完整的發布流程見 [RELEASING.md](RELEASING.md)）：

1. 到 GitHub 的 [Actions → Release Please](https://github.com/theranotes-dev/TheraNotes/actions/workflows/release-please.yml)，打開這次發布的執行紀錄，等 **Windows x64** 工作完成。
2. 在頁面下方的 Artifacts 下載 **TheraNotes-msix**，解壓縮後得到 `TheraNotes_x.y.z.0_x64.msix`。
3. 登入 [Partner Center](https://partner.microsoft.com/dashboard)，進入「應用程式與遊戲」→ TheraNotes，建立新的提交（更新）。
4. 在「套件」頁面上傳剛才的 `.msix`。等驗證通過後，可以把舊版套件從這次提交移除。
5. 視需要更新「Store 清單」裡的新功能說明與截圖，然後送出審核。

審核通過後，Store 會自動把新版推送給使用者。

Artifacts 保留 90 天。過期或需要重包時，到 [Actions → CI](https://github.com/theranotes-dev/TheraNotes/actions/workflows/ci.yml) 按 Run workflow，在「Use workflow from」選擇要建置的分支或 tag（例如 `v1.6.7`），勾選 full-build。

## 套件識別資訊

設定在 [`packaging/msix/identity.json`](../packaging/msix/identity.json)，必須與 Partner Center「產品管理 → 產品身分識別」頁面一致。

| 欄位 | 值 |
| --- | --- |
| Package/Identity/Name | `OriLee.TheraNotes` |
| Package/Identity/Publisher | `CN=04B3476B-5A23-418C-8765-04621F3B4D29` |
| Package/Properties/PublisherDisplayName | `Ori_Lee` |
| Package Family Name | `OriLee.TheraNotes_65n49tq14e3e8` |
| Store 產品 ID | `9NMC2R1T4QBX` |

這些值不是機密，任何安裝了 App 的人都能從套件的 manifest 看到。

**請不要更改 Name、Publisher 與 Application Id（`THERANOTES`）。** Name 或 Publisher 一變，Store 會把它當成另一個 App，Partner Center 會拒收；就算收了，使用者的資料也不會跟過去。Application Id 變了，使用者釘選在工作列與開始功能表的捷徑會失效。

打包腳本會用 Publisher 算出 Package Family Name 尾端的 Publisher ID，與 `identity.json` 的 `publisherId` 比對，不一致就中止，避免包出 Store 不收的套件。

## 套件是怎麼產生的

1.6.6 以前的套件是用 MSIX Packaging Tool 把安裝檔轉換出來的，需要在乾淨的環境裡手動操作。現在改成直接把建置好的檔案打包，不經過安裝檔：

- [`packaging/msix/AppxManifest.template.xml`](../packaging/msix/AppxManifest.template.xml)：manifest 範本。
- [`packaging/msix/identity.json`](../packaging/msix/identity.json)：套件識別資訊與顯示名稱。
- [`packaging/msix/build-msix.ps1`](../packaging/msix/build-msix.ps1)：打包腳本。
- [`.github/workflows/build.yml`](../.github/workflows/build.yml)：Windows 工作在 `tauri build` 之後執行打包腳本，把 `.msix` 存成 Artifact。

套件內容：

```
TheraNotes_x.y.z.0_x64.msix
├── AppxManifest.xml
├── resources.pri            各尺寸圖示的索引
├── theranotes.exe           tauri build 產生的執行檔
├── libcrypto-3-x64.dll      SQLCipher 需要的 OpenSSL
├── libssl-3-x64.dll
└── Assets/                  由 src-tauri/icons 產生的圖示
```

幾個要點：

- **版本**：取自 `src-tauri/tauri.conf.json`，轉成四段版號 `x.y.z.0`。Store 規定第四段必須是 0，而且每次提交的版本都要比上一次大。版本由 release-please 管理，不需要手動改。
- **簽章**：套件沒有簽章。上傳到 Partner Center 後由 Microsoft 簽署，所以倉庫與 CI 都不需要任何憑證。未簽章的套件不能直接雙擊安裝，因此不放到 GitHub Releases。
- **權限**：只宣告 `runFullTrust`（一般桌面程式）。第一次用這個權限送審時，Partner Center 會要求說明用途，之前已經通過。
- **VC++ 執行階段**：manifest 宣告相依 `Microsoft.VCLibs.140.00.UWPDesktop`，Store 會自動安裝。OpenSSL 的 DLL 需要它。
- **WebView2**：套件不含 WebView2 執行階段，使用系統內建的版本。Windows 11 與有更新的 Windows 10 都已內建。
- **資源檔**：腳本讀 `src-tauri/tauri.windows.conf.json` 的 `bundle.resources`，所以安裝檔版新增資源檔時，MSIX 會一起帶上。

## 使用者資料的位置

Store 版的資料路徑會被 Windows 重新導向到套件專屬的資料夾：

```
%LOCALAPPDATA%\Packages\OriLee.TheraNotes_65n49tq14e3e8\LocalCache\Roaming\com.orilee.theranotes\
```

這個位置由 Package Family Name 決定，所以只要套件識別資訊不變，更新後資料都還在。使用者在設定頁自訂的資料夾不受影響。

解除安裝 Store 版時，Windows 會刪除這個資料夾。預設的備份位置 `%USERPROFILE%\.theranotes\backups` 不在 AppData 底下，不會被重新導向，解除安裝後仍會保留。

## 在本機打包

需要 Windows、[Windows SDK](https://developer.microsoft.com/windows/downloads/windows-sdk/)（提供 `makeappx.exe` 與 `makepri.exe`，安裝 Visual Studio 的 C++ 桌面開發工作負載時通常已包含）與 PowerShell 7。

```powershell
npm run tauri build
pwsh packaging/msix/build-msix.ps1
```

輸出在 `dist-msix/`。建置時有帶 `--target` 的話，腳本也要帶同一個值：`-Target x86_64-pc-windows-msvc`。

### 在本機測試套件

未簽章的套件不能直接安裝。要測試的話，用 `packaging/msix/smoke-test.ps1`：它會把套件解開，以開發人員模式註冊並啟動一次，再以一個 `.tndb` 檔案啟動一次，確認檔案路徑有交給程式，結束後移除。

```powershell
# 以系統管理員身分執行
pwsh packaging/msix/smoke-test.ps1 -Msix dist-msix\TheraNotes_1.6.6.0_x64.msix
```

電腦上已經裝有 Store 版 TheraNotes 時腳本會拒絕執行，因為兩者是同一個套件，註冊測試版會蓋掉正式版。請在沒有安裝 Store 版的電腦或虛擬機測試。CI 在 PR 試建置時也會跑這個測試。

## 常見問題

**Partner Center 說套件的 Publisher 或 Name 不符。**
比對「產品身分識別」頁面與 `identity.json`。Publisher 字串必須完全一致，包含大小寫。

**Partner Center 說版本太舊。**
這個版本已經提交過。Store 不接受相同或較舊的版本，需要發布新版。

**CI 的 MSIX 步驟失敗，但安裝檔有上傳到 Release。**
發布時 MSIX 步驟失敗不會擋下安裝檔。修正後到 Actions → CI 按 Run workflow，在「Use workflow from」選擇該版本的 tag，勾選 full-build，再從 Artifacts 下載。

**Fork 想要包自己的 Store 套件。**
把 `identity.json` 換成自己在 Partner Center 保留的名稱與 Publisher，並清空或更新 `publisherId`。
