<!--
Use a Conventional Commits title, e.g. "fix: calendar does not refresh"
PR 標題請使用 Conventional Commits 格式，例如：fix: 修正行事曆未即時更新
-->

## What changed / 變更內容

<!-- What does this PR do, and why? / 這個 PR 做了什麼？為什麼需要？ -->

## Related issue / 相關 Issue

<!-- e.g. Closes #123 -->

## Type of change / 變更類型

- [ ] 🐛 Bug fix / 錯誤修正 (`fix`)
- [ ] ✨ New feature / 新功能 (`feat`)
- [ ] 💥 Breaking change / 破壞性變更 (`feat!`, `fix!`)
- [ ] 📝 Documentation / 文件 (`docs`)
- [ ] 🔧 Other / 其他 (`refactor`, `test`, `ci`, `chore` ...)

## How it was tested / 測試方式

<!-- How did you verify the change, and on which OS? / 請說明您如何驗證這個變更，以及在哪個作業系統上測試。 -->

## Screenshots / 畫面變更

<!-- Before and after for UI changes. No real client data. / 如有介面變更請附上前後對照。請勿包含真實個案資料。 -->

## Checklist / 檢查清單

- [ ] The PR title follows Conventional Commits / PR 標題符合 Conventional Commits 格式
- [ ] Every commit is signed off with `git commit -s`, which means I agree to the [DCO](https://developercertificate.org/) / 每個 commit 都有 `Signed-off-by`（使用 `git commit -s`），代表我同意 [DCO](https://developercertificate.org/)
- [ ] Tested locally; `npm run check`, `cargo fmt`, `cargo clippy` and `cargo test` pass / 已在本機測試，`npm run check`、`cargo fmt`、`cargo clippy`、`cargo test` 都通過
- [ ] If the database schema changed, a migration is included and existing data is preserved / 若變更資料庫結構，已提供遷移方式，舊版資料不會遺失
- [ ] Screenshots, test data and logs contain no real client data / 截圖、測試資料與日誌不含任何真實個案資料
- [ ] Documentation is updated where needed / 已視需要更新文件
