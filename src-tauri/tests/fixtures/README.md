# 資料遷移測試資料

這個資料夾放的是各個 schema 版本的資料庫樣本，全部是假資料。`tests/migration_fixtures.rs` 會把每一份升級到最新版，確認資料沒有遺失或被改動。

These are sample databases for every schema version, filled with fake data. `tests/migration_fixtures.rs` upgrades each one to the latest schema and checks that no data is lost or changed. Instructions below are in Traditional Chinese; the short version in English is at the end.

| 檔案 | 內容 |
| --- | --- |
| `schema_v0_legacy.sql` | 最早期、還沒有版本追蹤的資料庫（結構同 v1，`user_version` 為 0） |
| `schema_vN.sql` | schema 版本 N 的資料庫 |
| `encrypted_vN.db` | SQLCipher 加密的實際資料庫檔，內容與 `schema_vN.sql` 相同，密碼是 `theranotes-test-fixture` |

## 規則

- **已經加入的檔案不要修改。** 它們記錄的是「那個版本的資料庫實際長什麼樣子」。改了它們，測試就不再代表真實使用者的資料庫。
- **只放假資料。** 不要從真實的資料庫匯出，即使已經去識別化。
- 每次調高 `CURRENT_SCHEMA_VERSION`，都要新增一份對應版本的測試資料。沒有的話 CI 會失敗。
- 版本號不是連續的：1.x 用到 8，2.0 從 20 開始（1.6.x 會照常開啟版本號 10 以內的資料庫，所以刻意跳過）。所有出現過的版本列在 `src/migrations.rs` 的 `SCHEMA_VERSIONS`，新增遷移時把新的版本號加在最後。

## 新增遷移時

假設你剛在 `src/migrations.rs` 加了 `migrate_to_v21`，把 21 加進 `SCHEMA_VERSIONS`，並把 `CURRENT_SCHEMA_VERSION` 改成 21。

1. 產生新版本的草稿。這會拿 `schema_v20.sql` 升級，寫出 `schema_v21.sql`：

   ```bash
   cd src-tauri
   cargo test --test migration_fixtures bootstrap_fixture_for_current_version -- --ignored
   ```

2. 打開 `schema_v21.sql`，為新增的欄位或資料表填上測試資料。至少讓一筆有值、一筆是 `NULL` 或預設值。
3. 刪掉第 1 步一併產生的 `encrypted_v21.db`，再跑一次同樣的指令。它會依你編輯過的 `schema_v21.sql` 重新產生加密檔。
4. 執行測試：

   ```bash
   cargo test --test migration_fixtures
   ```

5. 如果這次遷移會**改動或搬移既有資料**（不只是新增欄位），通用的檢查會失敗，因為它要求舊資料原封不動。這是刻意的：請在 `migration_fixtures.rs` 為這次遷移寫一個專屬的測試，明確列出每個舊值應該變成什麼，並在 PR 說明裡解釋為什麼需要改動資料。

舊版本的加密檔（例如 `encrypted_v8.db`）請保留，它們用來確認升級 SQLCipher 之後仍然打得開舊檔。

## In English

- Never edit a fixture that is already committed, and never add real client data.
- Schema versions are not contiguous: 1.x used 1 to 8 and 2.0 starts at 20, because 1.6.x silently opens databases up to version 10. Every version is listed in `SCHEMA_VERSIONS` in `src/migrations.rs`.
- Raising `CURRENT_SCHEMA_VERSION` requires a new `schema_vN.sql` and `encrypted_vN.db`. Generate drafts with `cargo test --test migration_fixtures bootstrap_fixture_for_current_version -- --ignored`, add values for the new columns to the `.sql` file, delete the generated `.db`, and run the command again.
- A migration that rewrites existing data needs its own test that states the expected result for every changed value.
