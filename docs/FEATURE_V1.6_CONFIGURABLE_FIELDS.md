# TheraNotes v1.6.0 開發規劃
## 可配置個案欄位顯示功能

> **文檔版本**: 1.0
> **建立日期**: 2025-01-14
> **目標版本**: TheraNotes v1.6.0
> **資料庫版本**: v6 → v7

---

## 📋 目錄

1. [功能概述](#功能概述)
2. [需求分析](#需求分析)
3. [技術架構設計](#技術架構設計)
4. [設定頁面重構](#設定頁面重構)
5. [實作階段計劃](#實作階段計劃)
6. [資料結構定義](#資料結構定義)
7. [欄位元數據配置](#欄位元數據配置)
8. [UI/UX 設計規範](#uiux-設計規範)
9. [預設配置建議](#預設配置建議)
10. [個案標籤篩選功能](#個案標籤篩選功能)
11. [測試計劃](#測試計劃)
12. [版本發布計劃](#版本發布計劃)

---
## 實作進度
✅ 資料庫遷移 (v6→v7) - 100% 完成
✅ Case struct 更新 - 100% 完成
⏳ SQL 查詢更新 - 需要更新 3-4 個函數
⏳ add_case 函數參數更新 - 需要新增 24 個參數


## 功能概述

### 目標

實現一個靈活的個案資料表單系統，讓使用者可以：
- ✅ 自訂哪些個案欄位要在表單中顯示
- ✅ 新增大量實用的個案資料欄位（基本欄位 + 24 個新欄位）
- ✅ 達成「靜態資料庫，動態表單」的效果
- ✅ 透過標籤系統快速篩選和管理個案

### 核心價值

1. **靈活性**：不同使用者有不同需求，可自訂顯示欄位
2. **簡潔性**：預設只顯示常用欄位，避免表單過於複雜
3. **完整性**：資料庫包含所有可能需要的欄位
4. **易用性**：透過設定介面輕鬆控制欄位顯示

### 使用情境

**情境 1：學校輔導中心**
- 需要：學號、教育程度、緊急聯絡人
- 不需要：用藥、身心科診斷

**情境 2：醫療院所**
- 需要：身心科診斷、用藥、重要醫療史
- 不需要：教育程度、學號

**情境 3：私人執業**
- 需要：職業、個案來源、使用方案
- 不需要：學號、相關人員

---

## 需求分析

### 現有欄位（v6 資料庫）

目前 `cases` 表已有 **17 個欄位**：

| 欄位名稱 | 類型 | 說明 | 是否必填 |
|---------|------|------|---------|
| `id` | INTEGER | 主鍵 | ✅ (自動) |
| `client_id` | TEXT | 個案代號 | ✅ |
| `name` | TEXT | 姓名 | ✅ |
| `gender` | TEXT | 性別 | ❌ |
| `birth_date` | TEXT | 生日 | ❌ |
| `identifier_no` | TEXT | 身分證字號/學號 | ❌ |
| `address` | TEXT | 地址 | ❌ |
| `risk_level` | TEXT | 危機程度 | ❌ |
| `report_status` | TEXT | 通報狀況 | ❌ |
| `case_status` | TEXT | 個案狀態 | ✅ (預設) |
| `case_manager` | TEXT | 個管 | ❌ |
| `is_recorded` | INTEGER | 是否錄音 | ❌ |
| `recurr_day_of_week` | INTEGER | 固定諮商日 | ❌ |
| `recurr_start_time` | TEXT | 固定開始時間 | ❌ |
| `is_flexible_time` | INTEGER | 不固定時間 | ❌ |
| `remarks` | TEXT | 備註 | ❌ |
| `created_at` | TEXT | 建立時間 | ✅ (自動) |

### 新增欄位（v7 資料庫）

將新增 **24 個欄位**：

#### 1. 聯絡方式（2 個欄位）
| 欄位名稱 | 資料類型 | 說明 | 範例 |
|---------|---------|------|------|
| `phone` | TEXT | 連絡電話 | 0912-345-678 |
| `email` | TEXT | 電子郵件 | example@email.com |

#### 2. 緊急聯絡人（3 個欄位）
| 欄位名稱 | 資料類型 | 說明 | 範例 |
|---------|---------|------|------|
| `emergency_contact_name` | TEXT | 緊急聯絡人姓名 | 王小明 |
| `emergency_contact_relation` | TEXT | 與個案關係 | 父親 |
| `emergency_contact_phone` | TEXT | 緊急聯絡電話 | 0912-345-678 |

#### 3. 專業背景（2 個欄位）
| 欄位名稱 | 資料類型 | 說明 | 範例 |
|---------|---------|------|------|
| `occupation` | TEXT | 職業 | 工程師 |
| `education_level` | TEXT | 教育程度 | 大學 |

#### 4. 晤談資訊（1 個欄位）
| 欄位名稱 | 資料類型 | 說明 | 範例 |
|---------|---------|------|------|
| `counseling_location` | TEXT | 晤談地點/空間 | 諮商室 A |

#### 5. 個案管理（4 個欄位）
| 欄位名稱 | 資料類型 | 說明 | 範例 |
|---------|---------|------|------|
| `case_open_date` | TEXT | 開案日期 | 2025-01-01 |
| `case_close_date` | TEXT | 結案日期 | 2025-06-30 |
| `case_close_reason` | TEXT | 結案原因 | 達成方案上限 |
| `case_source` | TEXT | 個案來源 | 自行前來 |

#### 6. 服務資訊（1 個欄位）
| 欄位名稱 | 資料類型 | 說明 | 範例 |
|---------|---------|------|------|
| `service_plan` | TEXT | 使用方案 | 短期諮商 |

#### 7. 臨床資訊（4 個欄位）
| 欄位名稱 | 資料類型 | 說明 | 範例 |
|---------|---------|------|------|
| `case_conceptualization` | TEXT | 個案概念化 | （長文字） |
| `psychiatric_diagnosis` | TEXT | 身心科診斷 | 憂鬱症 |
| `medication` | TEXT | 用藥 | Prozac 20mg |
| `medical_history` | TEXT | 重要醫療史 | 無 |

#### 8. 相關人員（3 個欄位）
| 欄位名稱 | 資料類型 | 說明 | 範例 |
|---------|---------|------|------|
| `related_person_name` | TEXT | 相關人員姓名 | 李老師 |
| `related_person_role` | TEXT | 相關人員角色 | 導師 |
| `professional_contact` | TEXT | 專業人員聯繫方式 | 分機 123 |

#### 9. 其他資訊（4 個欄位）
| 欄位名稱 | 資料類型 | 說明 | 範例 |
|---------|---------|------|------|
| `case_tags` | TEXT | 個案標籤（JSON） | ["家暴", "自殺風險"] |
| `attachment_1` | TEXT | 附件 1 路徑 | C:\files\doc1.pdf |
| `attachment_2` | TEXT | 附件 2 路徑 | C:\files\doc2.pdf |
| `attachment_3` | TEXT | 附件 3 路徑 | C:\files\doc3.pdf |

### 欄位總數統計

- **v6 資料庫**：17 個欄位
- **v7 資料庫**：17 + 24 = **41 個欄位**
- **必填欄位**：只有 `client_id` 和 `name`
- **可配置欄位**：39 個（扣除 id 和 created_at）

---

## 技術架構設計

### 整體架構圖

```
┌─────────────────────────────────────────────────┐
│                前端 (Svelte)                     │
│  ┌───────────────┐      ┌──────────────────┐   │
│  │ Settings.svelte│──────│ FormSettings.svelte│  │
│  │  (Tab 導航)    │      │ (欄位配置介面)    │   │
│  └───────────────┘      └──────────────────┘   │
│           │                      │               │
│           ▼                      ▼               │
│  ┌──────────────────────────────────────────┐  │
│  │        NewCaseForm.svelte                 │  │
│  │       (動態表單渲染)                       │  │
│  └──────────────────────────────────────────┘  │
└─────────────────────────────────────────────────┘
                       ▲ ▼ Tauri IPC
┌─────────────────────────────────────────────────┐
│               後端 (Rust + Tauri)                │
│  ┌──────────────────────────────────────────┐  │
│  │         main.rs (Tauri Commands)          │  │
│  │  - get_field_visibility_settings()        │  │
│  │  - save_field_visibility_settings()       │  │
│  │  - add_case() (更新支援新欄位)            │  │
│  └──────────────────────────────────────────┘  │
│           │                      │               │
│           ▼                      ▼               │
│  ┌─────────────┐       ┌──────────────────┐   │
│  │ migrations.rs│       │ TheraNotes.db    │   │
│  │  (v6 → v7)  │       │  (SQLCipher)     │   │
│  └─────────────┘       └──────────────────┘   │
└─────────────────────────────────────────────────┘
```

### 資料流程

#### 1. 載入欄位配置
```
使用者開啟表單
    ↓
前端呼叫 get_field_visibility_settings()
    ↓
Rust 讀取 field_visibility.json
    ↓
返回配置給前端
    ↓
前端根據配置渲染表單
```

#### 2. 修改欄位配置
```
使用者在設定頁面修改欄位顯示
    ↓
前端呼叫 save_field_visibility_settings(settings)
    ↓
Rust 將配置寫入 field_visibility.json
    ↓
返回成功訊息
    ↓
前端即時更新 (可選：重新載入表單)
```

#### 3. 新增個案
```
使用者填寫表單（只包含可見欄位）
    ↓
前端呼叫 add_case(所有欄位資料)
    ↓
Rust 寫入資料庫（包含 NULL 的隱藏欄位）
    ↓
返回成功訊息
```

---

## 設定頁面重構

### 目前問題

現有的 `Settings.svelte` 約 **837 行**，包含：
- 資料庫路徑設定
- 資料庫密碼修改
- 備份與還原
- 軟體更新

所有內容都在單一頁面中，已經顯得擁擠。

### 解決方案：Tab 分頁系統

重構設定頁面，使用 **分頁導航** 組織不同類別的設定。

#### 新的設定頁面結構

```
Settings.svelte (主容器)
├─ Tab 導航列
│  ├─ ⚙️ 一般設定
│  ├─ 📝 表單設定 ⭐ 新增
│  ├─ 💾 備份與還原
│  └─ 🔄 軟體更新
│
└─ 內容區域（根據 activeTab 動態顯示）
```

#### 元件結構

```
src/lib/components/
├─ Settings.svelte                    # 主容器，Tab 導航
├─ settings/
│  ├─ GeneralSettings.svelte          # 一般設定分頁
│  ├─ FormSettings.svelte             # 表單設定分頁 ⭐ 新增
│  ├─ BackupSettings.svelte           # 備份設定分頁
│  └─ UpdateSettings.svelte           # 更新設定分頁
├─ NewCaseForm.svelte                 # 新增個案表單（需更新）
├─ BackupDialog.svelte                # 備份對話框
└─ RestoreDialog.svelte               # 還原對話框
```

### Settings.svelte 重構設計

```svelte
<script lang="ts">
  import GeneralSettings from './settings/GeneralSettings.svelte';
  import FormSettings from './settings/FormSettings.svelte';
  import BackupSettings from './settings/BackupSettings.svelte';
  import UpdateSettings from './settings/UpdateSettings.svelte';

  let { isOpen = $bindable(false), isFirstRun = false } = $props();

  type TabType = 'general' | 'form' | 'backup' | 'update';
  let activeTab = $state<TabType>('general');

  function closeSettings() {
    isOpen = false;
    activeTab = 'general'; // 重置為第一個 Tab
  }
</script>

{#if isOpen}
  <div class="settings-overlay">
    <div class="settings-container">
      <!-- Header -->
      <div class="settings-header">
        <h2>設定</h2>
        <button onclick={closeSettings}>✕</button>
      </div>

      <!-- Tab 導航 -->
      <div class="tabs-navigation">
        <button
          class:active={activeTab === 'general'}
          onclick={() => activeTab = 'general'}>
          ⚙️ 一般設定
        </button>
        <button
          class:active={activeTab === 'form'}
          onclick={() => activeTab = 'form'}>
          📝 表單設定
        </button>
        <button
          class:active={activeTab === 'backup'}
          onclick={() => activeTab = 'backup'}>
          💾 備份與還原
        </button>
        <button
          class:active={activeTab === 'update'}
          onclick={() => activeTab = 'update'}>
          🔄 軟體更新
        </button>
      </div>

      <!-- 內容區域 -->
      <div class="tab-content">
        {#if activeTab === 'general'}
          <GeneralSettings {isFirstRun} />
        {:else if activeTab === 'form'}
          <FormSettings />
        {:else if activeTab === 'backup'}
          <BackupSettings />
        {:else if activeTab === 'update'}
          <UpdateSettings />
        {/if}
      </div>
    </div>
  </div>
{/if}
```

### FormSettings.svelte 設計

```svelte
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onMount } from 'svelte';
  import type { FieldVisibilitySettings } from '$lib/types';
  import { FIELD_CATEGORIES, FIELD_METADATA } from '$lib/fieldConfig';

  let settings = $state<FieldVisibilitySettings | null>(null);
  let loading = $state(true);
  let message = $state<{type: 'success' | 'error', text: string} | null>(null);

  onMount(async () => {
    await loadSettings();
  });

  async function loadSettings() {
    loading = true;
    try {
      settings = await invoke<FieldVisibilitySettings>('get_field_visibility_settings');
    } catch (error) {
      console.error('載入欄位設定失敗:', error);
      showMessage('error', '載入設定失敗');
    } finally {
      loading = false;
    }
  }

  async function saveSettings() {
    if (!settings) return;

    loading = true;
    try {
      await invoke('save_field_visibility_settings', { settings });
      showMessage('success', '欄位設定已儲存');
    } catch (error) {
      console.error('儲存欄位設定失敗:', error);
      showMessage('error', '儲存設定失敗');
    } finally {
      loading = false;
    }
  }

  async function resetToDefaults() {
    loading = true;
    try {
      await invoke('reset_field_visibility_to_defaults');
      await loadSettings();
      showMessage('success', '已重設為預設設定');
    } catch (error) {
      console.error('重設失敗:', error);
      showMessage('error', '重設失敗');
    } finally {
      loading = false;
    }
  }

  function toggleAll(enable: boolean) {
    if (!settings) return;

    // 切換所有可配置欄位
    Object.keys(settings).forEach(key => {
      if (key !== 'client_id' && key !== 'name') {
        settings[key] = enable;
      }
    });
  }

  function showMessage(type: 'success' | 'error', text: string) {
    message = { type, text };
    setTimeout(() => message = null, 5000);
  }
</script>

<div class="form-settings">
  <h3>表單欄位顯示設定</h3>
  <p class="description">選擇要在新增/編輯個案表單中顯示的欄位</p>

  {#if message}
    <div class="message {message.type}">
      {message.text}
    </div>
  {/if}

  {#if loading}
    <div class="loading">載入中...</div>
  {:else if settings}
    <div class="field-categories">
      {#each Object.entries(FIELD_CATEGORIES) as [categoryKey, category]}
        <div class="category-section">
          <h4>
            <span class="icon">{category.icon}</span>
            {category.label}
          </h4>

          <div class="field-list">
            {#each category.fields as fieldKey}
              {@const field = FIELD_METADATA[fieldKey]}
              {@const isRequired = fieldKey === 'client_id' || fieldKey === 'name'}

              <label class="field-item">
                <input
                  type="checkbox"
                  bind:checked={settings[fieldKey]}
                  disabled={isRequired || loading}
                />
                <span class="field-label">
                  {field.label}
                  {#if isRequired}
                    <span class="required-badge">必填</span>
                  {/if}
                </span>
              </label>
            {/each}
          </div>
        </div>
      {/each}
    </div>

    <div class="actions">
      <button onclick={() => toggleAll(true)} disabled={loading}>
        🔄 全部啟用
      </button>
      <button onclick={() => toggleAll(false)} disabled={loading}>
        ❌ 全部停用
      </button>
      <button onclick={resetToDefaults} disabled={loading}>
        ↺ 重設為預設
      </button>
      <button class="primary" onclick={saveSettings} disabled={loading}>
        💾 儲存設定
      </button>
    </div>
  {/if}
</div>

<style>
  .form-settings {
    padding: 1.5rem;
  }

  .description {
    color: #6B7280;
    margin-bottom: 1.5rem;
  }

  .message {
    padding: 1rem;
    border-radius: 0.5rem;
    margin-bottom: 1rem;
  }

  .message.success {
    background: #D1FAE5;
    color: #065F46;
  }

  .message.error {
    background: #FEE2E2;
    color: #991B1B;
  }

  .category-section {
    margin-bottom: 1.5rem;
    padding: 1rem;
    background: #FEF3F2;
    border-radius: 0.75rem;
  }

  .category-section h4 {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    margin-bottom: 1rem;
    font-size: 1.125rem;
    color: #1F2937;
  }

  .field-list {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(250px, 1fr));
    gap: 0.75rem;
  }

  .field-item {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.5rem;
    background: white;
    border-radius: 0.5rem;
    cursor: pointer;
    transition: background 0.2s;
  }

  .field-item:hover {
    background: #FFF7ED;
  }

  .field-item input[type="checkbox"] {
    width: 1.25rem;
    height: 1.25rem;
  }

  .field-item input[type="checkbox"]:disabled {
    cursor: not-allowed;
    opacity: 0.5;
  }

  .required-badge {
    display: inline-block;
    padding: 0.125rem 0.5rem;
    background: #FEE2E2;
    color: #991B1B;
    font-size: 0.75rem;
    border-radius: 0.25rem;
    margin-left: 0.5rem;
  }

  .actions {
    display: flex;
    gap: 0.75rem;
    margin-top: 1.5rem;
    justify-content: flex-end;
  }

  .actions button {
    padding: 0.75rem 1.5rem;
    border-radius: 0.5rem;
    font-weight: 500;
    transition: all 0.2s;
  }

  .actions button:not(.primary) {
    background: #F3F4F6;
    color: #374151;
  }

  .actions button:not(.primary):hover {
    background: #E5E7EB;
  }

  .actions button.primary {
    background: #FF8B67;
    color: white;
  }

  .actions button.primary:hover {
    background: #FF6B3D;
  }

  .actions button:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
</style>
```

---

## 實作階段計劃

### 總覽

整個功能分為 **8 個階段**，預計開發時間約 **2-3 週**。

```
階段 1: 資料庫更新 (v6 → v7)           [1-2 天]
階段 2: 設定頁面重構 (Tab 系統)          [1-2 天]
階段 3: 欄位配置系統 (後端)              [1-2 天]
階段 4: 前端表單更新 (動態渲染)          [2-3 天]
階段 5: 附件功能實作                    [1 天]
階段 6: 匯出功能更新                    [1 天]
階段 7: 測試與優化                      [2-3 天]
階段 8: 文檔與發布                      [1 天]
```

---

### 階段 1: 資料庫更新 (v6 → v7)

**目標**: 將資料庫從 v6 升級到 v7，新增所有欄位

#### 1.1 更新 migrations.rs

**檔案**: `src-tauri/src/migrations.rs`

**修改內容**:

```rust
// 第 4 行：更新版本號
pub const CURRENT_SCHEMA_VERSION: u32 = 7;  // 從 6 改為 7

// 第 122 行：新增 v7 的 case
fn execute_migration(conn: &Connection, to_version: u32) -> Result<(), MigrationError> {
    match to_version {
        1 => migrate_to_v1(conn),
        2 => migrate_to_v2(conn),
        3 => migrate_to_v3(conn),
        4 => migrate_to_v4(conn),
        5 => migrate_to_v5(conn),
        6 => migrate_to_v6(conn),
        7 => migrate_to_v7(conn),  // ⭐ 新增
        _ => Err(MigrationError::VersionError(
            format!("未知的遷移版本: {}", to_version)
        )),
    }
}

// 第 316 行之後：新增 v7 遷移函數
/// Migration 7: 新增大量個案欄位（可配置顯示功能）
fn migrate_to_v7(conn: &Connection) -> Result<(), MigrationError> {
    println!("  [v7] 新增可配置個案欄位");

    // 定義所有要新增的欄位
    let fields_to_add = vec![
        // 聯絡方式
        ("phone", "TEXT"),
        ("email", "TEXT"),

        // 緊急聯絡人
        ("emergency_contact_name", "TEXT"),
        ("emergency_contact_relation", "TEXT"),
        ("emergency_contact_phone", "TEXT"),

        // 專業背景
        ("occupation", "TEXT"),
        ("education_level", "TEXT"),

        // 晤談資訊
        ("counseling_location", "TEXT"),

        // 個案管理
        ("case_open_date", "TEXT"),
        ("case_close_date", "TEXT"),
        ("case_close_reason", "TEXT"),
        ("case_source", "TEXT"),

        // 服務資訊
        ("service_plan", "TEXT"),

        // 臨床資訊
        ("case_conceptualization", "TEXT"),
        ("psychiatric_diagnosis", "TEXT"),
        ("medication", "TEXT"),
        ("medical_history", "TEXT"),

        // 相關人員
        ("related_person_name", "TEXT"),
        ("related_person_role", "TEXT"),
        ("professional_contact", "TEXT"),

        // 其他資訊
        ("case_tags", "TEXT"),
        ("attachment_1", "TEXT"),
        ("attachment_2", "TEXT"),
        ("attachment_3", "TEXT"),
    ];

    // 逐一檢查並新增欄位（冪等性）
    for (field_name, field_type) in fields_to_add {
        let column_exists: bool = conn
            .prepare(&format!(
                "SELECT COUNT(*) FROM pragma_table_info('cases') WHERE name='{}'",
                field_name
            ))?
            .query_row([], |row| {
                let count: i32 = row.get(0)?;
                Ok(count > 0)
            })?;

        if !column_exists {
            let sql = format!(
                "ALTER TABLE cases ADD COLUMN {} {}",
                field_name, field_type
            );
            conn.execute(&sql, [])?;
            println!("    ✓ {} 欄位已新增", field_name);
        } else {
            println!("    ○ {} 欄位已存在，跳過", field_name);
        }
    }

    println!("  [v7] 完成");
    Ok(())
}
```

#### 1.2 更新 main.rs 中的 Case struct

**檔案**: `src-tauri/src/main.rs`

**修改內容**:

```rust
// 第 15 行開始：更新 Case 結構體
#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct Case {
    id: i64,
    client_id: String,
    name: String,
    gender: String,
    birth_date: String,
    identifier_no: String,

    // 聯絡方式
    phone: Option<String>,
    email: Option<String>,
    address: Option<String>,

    // 個案管理
    risk_level: Option<String>,
    report_status: Option<String>,
    case_status: String,
    case_manager: Option<String>,
    case_open_date: Option<String>,
    case_close_date: Option<String>,
    case_close_reason: Option<String>,
    case_source: Option<String>,

    // 晤談資訊
    is_recorded: i64,
    recurr_day_of_week: Option<i64>,
    recurr_start_time: Option<String>,
    is_flexible_time: i64,
    counseling_location: Option<String>,

    // 緊急聯絡人
    emergency_contact_name: Option<String>,
    emergency_contact_relation: Option<String>,
    emergency_contact_phone: Option<String>,

    // 專業背景
    occupation: Option<String>,
    education_level: Option<String>,

    // 服務資訊
    service_plan: Option<String>,

    // 臨床資訊
    case_conceptualization: Option<String>,
    psychiatric_diagnosis: Option<String>,
    medication: Option<String>,
    medical_history: Option<String>,

    // 相關人員
    related_person_name: Option<String>,
    related_person_role: Option<String>,
    professional_contact: Option<String>,

    // 其他資訊
    case_tags: Option<String>,  // JSON 陣列
    remarks: Option<String>,
    attachment_1: Option<String>,
    attachment_2: Option<String>,
    attachment_3: Option<String>,

    created_at: String,
}
```

#### 1.3 更新 SQL 查詢

需要更新以下函數中的 SQL 查詢：

**a. `list_cases` 函數** (約第 230 行)

```rust
let mut stmt = conn.prepare("
    SELECT
        id, client_id, name, gender, birth_date, identifier_no,
        phone, email, address,
        risk_level, report_status, case_status, case_manager,
        case_open_date, case_close_date, case_close_reason, case_source,
        is_recorded, recurr_day_of_week, recurr_start_time, is_flexible_time,
        counseling_location,
        emergency_contact_name, emergency_contact_relation, emergency_contact_phone,
        occupation, education_level,
        service_plan,
        case_conceptualization, psychiatric_diagnosis, medication, medical_history,
        related_person_name, related_person_role, professional_contact,
        case_tags, remarks,
        attachment_1, attachment_2, attachment_3,
        created_at
    FROM cases ORDER BY created_at DESC
").map_err(|e| e.to_string())?;

let cases_iter = stmt.query_map([], |row| {
    Ok(Case {
        id: row.get(0)?,
        client_id: row.get(1)?,
        name: row.get(2)?,
        gender: row.get(3)?,
        birth_date: row.get(4)?,
        identifier_no: row.get(5)?,

        phone: row.get(6)?,
        email: row.get(7)?,
        address: row.get(8)?,

        risk_level: row.get(9)?,
        report_status: row.get(10)?,
        case_status: row.get(11)?,
        case_manager: row.get(12)?,
        case_open_date: row.get(13)?,
        case_close_date: row.get(14)?,
        case_close_reason: row.get(15)?,
        case_source: row.get(16)?,

        is_recorded: row.get(17)?,
        recurr_day_of_week: row.get(18)?,
        recurr_start_time: row.get(19)?,
        is_flexible_time: row.get(20)?,
        counseling_location: row.get(21)?,

        emergency_contact_name: row.get(22)?,
        emergency_contact_relation: row.get(23)?,
        emergency_contact_phone: row.get(24)?,

        occupation: row.get(25)?,
        education_level: row.get(26)?,

        service_plan: row.get(27)?,

        case_conceptualization: row.get(28)?,
        psychiatric_diagnosis: row.get(29)?,
        medication: row.get(30)?,
        medical_history: row.get(31)?,

        related_person_name: row.get(32)?,
        related_person_role: row.get(33)?,
        professional_contact: row.get(34)?,

        case_tags: row.get(35)?,
        remarks: row.get(36)?,

        attachment_1: row.get(37)?,
        attachment_2: row.get(38)?,
        attachment_3: row.get(39)?,

        created_at: row.get(40)?,
    })
}).map_err(|e| e.to_string())?;
```

**b. `get_case_details` 函數** (約第 274 行)

同樣更新 SQL 查詢和欄位映射。

**c. `update_case` 函數** (約第 312 行)

```rust
conn.execute(
    "UPDATE cases SET
        client_id = ?1, name = ?2, gender = ?3, birth_date = ?4, identifier_no = ?5,
        phone = ?6, email = ?7, address = ?8,
        risk_level = ?9, report_status = ?10, case_status = ?11, case_manager = ?12,
        case_open_date = ?13, case_close_date = ?14, case_close_reason = ?15, case_source = ?16,
        is_recorded = ?17, recurr_day_of_week = ?18, recurr_start_time = ?19, is_flexible_time = ?20,
        counseling_location = ?21,
        emergency_contact_name = ?22, emergency_contact_relation = ?23, emergency_contact_phone = ?24,
        occupation = ?25, education_level = ?26,
        service_plan = ?27,
        case_conceptualization = ?28, psychiatric_diagnosis = ?29, medication = ?30, medical_history = ?31,
        related_person_name = ?32, related_person_role = ?33, professional_contact = ?34,
        case_tags = ?35, remarks = ?36,
        attachment_1 = ?37, attachment_2 = ?38, attachment_3 = ?39
     WHERE id = ?40",
    rusqlite::params![
        case_data.client_id, case_data.name, case_data.gender, case_data.birth_date,
        case_data.identifier_no,
        case_data.phone, case_data.email, case_data.address,
        case_data.risk_level, case_data.report_status, case_data.case_status,
        case_data.case_manager, case_data.case_open_date, case_data.case_close_date,
        case_data.case_close_reason, case_data.case_source,
        case_data.is_recorded, case_data.recurr_day_of_week, case_data.recurr_start_time,
        case_data.is_flexible_time, case_data.counseling_location,
        case_data.emergency_contact_name, case_data.emergency_contact_relation,
        case_data.emergency_contact_phone,
        case_data.occupation, case_data.education_level,
        case_data.service_plan,
        case_data.case_conceptualization, case_data.psychiatric_diagnosis,
        case_data.medication, case_data.medical_history,
        case_data.related_person_name, case_data.related_person_role,
        case_data.professional_contact,
        case_data.case_tags, case_data.remarks,
        case_data.attachment_1, case_data.attachment_2, case_data.attachment_3,
        case_data.id
    ],
).map_err(|e| e.to_string())?;
```

**d. `add_case` 函數** (約第 337 行)

更新函數簽名和 SQL 插入語句，包含所有新欄位。

```rust
#[tauri::command]
fn add_case(
    // 基本資訊
    client_id: String,
    name: String,
    gender: String,
    birth_date: String,
    identifier_no: String,

    // 聯絡方式
    phone: String,
    email: String,
    address: String,

    // 個案管理
    risk_level: String,
    report_status: String,
    case_status: String,
    case_manager: String,
    case_open_date: String,
    case_close_date: String,
    case_close_reason: String,
    case_source: String,

    // 晤談資訊
    is_recorded: bool,
    recurr_day_of_week: Option<i64>,
    recurr_start_time: String,
    is_flexible_time: bool,
    counseling_location: String,

    // 緊急聯絡人
    emergency_contact_name: String,
    emergency_contact_relation: String,
    emergency_contact_phone: String,

    // 專業背景
    occupation: String,
    education_level: String,

    // 服務資訊
    service_plan: String,

    // 臨床資訊
    case_conceptualization: String,
    psychiatric_diagnosis: String,
    medication: String,
    medical_history: String,

    // 相關人員
    related_person_name: String,
    related_person_role: String,
    professional_contact: String,

    // 其他資訊
    case_tags: String,
    remarks: String,
    attachment_1: String,
    attachment_2: String,
    attachment_3: String,

    db_conn: State<DbConnection>
) -> Result<(), String> {
    // ... 實作內容
}
```

#### 1.4 測試遷移

建立測試程式驗證 v6 → v7 遷移是否正常：

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_v6_to_v7_migration() {
        let conn = Connection::open_in_memory().unwrap();

        // 建立 v6 資料庫結構
        // ... (省略，完整結構參考 migrations.rs 的測試)

        // 執行遷移
        run_migrations(&conn).unwrap();

        // 驗證版本
        assert_eq!(get_db_version(&conn).unwrap(), 7);

        // 驗證所有新欄位都存在
        let new_fields = vec![
            "phone", "email", "emergency_contact_name",
            // ... 所有新欄位
        ];

        for field in new_fields {
            let exists: bool = conn
                .prepare(&format!(
                    "SELECT COUNT(*) FROM pragma_table_info('cases') WHERE name='{}'",
                    field
                ))
                .unwrap()
                .query_row([], |row| {
                    let count: i32 = row.get(0)?;
                    Ok(count > 0)
                })
                .unwrap();

            assert!(exists, "{} 欄位應該存在", field);
        }
    }
}
```

---

### 階段 2: 設定頁面重構 (Tab 系統)

**目標**: 將現有的 Settings.svelte 重構為使用 Tab 分頁系統

#### 2.1 建立子元件目錄

```bash
mkdir -p src/lib/components/settings
```

#### 2.2 建立子元件檔案

建立以下 4 個檔案：

1. **GeneralSettings.svelte** - 移植「資料庫路徑」和「密碼修改」
2. **BackupSettings.svelte** - 移植「備份與還原」功能
3. **UpdateSettings.svelte** - 移植「軟體更新」功能
4. **FormSettings.svelte** - 新建「表單設定」功能

#### 2.3 重構 Settings.svelte

將 Settings.svelte 改為 Tab 導航容器：

**檔案**: `src/lib/components/Settings.svelte`

```svelte
<script lang="ts">
  import GeneralSettings from './settings/GeneralSettings.svelte';
  import FormSettings from './settings/FormSettings.svelte';
  import BackupSettings from './settings/BackupSettings.svelte';
  import UpdateSettings from './settings/UpdateSettings.svelte';

  let { isOpen = $bindable(false), isFirstRun = false } = $props();

  type TabType = 'general' | 'form' | 'backup' | 'update';
  let activeTab = $state<TabType>('general');

  function closeSettings() {
    isOpen = false;
    activeTab = 'general';
  }
</script>

{#if isOpen}
  <div class="fixed inset-0 bg-black bg-opacity-50 z-50 flex items-center justify-center p-4" onclick={closeSettings}>
    <div class="bg-cream-50 rounded-xl shadow-2xl max-w-4xl w-full max-h-[90vh] overflow-hidden border border-warm-gray-300" onclick={(e) => e.stopPropagation()}>

      <!-- Header -->
      <div class="settings-header p-6 border-b border-warm-gray-200">
        <div class="flex items-center justify-between">
          <h2 class="text-2xl font-bold text-warm-gray-900 flex items-center gap-2">
            <svg class="w-6 h-6 text-brand-primary" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M10.325 4.317c.426-1.756 2.924-1.756 3.35 0a1.724 1.724 0 002.573 1.066c1.543-.94 3.31.826 2.37 2.37a1.724 1.724 0 001.065 2.572c1.756.426 1.756 2.924 0 3.35a1.724 1.724 0 00-1.066 2.573c.94 1.543-.826 3.31-2.37 2.37a1.724 1.724 0 00-2.572 1.065c-.426 1.756-2.924 1.756-3.35 0a1.724 1.724 0 00-2.573-1.066c-1.543.94-3.31-.826-2.37-2.37a1.724 1.724 0 00-1.065-2.572c-1.756-.426-1.756-2.924 0-3.35a1.724 1.724 0 001.066-2.573c-.94-1.543.826-3.31 2.37-2.37.996.608 2.296.07 2.572-1.065z"></path>
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M15 12a3 3 0 11-6 0 3 3 0 016 0z"></path>
            </svg>
            設定
          </h2>
          <button
            onclick={closeSettings}
            class="text-warm-gray-500 hover:text-warm-gray-700 transition-colors"
            title="關閉"
          >
            <svg class="w-6 h-6" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12"></path>
            </svg>
          </button>
        </div>

        <!-- Tab 導航 -->
        <div class="tabs-nav mt-6 flex gap-2 border-b border-warm-gray-200">
          <button
            class="tab-button"
            class:active={activeTab === 'general'}
            onclick={() => activeTab = 'general'}
          >
            ⚙️ 一般設定
          </button>
          <button
            class="tab-button"
            class:active={activeTab === 'form'}
            onclick={() => activeTab = 'form'}
          >
            📝 表單設定
          </button>
          <button
            class="tab-button"
            class:active={activeTab === 'backup'}
            onclick={() => activeTab = 'backup'}
          >
            💾 備份與還原
          </button>
          <button
            class="tab-button"
            class:active={activeTab === 'update'}
            onclick={() => activeTab = 'update'}
          >
            🔄 軟體更新
          </button>
        </div>
      </div>

      <!-- Tab 內容 -->
      <div class="tab-content overflow-y-auto" style="max-height: calc(90vh - 180px);">
        {#if activeTab === 'general'}
          <GeneralSettings {isFirstRun} />
        {:else if activeTab === 'form'}
          <FormSettings />
        {:else if activeTab === 'backup'}
          <BackupSettings />
        {:else if activeTab === 'update'}
          <UpdateSettings />
        {/if}
      </div>

    </div>
  </div>
{/if}

<style>
  .tab-button {
    padding: 0.75rem 1.5rem;
    font-weight: 500;
    color: #6B7280;
    border-bottom: 2px solid transparent;
    transition: all 0.2s;
    white-space: nowrap;
  }

  .tab-button:hover {
    color: #FF8B67;
    background-color: #FEF3F2;
  }

  .tab-button.active {
    color: #FF8B67;
    border-bottom-color: #FF8B67;
    font-weight: 600;
  }

  .tab-content {
    padding: 1.5rem;
  }
</style>
```

#### 2.4 移植現有功能到子元件

**a. GeneralSettings.svelte**

將「資料庫儲存資料夾」和「資料庫密碼」區塊複製到此檔案。

**b. BackupSettings.svelte**

將「資料備份與還原」區塊複製到此檔案。

**c. UpdateSettings.svelte**

將「軟體更新」區塊複製到此檔案。

**d. FormSettings.svelte**

前面已提供完整範例，建立此檔案。

#### 2.5 測試 Tab 切換

確保：
- Tab 導航正常切換
- 每個 Tab 的功能都正常運作
- 首次啟動時仍然正常（isFirstRun 邏輯）
- 關閉設定頁面時 Tab 重置為第一個

---

### 階段 3: 欄位配置系統 (後端)

**目標**: 實作欄位可見性設定的後端邏輯

#### 3.1 定義 FieldVisibilitySettings 結構

**檔案**: `src-tauri/src/main.rs`

在結構體定義區域（約第 68 行之後）新增：

```rust
// --- 欄位可見性設定結構 ---
#[derive(Serialize, Deserialize, Clone)]
struct FieldVisibilitySettings {
    // client_id 和 name 永遠顯示（不在此結構中）

    // 基本資訊
    gender: bool,
    birth_date: bool,
    identifier_no: bool,

    // 聯絡方式
    phone: bool,
    email: bool,
    address: bool,

    // 緊急聯絡人
    emergency_contact_name: bool,
    emergency_contact_relation: bool,
    emergency_contact_phone: bool,

    // 專業背景
    occupation: bool,
    education_level: bool,

    // 晤談資訊
    counseling_location: bool,
    recurr_day_of_week: bool,
    recurr_start_time: bool,
    is_flexible_time: bool,
    is_recorded: bool,

    // 個案管理
    case_status: bool,
    case_open_date: bool,
    case_close_date: bool,
    case_close_reason: bool,
    risk_level: bool,
    report_status: bool,
    case_manager: bool,
    case_source: bool,

    // 服務資訊
    service_plan: bool,

    // 臨床資訊
    case_conceptualization: bool,
    psychiatric_diagnosis: bool,
    medication: bool,
    medical_history: bool,

    // 相關人員
    related_person_name: bool,
    related_person_role: bool,
    professional_contact: bool,

    // 其他資訊
    case_tags: bool,
    remarks: bool,
    attachment_1: bool,
    attachment_2: bool,
    attachment_3: bool,
}

impl Default for FieldVisibilitySettings {
    fn default() -> Self {
        Self {
            // 基本資訊 - 預設啟用
            gender: true,
            birth_date: true,
            identifier_no: true,

            // 聯絡方式 - 部分啟用
            phone: true,
            email: false,
            address: false,

            // 緊急聯絡人 - 部分啟用
            emergency_contact_name: true,
            emergency_contact_relation: false,
            emergency_contact_phone: true,

            // 專業背景 - 預設停用
            occupation: false,
            education_level: false,

            // 晤談資訊 - 預設啟用
            counseling_location: false,
            recurr_day_of_week: true,
            recurr_start_time: true,
            is_flexible_time: true,
            is_recorded: true,

            // 個案管理 - 大部分啟用
            case_status: true,
            case_open_date: false,
            case_close_date: false,
            case_close_reason: false,
            risk_level: true,
            report_status: true,
            case_manager: true,
            case_source: false,

            // 服務資訊 - 預設停用
            service_plan: false,

            // 臨床資訊 - 預設停用
            case_conceptualization: false,
            psychiatric_diagnosis: false,
            medication: false,
            medical_history: false,

            // 相關人員 - 預設停用
            related_person_name: false,
            related_person_role: false,
            professional_contact: false,

            // 其他資訊
            case_tags: false,
            remarks: true,
            attachment_1: false,
            attachment_2: false,
            attachment_3: false,
        }
    }
}
```

#### 3.2 實作檔案讀寫函數

```rust
// 載入欄位可見性設定
fn load_field_visibility_settings(app_handle: &AppHandle) -> FieldVisibilitySettings {
    let settings_path = get_data_file_path(app_handle, "field_visibility.json");

    if settings_path.exists() {
        let content = fs::read_to_string(&settings_path).unwrap_or_default();
        serde_json::from_str(&content).unwrap_or_default()
    } else {
        // 第一次使用，返回預設設定
        FieldVisibilitySettings::default()
    }
}

// 儲存欄位可見性設定
fn save_field_visibility_settings_file(
    app_handle: &AppHandle,
    settings: &FieldVisibilitySettings
) -> Result<(), String> {
    let settings_path = get_data_file_path(app_handle, "field_visibility.json");
    let content = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(&settings_path, content).map_err(|e| e.to_string())?;
    Ok(())
}
```

#### 3.3 實作 Tauri Commands

```rust
#[tauri::command]
fn get_field_visibility_settings(app_handle: AppHandle) -> Result<FieldVisibilitySettings, String> {
    Ok(load_field_visibility_settings(&app_handle))
}

#[tauri::command]
fn save_field_visibility_settings(
    app_handle: AppHandle,
    settings: FieldVisibilitySettings
) -> Result<(), String> {
    save_field_visibility_settings_file(&app_handle, &settings)
}

#[tauri::command]
fn reset_field_visibility_to_defaults(app_handle: AppHandle) -> Result<(), String> {
    let default_settings = FieldVisibilitySettings::default();
    save_field_visibility_settings_file(&app_handle, &default_settings)
}
```

#### 3.4 註冊 Tauri Commands

在 `invoke_handler` 中註冊新的 commands（約第 1947 行）：

```rust
.invoke_handler(tauri::generate_handler![
    // ... 現有的 commands ...
    get_field_visibility_settings,
    save_field_visibility_settings,
    reset_field_visibility_to_defaults
])
```

---

### 階段 4: 前端表單更新 (動態渲染)

**目標**: 更新前端以支援動態欄位渲染

#### 4.1 更新 types.ts

**檔案**: `src/lib/types.ts`

```typescript
// 更新 Case interface（新增所有欄位）
export interface Case {
  id: number;
  client_id: string;
  name: string;
  gender: string;
  birth_date: string;
  identifier_no: string;

  // 聯絡方式
  phone: string | null;
  email: string | null;
  address: string | null;

  // 個案管理
  risk_level: string | null;
  report_status: string | null;
  case_status: string;
  case_manager: string | null;
  case_open_date: string | null;
  case_close_date: string | null;
  case_close_reason: string | null;
  case_source: string | null;

  // 晤談資訊
  is_recorded: number;
  recurr_day_of_week: number | null;
  recurr_start_time: string | null;
  is_flexible_time: number;
  counseling_location: string | null;

  // 緊急聯絡人
  emergency_contact_name: string | null;
  emergency_contact_relation: string | null;
  emergency_contact_phone: string | null;

  // 專業背景
  occupation: string | null;
  education_level: string | null;

  // 服務資訊
  service_plan: string | null;

  // 臨床資訊
  case_conceptualization: string | null;
  psychiatric_diagnosis: string | null;
  medication: string | null;
  medical_history: string | null;

  // 相關人員
  related_person_name: string | null;
  related_person_role: string | null;
  professional_contact: string | null;

  // 其他資訊
  case_tags: string | null;
  remarks: string | null;
  attachment_1: string | null;
  attachment_2: string | null;
  attachment_3: string | null;

  created_at: string;
}

// 新增 FieldVisibilitySettings interface
export interface FieldVisibilitySettings {
  // 基本資訊
  gender: boolean;
  birth_date: boolean;
  identifier_no: boolean;

  // 聯絡方式
  phone: boolean;
  email: boolean;
  address: boolean;

  // 緊急聯絡人
  emergency_contact_name: boolean;
  emergency_contact_relation: boolean;
  emergency_contact_phone: boolean;

  // 專業背景
  occupation: boolean;
  education_level: boolean;

  // 晤談資訊
  counseling_location: boolean;
  recurr_day_of_week: boolean;
  recurr_start_time: boolean;
  is_flexible_time: boolean;
  is_recorded: boolean;

  // 個案管理
  case_status: boolean;
  case_open_date: boolean;
  case_close_date: boolean;
  case_close_reason: boolean;
  risk_level: boolean;
  report_status: boolean;
  case_manager: boolean;
  case_source: boolean;

  // 服務資訊
  service_plan: boolean;

  // 臨床資訊
  case_conceptualization: boolean;
  psychiatric_diagnosis: boolean;
  medication: boolean;
  medical_history: boolean;

  // 相關人員
  related_person_name: boolean;
  related_person_role: boolean;
  professional_contact: boolean;

  // 其他資訊
  case_tags: boolean;
  remarks: boolean;
  attachment_1: boolean;
  attachment_2: boolean;
  attachment_3: boolean;
}
```

#### 4.2 建立欄位元數據配置

**檔案**: `src/lib/fieldConfig.ts` (新建)

```typescript
export type InputType =
  | 'text'
  | 'email'
  | 'tel'
  | 'date'
  | 'time'
  | 'number'
  | 'textarea'
  | 'select'
  | 'checkbox'
  | 'file';

export interface FieldMetadata {
  label: string;           // 顯示名稱
  category: string;        // 所屬分類
  type: InputType;         // 輸入類型
  required?: boolean;      // 是否必填
  placeholder?: string;    // 佔位符
  options?: string[];      // 選項（select 使用）
  rows?: number;          // 行數（textarea 使用）
  min?: number;           // 最小值（number 使用）
  max?: number;           // 最大值（number 使用）
}

export const FIELD_METADATA: Record<string, FieldMetadata> = {
  // 基本資訊（永遠顯示）
  client_id: {
    label: '個案代號',
    category: '基本資訊',
    type: 'text',
    required: true,
    placeholder: '左鍵雙擊自動編號'
  },
  name: {
    label: '個案姓名',
    category: '基本資訊',
    type: 'text',
    required: true,
  },

  // 基本資訊（可配置）
  gender: {
    label: '性別',
    category: '基本資訊',
    type: 'select',
    options: ['男', '女', '其他']
  },
  birth_date: {
    label: '生日',
    category: '基本資訊',
    type: 'date'
  },
  identifier_no: {
    label: '身分證字號/學號',
    category: '基本資訊',
    type: 'text'
  },

  // 聯絡方式
  phone: {
    label: '連絡電話',
    category: '聯絡方式',
    type: 'tel',
    placeholder: '0912-345-678'
  },
  email: {
    label: '電子郵件',
    category: '聯絡方式',
    type: 'email',
    placeholder: 'example@email.com'
  },
  address: {
    label: '地址',
    category: '聯絡方式',
    type: 'text'
  },

  // 緊急聯絡人
  emergency_contact_name: {
    label: '緊急聯絡人姓名',
    category: '緊急聯絡人',
    type: 'text'
  },
  emergency_contact_relation: {
    label: '與個案關係',
    category: '緊急聯絡人',
    type: 'text',
    placeholder: '例：父親、配偶'
  },
  emergency_contact_phone: {
    label: '緊急聯絡電話',
    category: '緊急聯絡人',
    type: 'tel'
  },

  // 專業背景
  occupation: {
    label: '職業',
    category: '專業背景',
    type: 'text'
  },
  education_level: {
    label: '教育程度',
    category: '專業背景',
    type: 'select',
    options: ['國小', '國中', '高中職', '大學', '碩士', '博士', '其他']
  },

  // 晤談資訊
  counseling_location: {
    label: '晤談地點/空間',
    category: '晤談資訊',
    type: 'text',
    placeholder: '例：諮商室 A'
  },
  recurr_day_of_week: {
    label: '固定諮商日(1-7)',
    category: '晤談資訊',
    type: 'number',
    min: 1,
    max: 7,
    placeholder: '1=週一'
  },
  recurr_start_time: {
    label: '固定開始時間',
    category: '晤談資訊',
    type: 'time'
  },
  is_flexible_time: {
    label: '不固定晤談時間',
    category: '晤談資訊',
    type: 'checkbox'
  },
  is_recorded: {
    label: '同意諮商錄音',
    category: '晤談資訊',
    type: 'checkbox'
  },

  // 個案管理
  case_status: {
    label: '個案狀態',
    category: '個案管理',
    type: 'select',
    options: ['即將開案', '晤談中', '結案', '取消', '轉介']
  },
  case_open_date: {
    label: '開案日期',
    category: '個案管理',
    type: 'date'
  },
  case_close_date: {
    label: '結案日期',
    category: '個案管理',
    type: 'date'
  },
  case_close_reason: {
    label: '結案原因',
    category: '個案管理',
    type: 'textarea',
    rows: 3
  },
  risk_level: {
    label: '危機程度',
    category: '個案管理',
    type: 'select',
    options: ['無', '低', '中', '高']
  },
  report_status: {
    label: '通報狀況',
    category: '個案管理',
    type: 'select',
    options: ['不適用', '未通報', '已通報']
  },
  case_manager: {
    label: '個管',
    category: '個案管理',
    type: 'text'
  },
  case_source: {
    label: '個案來源',
    category: '個案管理',
    type: 'text',
    placeholder: '例：自行前來、轉介'
  },

  // 服務資訊
  service_plan: {
    label: '使用方案',
    category: '服務資訊',
    type: 'text',
    placeholder: '例：短期諮商、長期治療'
  },

  // 臨床資訊
  case_conceptualization: {
    label: '個案概念化',
    category: '臨床資訊',
    type: 'textarea',
    rows: 6,
    placeholder: '記錄個案概念化的內容...'
  },
  psychiatric_diagnosis: {
    label: '身心科診斷',
    category: '臨床資訊',
    type: 'text'
  },
  medication: {
    label: '用藥',
    category: '臨床資訊',
    type: 'textarea',
    rows: 3
  },
  medical_history: {
    label: '重要醫療史',
    category: '臨床資訊',
    type: 'textarea',
    rows: 3
  },

  // 相關人員
  related_person_name: {
    label: '相關人員姓名',
    category: '相關人員',
    type: 'text'
  },
  related_person_role: {
    label: '相關人員角色',
    category: '相關人員',
    type: 'text',
    placeholder: '例：導師、社工'
  },
  professional_contact: {
    label: '專業人員聯繫方式',
    category: '相關人員',
    type: 'text',
    placeholder: '例：分機、Email'
  },

  // 其他資訊
  case_tags: {
    label: '個案標籤',
    category: '其他資訊',
    type: 'text',
    placeholder: '多個標籤請用逗號分隔'
  },
  remarks: {
    label: '備註',
    category: '其他資訊',
    type: 'textarea',
    rows: 3,
    placeholder: '其他需要記錄的資訊...'
  },
  attachment_1: {
    label: '附件 1',
    category: '附件',
    type: 'file'
  },
  attachment_2: {
    label: '附件 2',
    category: '附件',
    type: 'file'
  },
  attachment_3: {
    label: '附件 3',
    category: '附件',
    type: 'file'
  },
};

// 欄位分類
export const FIELD_CATEGORIES = {
  basic: {
    label: '基本資訊',
    icon: '👤',
    fields: ['gender', 'birth_date', 'identifier_no']
  },
  contact: {
    label: '聯絡方式',
    icon: '📞',
    fields: ['phone', 'email', 'address']
  },
  emergency: {
    label: '緊急聯絡人',
    icon: '🚨',
    fields: ['emergency_contact_name', 'emergency_contact_relation', 'emergency_contact_phone']
  },
  professional: {
    label: '專業背景',
    icon: '💼',
    fields: ['occupation', 'education_level']
  },
  counseling: {
    label: '晤談資訊',
    icon: '🗣️',
    fields: ['counseling_location', 'recurr_day_of_week', 'recurr_start_time', 'is_flexible_time', 'is_recorded']
  },
  case_management: {
    label: '個案管理',
    icon: '📋',
    fields: ['case_status', 'case_open_date', 'case_close_date', 'case_close_reason', 'risk_level', 'report_status', 'case_manager', 'case_source']
  },
  service: {
    label: '服務資訊',
    icon: '🏥',
    fields: ['service_plan']
  },
  clinical: {
    label: '臨床資訊',
    icon: '⚕️',
    fields: ['case_conceptualization', 'psychiatric_diagnosis', 'medication', 'medical_history']
  },
  relationships: {
    label: '相關人員',
    icon: '👥',
    fields: ['related_person_name', 'related_person_role', 'professional_contact']
  },
  metadata: {
    label: '其他資訊',
    icon: '🏷️',
    fields: ['case_tags', 'remarks']
  },
  attachments: {
    label: '附件',
    icon: '📎',
    fields: ['attachment_1', 'attachment_2', 'attachment_3']
  }
};
```

#### 4.3 更新 NewCaseForm.svelte

**檔案**: `src/lib/components/NewCaseForm.svelte`

由於檔案會變得很長，這裡提供關鍵部分的修改：

```svelte
<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { ask, message, open } from '@tauri-apps/plugin-dialog';
  import { onMount } from 'svelte';
  import type { FieldVisibilitySettings } from '$lib/types';
  import { FIELD_METADATA, FIELD_CATEGORIES } from '$lib/fieldConfig';

  let { onCaseAdded } = $props<{ onCaseAdded: () => void }>();

  // 載入欄位可見性設定
  let fieldVisibility = $state<FieldVisibilitySettings | null>(null);

  // 所有欄位的狀態變數（新增所有新欄位）
  let clientId = $state('');
  let name = $state('');
  let gender = $state('其他');
  let birthDate = $state('');
  let identifierNo = $state('');

  // 聯絡方式
  let phone = $state('');
  let email = $state('');
  let address = $state('');

  // 緊急聯絡人
  let emergencyContactName = $state('');
  let emergencyContactRelation = $state('');
  let emergencyContactPhone = $state('');

  // 專業背景
  let occupation = $state('');
  let educationLevel = $state('');

  // 晤談資訊
  let counselingLocation = $state('');
  let recurrDayOfWeek = $state('');
  let recurrStartTime = $state('');
  let isFlexibleTime = $state(false);
  let isRecorded = $state(false);

  // 個案管理
  let caseStatus = $state('晤談中');
  let caseOpenDate = $state('');
  let caseCloseDate = $state('');
  let caseCloseReason = $state('');
  let riskLevel = $state('低');
  let reportStatus = $state('未通報');
  let caseManager = $state('');
  let caseSource = $state('');

  // 服務資訊
  let servicePlan = $state('');

  // 臨床資訊
  let caseConceptualization = $state('');
  let psychiatricDiagnosis = $state('');
  let medication = $state('');
  let medicalHistory = $state('');

  // 相關人員
  let relatedPersonName = $state('');
  let relatedPersonRole = $state('');
  let professionalContact = $state('');

  // 其他資訊
  let caseTags = $state('');
  let remarks = $state('');
  let attachment1 = $state('');
  let attachment2 = $state('');
  let attachment3 = $state('');

  // 表單元素引用
  let formElement: HTMLFormElement;
  const AUTOSAVE_KEY = 'newCaseForm_autosave';

  onMount(async () => {
    // 載入欄位可見性設定
    try {
      fieldVisibility = await invoke<FieldVisibilitySettings>('get_field_visibility_settings');
    } catch (error) {
      console.error('載入欄位設定失敗:', error);
      // 使用預設設定
      fieldVisibility = createDefaultVisibility();
    }

    // 載入自動儲存
    await loadAutosave();

    // 監聽 Ctrl+S 存檔事件
    function handleSaveEvent(event: Event) {
      if (formElement && formElement.offsetParent !== null) {
        handleSubmit();
      }
    }
    window.addEventListener('app-save-trigger', handleSaveEvent);
    return () => {
      window.removeEventListener('app-save-trigger', handleSaveEvent);
    };
  });

  // 建立預設可見性設定（當無法載入時使用）
  function createDefaultVisibility(): FieldVisibilitySettings {
    return {
      gender: true,
      birth_date: true,
      identifier_no: true,
      phone: true,
      email: false,
      address: false,
      emergency_contact_name: true,
      emergency_contact_relation: false,
      emergency_contact_phone: true,
      occupation: false,
      education_level: false,
      counseling_location: false,
      recurr_day_of_week: true,
      recurr_start_time: true,
      is_flexible_time: true,
      is_recorded: true,
      case_status: true,
      case_open_date: false,
      case_close_date: false,
      case_close_reason: false,
      risk_level: true,
      report_status: true,
      case_manager: true,
      case_source: false,
      service_plan: false,
      case_conceptualization: false,
      psychiatric_diagnosis: false,
      medication: false,
      medical_history: false,
      related_person_name: false,
      related_person_role: false,
      professional_contact: false,
      case_tags: false,
      remarks: true,
      attachment_1: false,
      attachment_2: false,
      attachment_3: false,
    };
  }

  // 自動儲存邏輯（監聽所有欄位變更）
  $effect(() => {
    if (clientId || name || birthDate || identifierNo) {
      const formData = {
        clientId, name, gender, birthDate, identifierNo,
        phone, email, address,
        emergencyContactName, emergencyContactRelation, emergencyContactPhone,
        occupation, educationLevel,
        counselingLocation, recurrDayOfWeek, recurrStartTime, isFlexibleTime, isRecorded,
        caseStatus, caseOpenDate, caseCloseDate, caseCloseReason,
        riskLevel, reportStatus, caseManager, caseSource,
        servicePlan,
        caseConceptualization, psychiatricDiagnosis, medication, medicalHistory,
        relatedPersonName, relatedPersonRole, professionalContact,
        caseTags, remarks,
        attachment1, attachment2, attachment3
      };
      localStorage.setItem(AUTOSAVE_KEY, JSON.stringify(formData));
    }
  });

  // 處理附件選擇
  async function handleFileSelect(attachmentNumber: 1 | 2 | 3) {
    try {
      const selected = await open({
        multiple: false,
        filters: [{
          name: '文件',
          extensions: ['pdf', 'doc', 'docx', 'txt', 'jpg', 'jpeg', 'png']
        }]
      });

      if (selected && typeof selected === 'string') {
        if (attachmentNumber === 1) attachment1 = selected;
        else if (attachmentNumber === 2) attachment2 = selected;
        else if (attachmentNumber === 3) attachment3 = selected;
      }
    } catch (error) {
      console.error('選擇檔案失敗:', error);
    }
  }

  // 提交表單
  async function handleSubmit(event?: Event) {
    event?.preventDefault();

    if (!clientId || !name) {
      await message('個案代號、姓名為必填欄位！', {
        title: 'TheraNotes',
        kind: 'error'
      });
      return;
    }

    try {
      await invoke('add_case', {
        clientId, name, gender, birthDate, identifierNo,
        phone, email, address,
        emergencyContactName, emergencyContactRelation, emergencyContactPhone,
        occupation, educationLevel,
        counselingLocation,
        recurrDayOfWeek: recurrDayOfWeek ? parseInt(recurrDayOfWeek, 10) : null,
        recurrStartTime,
        isFlexibleTime, isRecorded,
        caseStatus, caseOpenDate, caseCloseDate, caseCloseReason,
        riskLevel, reportStatus, caseManager, caseSource,
        servicePlan,
        caseConceptualization, psychiatricDiagnosis, medication, medicalHistory,
        relatedPersonName, relatedPersonRole, professionalContact,
        caseTags, remarks,
        attachment1, attachment2, attachment3
      });

      await message('成功新增個案！', {
        title: 'TheraNotes',
        kind: 'info'
      });

      // 清除自動儲存
      localStorage.removeItem(AUTOSAVE_KEY);

      // 重置所有表單欄位（省略，將所有變數設為初始值）
      // ...

      onCaseAdded();
    } catch (error) {
      console.error(error);
      await message(`新增個案失敗：${error}`, {
        title: 'TheraNotes',
        kind: 'error'
      });
    }
  }

  // 檢查欄位是否應該顯示
  function shouldShowField(fieldKey: string): boolean {
    if (!fieldVisibility) return false;

    // client_id 和 name 永遠顯示
    if (fieldKey === 'client_id' || fieldKey === 'name') return true;

    return fieldVisibility[fieldKey] === true;
  }
</script>

<form bind:this={formElement} onsubmit={handleSubmit} class="space-y-6 bg-cream-50 p-6 rounded-xl border border-warm-gray-200">

  <!-- 必填欄位：永遠顯示 -->
  <div class="grid grid-cols-1 md:grid-cols-2 gap-x-6 gap-y-6">
    <div class="form-field">
      <label for="clientId" class="block text-sm font-medium text-warm-gray-700">
        個案代號 * <span class="text-xs text-warm-gray-500">(左鍵雙擊自動編號)</span>
      </label>
      <input
        type="text"
        id="clientId"
        bind:value={clientId}
        ondblclick={handleClientIdDblClick}
        class="mt-1 block w-full rounded-lg border-warm-gray-300 py-3 px-3 bg-cream-100 text-warm-gray-900 shadow-sm focus:border-brand-primary focus:ring-2 focus:ring-brand-primary sm:text-sm transition"
      />
    </div>

    <div class="form-field">
      <label for="name" class="block text-sm font-medium text-warm-gray-700">個案姓名 *</label>
      <input
        type="text"
        id="name"
        bind:value={name}
        class="mt-1 block w-full rounded-lg border-warm-gray-300 py-3 px-3 bg-cream-100 text-warm-gray-900 shadow-sm focus:border-brand-primary focus:ring-2 focus:ring-brand-primary sm:text-sm transition"
      />
    </div>
  </div>

  {#if fieldVisibility}
    <!-- 動態渲染其他欄位，按分類顯示 -->
    {#each Object.entries(FIELD_CATEGORIES) as [categoryKey, category]}
      {@const visibleFields = category.fields.filter(field => shouldShowField(field))}

      {#if visibleFields.length > 0}
        <div class="category-section">
          <h3 class="text-lg font-semibold text-warm-gray-800 mb-4 flex items-center gap-2">
            <span>{category.icon}</span>
            {category.label}
          </h3>

          <div class="grid grid-cols-1 md:grid-cols-2 gap-x-6 gap-y-6">
            {#each visibleFields as fieldKey}
              {@const field = FIELD_METADATA[fieldKey]}

              <div class="form-field" class:md:col-span-2={field.type === 'textarea'}>
                <label for={fieldKey} class="block text-sm font-medium text-warm-gray-700">
                  {field.label}
                  {#if field.required}<span class="text-red-500"> *</span>{/if}
                </label>

                {#if field.type === 'text' || field.type === 'email' || field.type === 'tel'}
                  <input
                    type={field.type}
                    id={fieldKey}
                    bind:value={/* 綁定對應變數 */}
                    placeholder={field.placeholder}
                    class="mt-1 block w-full rounded-lg border-warm-gray-300 py-3 px-3 bg-cream-100 text-warm-gray-900 shadow-sm focus:border-brand-primary focus:ring-2 focus:ring-brand-primary sm:text-sm transition"
                  />

                {:else if field.type === 'date' || field.type === 'time'}
                  <input
                    type={field.type}
                    id={fieldKey}
                    bind:value={/* 綁定對應變數 */}
                    class="mt-1 block w-full rounded-lg border-warm-gray-300 py-3 px-3 bg-cream-100 text-warm-gray-900 shadow-sm focus:border-brand-primary focus:ring-2 focus:ring-brand-primary sm:text-sm transition"
                  />

                {:else if field.type === 'number'}
                  <input
                    type="number"
                    id={fieldKey}
                    bind:value={/* 綁定對應變數 */}
                    min={field.min}
                    max={field.max}
                    placeholder={field.placeholder}
                    class="mt-1 block w-full rounded-lg border-warm-gray-300 py-3 px-3 bg-cream-100 text-warm-gray-900 shadow-sm focus:border-brand-primary focus:ring-2 focus:ring-brand-primary sm:text-sm transition"
                  />

                {:else if field.type === 'select'}
                  <select
                    id={fieldKey}
                    bind:value={/* 綁定對應變數 */}
                    class="mt-1 block w-full rounded-lg border-warm-gray-300 py-3 px-3 bg-cream-100 text-warm-gray-900 shadow-sm focus:border-brand-primary focus:ring-2 focus:ring-brand-primary sm:text-sm transition"
                  >
                    {#if field.options}
                      {#each field.options as option}
                        <option value={option}>{option}</option>
                      {/each}
                    {/if}
                  </select>

                {:else if field.type === 'textarea'}
                  <textarea
                    id={fieldKey}
                    bind:value={/* 綁定對應變數 */}
                    rows={field.rows || 3}
                    placeholder={field.placeholder}
                    class="mt-1 block w-full rounded-lg border-warm-gray-300 py-3 px-3 bg-cream-100 text-warm-gray-900 placeholder-warm-gray-400 shadow-sm focus:border-brand-primary focus:ring-2 focus:ring-brand-primary sm:text-sm transition"
                  ></textarea>

                {:else if field.type === 'checkbox'}
                  <div class="flex items-center mt-2">
                    <input
                      type="checkbox"
                      id={fieldKey}
                      bind:checked={/* 綁定對應變數 */}
                      class="h-5 w-5 rounded border-warm-gray-300 text-brand-primary focus:ring-2 focus:ring-brand-primary transition"
                    />
                    <label for={fieldKey} class="ml-2 block text-sm text-warm-gray-900">
                      {field.label}
                    </label>
                  </div>

                {:else if field.type === 'file'}
                  <div class="flex gap-2">
                    <input
                      type="text"
                      readonly
                      value={/* 顯示檔案路徑 */}
                      placeholder="尚未選擇檔案"
                      class="mt-1 flex-1 rounded-lg border-warm-gray-300 py-3 px-3 bg-cream-100 text-warm-gray-900 shadow-sm sm:text-sm"
                    />
                    <button
                      type="button"
                      onclick={() => handleFileSelect(/* 附件編號 */)}
                      class="mt-1 px-4 py-3 bg-brand-primary hover:bg-brand-coral-light text-white font-medium rounded-lg transition"
                    >
                      選擇檔案
                    </button>
                  </div>
                {/if}
              </div>
            {/each}
          </div>
        </div>
      {/if}
    {/each}
  {:else}
    <div class="text-center text-warm-gray-500 py-8">
      載入表單設定中...
    </div>
  {/if}

  <div class="flex justify-end pt-4">
    <button type="submit" class="bg-brand-primary hover:bg-brand-coral-light text-white font-semibold py-3 px-6 rounded-lg shadow-md hover:shadow-lg transition-all">
      儲存個案
    </button>
  </div>
</form>

<style>
  .category-section {
    padding: 1.5rem;
    background: white;
    border-radius: 0.75rem;
    border: 1px solid #E5E7EB;
  }
</style>
```

**注意**: 上述程式碼簡化了 `bind:value` 的部分，實際實作時需要根據 `fieldKey` 綁定到對應的狀態變數。可以考慮使用一個集中的狀態物件來簡化這個過程。

---

### 階段 5: 附件功能實作

**目標**: 實作附件檔案選擇和儲存

這部分在階段 4 中已經包含了基本實作（`handleFileSelect` 函數）。

補充功能：
1. **檔案驗證**：限制檔案大小和類型
2. **檔案預覽**：顯示已選擇的檔案資訊
3. **清除附件**：允許使用者移除已選擇的附件

---

### 階段 6: 匯出功能更新

**目標**: 更新匯出功能，包含所有新欄位

需要更新 `main.rs` 中的以下函數：
- `generate_text_export` (約第 758 行)
- `generate_pdf_export` (約第 855 行)
- `generate_docx_export` (約第 1078 行)

在匯出時，只顯示**有值**的欄位（即使欄位在表單中隱藏，如果有資料也應該匯出）。

---

### 階段 7: 測試與優化

**目標**: 全面測試功能並優化效能

#### 7.1 功能測試清單

- [ ] 資料庫遷移 v6 → v7
- [ ] 新欄位的 CRUD 操作
- [ ] 欄位可見性設定的儲存/載入
- [ ] 表單動態渲染
- [ ] 附件選擇功能
- [ ] 自動儲存功能
- [ ] 匯出功能（包含新欄位）
- [ ] 舊資料相容性測試

#### 7.2 效能優化

- 欄位配置緩存
- 表單渲染優化
- SQL 查詢優化

#### 7.3 UI/UX 優化

- 欄位排版調整
- 分類標題樣式
- 載入狀態提示
- 錯誤處理

---

### 階段 8: 文檔與發布

**目標**: 更新文檔、版本號，準備發布

#### 8.1 更新版本號

**檔案**:
- `src-tauri/Cargo.toml`
- `src-tauri/tauri.conf.json`
- `package.json`

將版本從 `1.5.4` 更新為 `1.6.0`

#### 8.2 更新 README.md

新增 v1.6.0 的更新日誌：

```markdown
### V1.6.0 (2025-01-XX)

#### 新功能
- ✨ 新增可配置個案欄位顯示功能
- ✨ 新增 24 個實用個案資料欄位
- ✨ 新增表單設定介面，可自訂顯示欄位
- ✨ 設定頁面重構，使用 Tab 分頁系統

#### 改進
- 🔧 資料庫升級至 v7，支援更多個案資訊
- 🎨 優化表單佈局，按分類顯示欄位
- 📎 支援附件檔案上傳（最多 3 個）

#### 資料庫變更
- ⚠️ 資料庫會自動從 v6 升級至 v7
- ⚠️ 升級後無法降級，建議先備份
```

#### 8.3 建立 Migration Guide

建立 `docs/MIGRATION_V6_TO_V7.md` 說明如何從 v6 升級到 v7。

#### 8.4 打包發布

```bash
# 建置
npm run tauri build

# 測試安裝檔
# 在測試環境中安裝並驗證功能
```

---

## 資料結構定義

（前面各階段已包含，此處整合供參考）

### Rust 結構體

```rust
// Case struct (完整版本，包含所有欄位)
#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct Case {
    id: i64,
    client_id: String,
    name: String,
    // ... (參考階段 1.2)
}

// FieldVisibilitySettings struct
#[derive(Serialize, Deserialize, Clone)]
struct FieldVisibilitySettings {
    // ... (參考階段 3.1)
}
```

### TypeScript 介面

```typescript
// Case interface (完整版本)
export interface Case {
    id: number;
    client_id: string;
    name: string;
    // ... (參考階段 4.1)
}

// FieldVisibilitySettings interface
export interface FieldVisibilitySettings {
    // ... (參考階段 4.1)
}
```

---

## 欄位元數據配置

（參考階段 4.2 的 `fieldConfig.ts`）

---

## UI/UX 設計規範

### Tab 導航樣式

```css
.tab-button {
  padding: 0.75rem 1.5rem;
  font-weight: 500;
  color: #6B7280;
  border-bottom: 2px solid transparent;
  transition: all 0.2s;
}

.tab-button:hover {
  color: #FF8B67;
  background-color: #FEF3F2;
}

.tab-button.active {
  color: #FF8B67;
  border-bottom-color: #FF8B67;
  font-weight: 600;
}
```

### 表單分類區塊樣式

```css
.category-section {
  padding: 1.5rem;
  margin-bottom: 1.5rem;
  background: white;
  border-radius: 0.75rem;
  border: 1px solid #E5E7EB;
}

.category-section h3 {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  margin-bottom: 1rem;
  font-size: 1.125rem;
  color: #1F2937;
}
```

### 欄位可見性設定樣式

（參考階段 2.3 的 `FormSettings.svelte` 樣式）

---

## 預設配置建議

### 預設啟用欄位（約 18 個）

✅ **基本資訊**
- client_id (必填)
- name (必填)
- gender
- birth_date
- identifier_no

✅ **聯絡方式**
- phone

✅ **緊急聯絡人**
- emergency_contact_name
- emergency_contact_phone

✅ **晤談資訊**
- recurr_day_of_week
- recurr_start_time
- is_flexible_time
- is_recorded

✅ **個案管理**
- case_status
- risk_level
- report_status
- case_manager

✅ **其他**
- remarks

### 預設停用欄位（約 23 個）

⬜ **進階聯絡資訊**
- email
- address

⬜ **緊急聯絡人詳細**
- emergency_contact_relation

⬜ **專業背景**
- occupation
- education_level

⬜ **晤談地點**
- counseling_location

⬜ **個案管理詳細**
- case_open_date
- case_close_date
- case_close_reason
- case_source

⬜ **服務資訊**
- service_plan

⬜ **臨床資訊**
- case_conceptualization
- psychiatric_diagnosis
- medication
- medical_history

⬜ **相關人員**
- related_person_name
- related_person_role
- professional_contact

⬜ **其他資訊**
- case_tags
- attachment_1
- attachment_2
- attachment_3

---
## 個案標籤篩選功能

> **此功能為 v1.6.0 的額外功能，與可配置欄位功能整合**

### 功能概述

在個案總覽頁面新增**側邊欄標籤面板**，讓使用者可以：
- 📊 查看所有已使用的標籤及其數量
- 🔍 點擊標籤快速篩選具有該標籤的個案
- 🏷️ 支援多標籤聯合篩選（AND/OR 邏輯）
- 🎨 標籤視覺化顯示（顏色標記）

### 使用情境

**情境 1：危機個案管理**
- 標籤：`自殺風險`、`家暴`、`緊急`
- 使用者點擊「自殺風險」標籤
- 系統立即篩選出所有具有此標籤的個案

**情境 2：專案分組**
- 標籤：`EAP專案`、`學校合作`、`私人個案`
- 使用者可快速切換不同專案的個案清單

**情境 3：追蹤特定議題**
- 標籤：`憂鬱症`、`焦慮症`、`失眠`
- 便於統計和追蹤特定心理健康議題的個案數量

### UI/UX 設計

#### 版面配置

```
┌─────────────────────────────────────────────────────────┐
│  TheraNotes - 個案總覽                                    │
├──────────────┬──────────────────────────────────────────┤
│              │  搜尋框 [_____________] 🔍                │
│  【標籤】     │                                          │
│              │  ┌─────────────┐ ┌─────────────┐        │
│  全部 (25)   │  │  個案卡片 1  │ │  個案卡片 2  │        │
│              │  │  王小明      │ │  李小華      │        │
│  🔴 自殺風險  │  │  #自殺風險   │ │  #焦慮症     │        │
│     (3)      │  │  #憂鬱症     │ │  #失眠       │        │
│              │  └─────────────┘ └─────────────┘        │
│  🟠 家暴     │                                          │
│     (2)      │  ┌─────────────┐ ┌─────────────┐        │
│              │  │  個案卡片 3  │ │  個案卡片 4  │        │
│  🟡 緊急     │  └─────────────┘ └─────────────┘        │
│     (1)      │                                          │
│              │  顯示 4 / 25 筆個案                       │
│  🟢 憂鬱症    │                                          │
│     (8)      │                                          │
│              │                                          │
│  🔵 焦慮症    │                                          │
│     (6)      │                                          │
│              │                                          │
│  🟣 EAP專案  │                                          │
│     (12)     │                                          │
│              │                                          │
│  + 管理標籤   │                                          │
│              │                                          │
└──────────────┴──────────────────────────────────────────┘
```

#### 側邊欄標籤面板設計

**特色：**
1. **標籤計數**：顯示每個標籤有多少個案
2. **顏色編碼**：不同類型的標籤使用不同顏色
3. **快速篩選**：點擊標籤即可篩選
4. **全部選項**：顯示所有個案（清除篩選）
5. **管理按鈕**：進入標籤管理介面

#### 標籤顏色系統

```typescript
// 預設標籤顏色（依據標籤名稱自動分配）
const TAG_COLORS = {
  // 危機相關 - 紅色系
  '自殺風險': '#EF4444',
  '家暴': '#DC2626',
  '緊急': '#B91C1C',

  // 診斷相關 - 藍/紫色系
  '憂鬱症': '#3B82F6',
  '焦慮症': '#8B5CF6',
  '強迫症': '#6366F1',

  // 專案相關 - 綠色系
  'EAP專案': '#10B981',
  '學校合作': '#059669',

  // 其他 - 灰色
  'default': '#6B7280'
};
```

### 資料結構

#### case_tags 欄位格式

```json
{
  "case_tags": "[\"自殺風險\", \"憂鬱症\", \"EAP專案\"]"
}
```

**儲存格式**：JSON 字串陣列
**解析方式**：使用 `JSON.parse()` 解析

#### 標籤統計資料結構（前端）

```typescript
interface TagStats {
  name: string;        // 標籤名稱
  count: number;       // 個案數量
  color: string;       // 顏色代碼
}

// 範例
const tagStats: TagStats[] = [
  { name: '自殺風險', count: 3, color: '#EF4444' },
  { name: '家暴', count: 2, color: '#DC2626' },
  { name: '憂鬱症', count: 8, color: '#3B82F6' },
  // ...
];
```

### 實作細節

#### 後端 (Rust)

**新增 Tauri Command：**

```rust
#[tauri::command]
fn get_all_tags_with_count(db_conn: State<DbConnection>) -> Result<Vec<TagStat>, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;

    // 查詢所有個案的標籤
    let mut stmt = conn.prepare(
        "SELECT case_tags FROM cases WHERE case_tags IS NOT NULL AND case_tags != ''"
    ).map_err(|e| e.to_string())?;

    let tags_iter = stmt.query_map([], |row| {
        let tags_json: String = row.get(0)?;
        Ok(tags_json)
    }).map_err(|e| e.to_string())?;

    // 統計標籤數量
    let mut tag_counts: std::collections::HashMap<String, i64> = std::collections::HashMap::new();

    for tags_result in tags_iter {
        if let Ok(tags_json) = tags_result {
            // 解析 JSON 陣列
            if let Ok(tags) = serde_json::from_str::<Vec<String>>(&tags_json) {
                for tag in tags {
                    *tag_counts.entry(tag).or_insert(0) += 1;
                }
            }
        }
    }

    // 轉換為 TagStat 陣列
    let mut result: Vec<TagStat> = tag_counts
        .into_iter()
        .map(|(name, count)| TagStat { name, count })
        .collect();

    // 按數量降序排序
    result.sort_by(|a, b| b.count.cmp(&a.count));

    Ok(result)
}

#[derive(Serialize)]
struct TagStat {
    name: String,
    count: i64,
}
```

**篩選個案的 Command：**

```rust
#[tauri::command]
fn filter_cases_by_tags(
    tags: Vec<String>,
    match_all: bool,  // true: AND, false: OR
    db_conn: State<DbConnection>
) -> Result<Vec<Case>, String> {
    let conn_lock = db_conn.0.lock().unwrap();
    let conn = conn_lock.as_ref().ok_or("資料庫未連接或未解鎖")?;

    // 查詢所有個案
    let mut stmt = conn.prepare("
        SELECT id, client_id, name, /* ... 所有欄位 */, case_tags
        FROM cases
        WHERE case_tags IS NOT NULL AND case_tags != ''
        ORDER BY created_at DESC
    ").map_err(|e| e.to_string())?;

    let cases_iter = stmt.query_map([], |row| {
        // 解析 Case（省略詳細映射）
        Ok(/* Case object */)
    }).map_err(|e| e.to_string())?;

    let mut filtered_cases = Vec::new();

    for case_result in cases_iter {
        if let Ok(case) = case_result {
            if let Some(case_tags_json) = &case.case_tags {
                if let Ok(case_tags) = serde_json::from_str::<Vec<String>>(case_tags_json) {
                    // 判斷是否符合篩選條件
                    let matches = if match_all {
                        // AND: 所有標籤都要包含
                        tags.iter().all(|tag| case_tags.contains(tag))
                    } else {
                        // OR: 包含任一標籤即可
                        tags.iter().any(|tag| case_tags.contains(tag))
                    };

                    if matches {
                        filtered_cases.push(case);
                    }
                }
            }
        }
    }

    Ok(filtered_cases)
}
```

#### 前端 (Svelte)

**TagSidebar.svelte（新建元件）：**

```svelte
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onMount } from 'svelte';

  interface TagStats {
    name: string;
    count: number;
  }

  let tags = $state<TagStats[]>([]);
  let selectedTags = $state<string[]>([]);
  let loading = $state(true);

  // Props
  let { onFilterChange } = $props<{
    onFilterChange: (tags: string[]) => void
  }>();

  // 標籤顏色映射
  const TAG_COLORS: Record<string, string> = {
    '自殺風險': '#EF4444',
    '家暴': '#DC2626',
    '緊急': '#B91C1C',
    '憂鬱症': '#3B82F6',
    '焦慮症': '#8B5CF6',
    'EAP專案': '#10B981',
  };

  onMount(async () => {
    await loadTags();
  });

  async function loadTags() {
    loading = true;
    try {
      tags = await invoke<TagStats[]>('get_all_tags_with_count');
    } catch (error) {
      console.error('載入標籤失敗:', error);
    } finally {
      loading = false;
    }
  }

  function toggleTag(tagName: string) {
    if (selectedTags.includes(tagName)) {
      selectedTags = selectedTags.filter(t => t !== tagName);
    } else {
      selectedTags = [...selectedTags, tagName];
    }
    onFilterChange(selectedTags);
  }

  function clearFilters() {
    selectedTags = [];
    onFilterChange([]);
  }

  function getTagColor(tagName: string): string {
    return TAG_COLORS[tagName] || '#6B7280';
  }

  // 計算總個案數
  $derived totalCount = tags.reduce((sum, tag) => sum + tag.count, 0);
</script>

<div class="tag-sidebar">
  <div class="sidebar-header">
    <h3>標籤篩選</h3>
    {#if selectedTags.length > 0}
      <button class="clear-btn" onclick={clearFilters}>
        清除 (x{selectedTags.length})
      </button>
    {/if}
  </div>

  {#if loading}
    <div class="loading">載入中...</div>
  {:else}
    <div class="tag-list">
      <!-- 全部選項 -->
      <button
        class="tag-item"
        class:active={selectedTags.length === 0}
        onclick={clearFilters}
      >
        <span class="tag-dot" style="background: #6B7280;"></span>
        <span class="tag-name">全部</span>
        <span class="tag-count">({totalCount})</span>
      </button>

      <!-- 標籤列表 -->
      {#each tags as tag}
        <button
          class="tag-item"
          class:active={selectedTags.includes(tag.name)}
          onclick={() => toggleTag(tag.name)}
        >
          <span class="tag-dot" style="background: {getTagColor(tag.name)};"></span>
          <span class="tag-name">{tag.name}</span>
          <span class="tag-count">({tag.count})</span>
        </button>
      {/each}

      {#if tags.length === 0}
        <div class="empty-state">
          <p>尚無標籤</p>
          <p class="hint">在個案資料中新增標籤後，這裡會顯示標籤列表</p>
        </div>
      {/if}
    </div>
  {/if}

  <!-- 管理標籤按鈕 -->
  <div class="sidebar-footer">
    <button class="manage-tags-btn">
      + 管理標籤
    </button>
  </div>
</div>

<style>
  .tag-sidebar {
    width: 220px;
    height: 100%;
    background: #FFFFFF;
    border-right: 1px solid #E5E7EB;
    display: flex;
    flex-direction: column;
  }

  .sidebar-header {
    padding: 1rem;
    border-bottom: 1px solid #E5E7EB;
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .sidebar-header h3 {
    font-size: 1rem;
    font-weight: 600;
    color: #1F2937;
  }

  .clear-btn {
    font-size: 0.75rem;
    color: #FF8B67;
    padding: 0.25rem 0.5rem;
    border-radius: 0.25rem;
    transition: background 0.2s;
  }

  .clear-btn:hover {
    background: #FEF3F2;
  }

  .tag-list {
    flex: 1;
    overflow-y: auto;
    padding: 0.5rem;
  }

  .tag-item {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.75rem;
    border-radius: 0.5rem;
    text-align: left;
    transition: all 0.2s;
    margin-bottom: 0.25rem;
  }

  .tag-item:hover {
    background: #F9FAFB;
  }

  .tag-item.active {
    background: #FEF3F2;
    border: 1px solid #FF8B67;
  }

  .tag-dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .tag-name {
    flex: 1;
    font-size: 0.875rem;
    color: #374151;
  }

  .tag-count {
    font-size: 0.75rem;
    color: #9CA3AF;
  }

  .empty-state {
    padding: 2rem 1rem;
    text-align: center;
    color: #9CA3AF;
  }

  .empty-state .hint {
    font-size: 0.75rem;
    margin-top: 0.5rem;
  }

  .sidebar-footer {
    padding: 1rem;
    border-top: 1px solid #E5E7EB;
  }

  .manage-tags-btn {
    width: 100%;
    padding: 0.75rem;
    background: #F9FAFB;
    color: #374151;
    border-radius: 0.5rem;
    font-size: 0.875rem;
    font-weight: 500;
    transition: all 0.2s;
  }

  .manage-tags-btn:hover {
    background: #F3F4F6;
  }

  .loading {
    padding: 2rem;
    text-align: center;
    color: #9CA3AF;
  }
</style>
```

**整合到個案總覽頁面：**

```svelte
<script lang="ts">
  import TagSidebar from './TagSidebar.svelte';
  import { invoke } from '@tauri-apps/api/core';

  let cases = $state<Case[]>([]);
  let filteredCases = $state<Case[]>([]);
  let activeTags = $state<string[]>([]);

  async function handleTagFilterChange(tags: string[]) {
    activeTags = tags;

    if (tags.length === 0) {
      // 顯示所有個案
      filteredCases = cases;
    } else {
      // 使用後端篩選
      try {
        filteredCases = await invoke<Case[]>('filter_cases_by_tags', {
          tags: tags,
          matchAll: false  // OR 邏輯
        });
      } catch (error) {
        console.error('篩選失敗:', error);
      }
    }
  }
</script>

<div class="cases-overview">
  <!-- 側邊欄 -->
  <TagSidebar onFilterChange={handleTagFilterChange} />

  <!-- 主要內容區 -->
  <div class="main-content">
    <!-- 搜尋框、個案列表等 -->
    <div class="cases-list">
      {#each filteredCases as case}
        <CaseCard {case} />
      {/each}
    </div>

    <div class="status-bar">
      {#if activeTags.length > 0}
        顯示 {filteredCases.length} / {cases.length} 筆個案
        （篩選條件：{activeTags.join(', ')}）
      {:else}
        顯示 {cases.length} 筆個案
      {/if}
    </div>
  </div>
</div>
```

### 進階功能（可選）

#### 1. 標籤管理介面

允許使用者：
- 重新命名標籤
- 合併標籤
- 刪除標籤
- 批量修改個案標籤

#### 2. 標籤顏色自訂

讓使用者可以為不同標籤設定顏色。

#### 3. 標籤預設值

在「表單設定」中可以設定常用標籤清單，新增個案時可快速選擇。

#### 4. 標籤統計圖表

在首頁或統計頁面顯示標籤分布圓餅圖。

### 實作優先順序

**第一階段（必要功能）：v1.6.0**
- ✅ 標籤側邊欄顯示
- ✅ 標籤計數統計
- ✅ 點擊標籤篩選個案
- ✅ 多標籤篩選（OR 邏輯）

**第二階段（進階功能）：v1.7.0**
- ⏳ 標籤管理介面
- ⏳ 標籤顏色自訂
- ⏳ AND/OR 切換
- ⏳ 標籤統計圖表

### 注意事項

1. **效能考量**：
   - 標籤統計在每次載入個案列表時執行
   - 可考慮快取機制（當個案資料未變更時使用快取）

2. **資料一致性**：
   - 標籤儲存為 JSON 字串，需確保格式正確
   - 輸入標籤時自動去除前後空白
   - 避免重複標籤

3. **使用者體驗**：
   - 標籤列表按數量排序（最常用的在上方）
   - 提供「清除篩選」快速返回所有個案
   - 顯示目前篩選的個案數量

---


## 測試計劃

### 1. 單元測試

#### 資料庫遷移測試

```rust
#[test]
fn test_v6_to_v7_migration() {
    // 建立 v6 資料庫
    // 執行遷移
    // 驗證所有新欄位存在
    // 驗證舊資料完整
}
```

#### 欄位設定測試

```rust
#[test]
fn test_field_visibility_settings() {
    // 測試預設設定
    // 測試儲存設定
    // 測試載入設定
    // 測試重設設定
}
```

### 2. 整合測試

#### 完整流程測試

1. 啟動應用程式
2. 驗證資料庫自動遷移到 v7
3. 開啟設定頁面
4. 切換到「表單設定」Tab
5. 修改欄位可見性
6. 儲存設定
7. 開啟新增個案表單
8. 驗證只顯示已啟用的欄位
9. 填寫並提交表單
10. 驗證資料正確儲存到資料庫

#### 相容性測試

1. 使用 v1.5.4 建立一個包含資料的資料庫
2. 升級到 v1.6.0
3. 驗證資料庫自動遷移
4. 驗證舊資料完整且可正常讀取
5. 驗證新增個案功能正常

### 3. UI/UX 測試

- Tab 切換流暢度
- 表單載入速度
- 欄位配置介面易用性
- 附件選擇功能
- 錯誤處理

### 4. 效能測試

- 大量欄位時的表單渲染速度
- 欄位配置載入時間
- SQL 查詢效能（包含所有新欄位）

---

## 版本發布計劃

### 發布檢查清單

- [ ] 所有功能測試通過
- [ ] 資料庫遷移測試通過
- [ ] 相容性測試通過
- [ ] 效能測試通過
- [ ] 文檔已更新
- [ ] 版本號已更新
- [ ] 更新日誌已撰寫
- [ ] 安裝檔已建置
- [ ] 安裝檔已測試

### 發布流程

1. **完成開發與測試**
2. **更新版本號**（v1.6.0）
3. **建置發布檔案**
   ```bash
   npm run tauri build
   ```
4. **建立 Git Tag**
   ```bash
   git tag v1.6.0
   git push origin v1.6.0
   ```
5. **上傳到官網**
6. **發布公告**
   - 官網更新日誌
   - 通知現有使用者

### 發布後監控

- 監控使用者回饋
- 收集 Bug 報告
- 規劃 hotfix（如需要）

---

## 附錄

### 常見問題 (FAQ)

**Q: 升級到 v1.6.0 會影響現有資料嗎？**
A: 不會。資料庫會自動從 v6 遷移到 v7，所有舊資料都會完整保留。新欄位對舊資料來說都是 NULL。

**Q: 可以隱藏「個案代號」和「姓名」欄位嗎？**
A: 不行。這兩個欄位是必填的，永遠會顯示。

**Q: 欄位設定會影響已存在的個案嗎？**
A: 不會。欄位設定只影響表單顯示，不影響資料庫儲存。所有欄位的資料都會正常儲存。

**Q: 可以匯出自訂的欄位配置嗎？**
A: 目前版本還不支援，但已列入未來開發計劃。

**Q: 附件檔案會儲存在哪裡？**
A: 附件檔案不會複製或移動，只會儲存檔案的**完整路徑**。請確保檔案不要隨意移動或刪除。

### 技術參考

- **Tauri 文檔**: https://tauri.app/
- **Svelte 5 文檔**: https://svelte.dev/
- **SQLCipher**: https://www.zetetic.net/sqlcipher/
- **Rust SQLite**: https://docs.rs/rusqlite/

### 開發團隊聯絡方式

- **開發者**: Ori_Lee
- **Email**: contact@theranotes.net
- **官網**: https://theranotes.net/

---

**文檔結束**

> 本文檔由 TheraNotes 開發團隊製作
> 最後更新：2025-01-14
> 版本：1.0
