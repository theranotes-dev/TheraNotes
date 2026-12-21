<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onMount } from 'svelte';

  // 欄位可見性設定
  interface FieldVisibilitySettings {
    // 基本資訊
    show_client_id: boolean;
    show_name: boolean;
    show_gender: boolean;
    show_birth_date: boolean;
    show_identifier_no: boolean;

    // 聯絡方式
    show_phone: boolean;
    show_email: boolean;
    show_address: boolean;

    // 個案管理
    show_risk_level: boolean;
    show_report_status: boolean;
    show_case_status: boolean;
    show_case_manager: boolean;
    show_case_open_date: boolean;
    show_case_close_date: boolean;
    show_case_close_reason: boolean;
    show_case_source: boolean;
    show_leave_count: boolean;

    // 晤談資訊
    show_is_recorded: boolean;
    show_recurr_day_of_week: boolean;
    show_recurr_start_time: boolean;
    show_is_flexible_time: boolean;
    show_counseling_location: boolean;

    // 緊急聯絡人
    show_emergency_contact_name: boolean;
    show_emergency_contact_relation: boolean;
    show_emergency_contact_phone: boolean;

    // 專業背景
    show_occupation: boolean;
    show_education_level: boolean;
    show_department: boolean;

    // 家庭背景
    show_family_situation: boolean;
    show_family_genogram: boolean;

    // 服務資訊
    show_service_plan: boolean;

    // 臨床資訊
    show_case_conceptualization: boolean;
    show_psychiatric_diagnosis: boolean;
    show_medication: boolean;
    show_medical_history: boolean;

    // 相關人員
    show_related_person_name: boolean;
    show_related_person_role: boolean;
    show_professional_contact: boolean;

    // 其他資訊
    show_case_tags: boolean;
    show_remarks: boolean;
    show_attachment_1: boolean;
    show_attachment_2: boolean;
    show_attachment_3: boolean;
  }

  // 欄位元數據，用於分類和顯示
  interface FieldMetadata {
    key: keyof FieldVisibilitySettings;
    label: string;
    required: boolean;
    description?: string;
  }

  const fieldCategories: {
    category: string;
    fields: FieldMetadata[];
  }[] = [
    {
      category: '基本資訊',
      fields: [
        { key: 'show_client_id', label: '個案編號', required: true, description: '必填欄位' },
        { key: 'show_name', label: '姓名', required: true, description: '必填欄位' },
        { key: 'show_gender', label: '性別', required: false },
        { key: 'show_birth_date', label: '出生日期', required: false },
        { key: 'show_identifier_no', label: '身分證字號', required: false },
        { key: 'show_department', label: '系級', required: false }
      ]
    },
    {
      category: '聯絡方式',
      fields: [
        { key: 'show_phone', label: '電話', required: false },
        { key: 'show_email', label: 'Email', required: false },
        { key: 'show_address', label: '地址', required: false }
      ]
    },
    {
      category: '個案管理',
      fields: [
        { key: 'show_risk_level', label: '風險等級', required: false },
        { key: 'show_report_status', label: '通報狀態', required: false },
        { key: 'show_case_status', label: '個案狀態', required: false },
        { key: 'show_case_manager', label: '個案管理員', required: false },
        { key: 'show_case_open_date', label: '開案日期', required: false },
        { key: 'show_case_close_date', label: '結案日期', required: false },
        { key: 'show_case_close_reason', label: '結案原因', required: false },
        { key: 'show_case_source', label: '個案來源', required: false },
        {
          key: 'show_leave_count',
          label: '請假次數',
          required: false,
          description: '顯示該個案被標記請假的統計次數'
        }
      ]
    },
    {
      category: '晤談資訊',
      fields: [
        { key: 'show_is_recorded', label: '是否同意錄音', required: false },
        { key: 'show_recurr_day_of_week', label: '固定星期幾', required: false },
        { key: 'show_recurr_start_time', label: '固定開始時間', required: false },
        { key: 'show_is_flexible_time', label: '彈性時間', required: false },
        { key: 'show_counseling_location', label: '晤談地點', required: false }
      ]
    },
    {
      category: '緊急聯絡人',
      fields: [
        { key: 'show_emergency_contact_name', label: '姓名', required: false },
        { key: 'show_emergency_contact_relation', label: '關係', required: false },
        { key: 'show_emergency_contact_phone', label: '電話', required: false }
      ]
    },
    {
      category: '專業背景',
      fields: [
        { key: 'show_occupation', label: '職業', required: false },
        { key: 'show_education_level', label: '教育程度', required: false }
      ]
    },
    {
      category: '家庭背景',
      fields: [
        { key: 'show_family_situation', label: '家庭現況', required: false },
        { key: 'show_family_genogram', label: '家庭圖', required: false }
      ]
    },
    {
      category: '服務資訊',
      fields: [{ key: 'show_service_plan', label: '使用方案', required: false }]
    },
    {
      category: '臨床資訊',
      fields: [
        { key: 'show_case_conceptualization', label: '個案概念化', required: false },
        { key: 'show_psychiatric_diagnosis', label: '精神科診斷', required: false },
        { key: 'show_medication', label: '用藥情況', required: false },
        { key: 'show_medical_history', label: '病史', required: false }
      ]
    },
    {
      category: '相關人員',
      fields: [
        { key: 'show_related_person_name', label: '相關人員姓名', required: false },
        { key: 'show_related_person_role', label: '相關人員角色', required: false },
        { key: 'show_professional_contact', label: '專業聯絡人', required: false }
      ]
    },
    {
      category: '其他資訊',
      fields: [
        { key: 'show_case_tags', label: '個案標籤', required: false },
        { key: 'show_remarks', label: '備註', required: false },
        { key: 'show_attachment_1', label: '附件 1', required: false },
        { key: 'show_attachment_2', label: '附件 2', required: false },
        { key: 'show_attachment_3', label: '附件 3', required: false }
      ]
    }
  ];

  let settings = $state<FieldVisibilitySettings | null>(null);
  let loading = $state(false);
  let message = $state<{ type: 'success' | 'error' | 'info'; text: string } | null>(null);

  onMount(async () => {
    await loadSettings();
  });

  async function loadSettings() {
    loading = true;
    try {
      settings = await invoke<FieldVisibilitySettings>('get_field_visibility_settings');
    } catch (error) {
      console.error('載入欄位設定失敗:', error);
      showMessage('error', `載入設定失敗: ${error}`);
    } finally {
      loading = false;
    }
  }

  async function saveSettings() {
    if (!settings) return;

    loading = true;
    message = null;

    try {
      await invoke('save_field_visibility_settings', { settings });
      showMessage('success', '欄位設定已儲存');
    } catch (error) {
      console.error('儲存欄位設定失敗:', error);
      showMessage('error', `儲存失敗: ${error}`);
    } finally {
      loading = false;
    }
  }

  async function resetToDefaults() {
    loading = true;
    message = null;

    try {
      await invoke('reset_field_visibility_to_defaults');
      await loadSettings();
      showMessage('info', '已恢復為預設設定');
    } catch (error) {
      console.error('重設失敗:', error);
      showMessage('error', `重設失敗: ${error}`);
    } finally {
      loading = false;
    }
  }

  function selectAll() {
    if (!settings) return;

    for (const category of fieldCategories) {
      for (const field of category.fields) {
        if (!field.required) {
          settings[field.key] = true;
        }
      }
    }
  }

  function deselectAll() {
    if (!settings) return;

    for (const category of fieldCategories) {
      for (const field of category.fields) {
        if (!field.required) {
          settings[field.key] = false;
        }
      }
    }
  }

  function showMessage(type: 'success' | 'error' | 'info', text: string) {
    message = { type, text };
    setTimeout(() => {
      message = null;
    }, 5000);
  }
</script>

<div class="space-y-6">
  <div class="bg-cream-100 p-6 rounded-lg pb-20">
    <h3 class="text-lg font-semibold text-warm-gray-900 mb-4">表單欄位配置</h3>

    <!-- 操作按鈕 -->
    <div class="flex gap-2 mb-6">
      <button
        onclick={selectAll}
        disabled={loading || !settings}
        class="px-4 py-2 bg-green-600 hover:bg-green-700 text-white text-sm font-medium rounded-lg transition-colors disabled:opacity-50"
      >
        全選
      </button>
      <button
        onclick={deselectAll}
        disabled={loading || !settings}
        class="px-4 py-2 bg-orange-600 hover:bg-orange-700 text-white text-sm font-medium rounded-lg transition-colors disabled:opacity-50"
      >
        取消全選
      </button>
      <button
        onclick={resetToDefaults}
        disabled={loading}
        class="px-4 py-2 bg-warm-gray-500 hover:bg-warm-gray-600 text-white text-sm font-medium rounded-lg transition-colors disabled:opacity-50"
      >
        {loading ? '處理中...' : '恢復預設'}
      </button>
    </div>

    <!-- 欄位選項 -->
    {#if settings}
      <div class="space-y-6">
        {#each fieldCategories as { category, fields }}
          <div class="bg-cream-50 p-4 rounded-lg border border-warm-gray-200">
            <h4 class="font-semibold text-warm-gray-900 mb-3">{category}</h4>
            <div class="space-y-2">
              {#each fields as field}
                <label
                  class="flex items-center gap-3 p-2 rounded hover:bg-cream-100 cursor-pointer transition-colors {field.required
                    ? 'opacity-50'
                    : ''}"
                >
                  <input
                    type="checkbox"
                    bind:checked={settings[field.key]}
                    disabled={field.required || loading}
                    class="w-4 h-4"
                  />
                  <div class="flex-1">
                    <span class="text-sm font-medium text-warm-gray-800">{field.label}</span>
                    {#if field.description}
                      <span class="ml-2 text-xs text-warm-gray-500">({field.description})</span>
                    {/if}
                  </div>
                  {#if field.required}
                    <span class="px-2 py-0.5 bg-red-100 text-red-800 text-xs rounded">必填</span>
                  {/if}
                </label>
              {/each}
            </div>
          </div>
        {/each}
      </div>
    {:else}
      <div class="text-center py-8">
        <p class="text-warm-gray-500">載入中...</p>
      </div>
    {/if}

    <!-- 說明 -->
    <div class="mt-6 bg-blue-50 p-4 rounded-lg border border-blue-200 text-sm text-warm-gray-700">
      <p class="font-medium mb-2">📌 使用說明：</p>
      <ul class="space-y-1 text-xs">
        <li>• 勾選的欄位會在新增/編輯個案表單中顯示</li>
        <li>• 未勾選的欄位將被隱藏，不會出現在表單中</li>
        <li>• 「個案編號」和「姓名」為必填欄位，無法取消</li>
        <li>• 變更後點選「儲存設定」才會生效</li>
        <li>• 設定後請重新進入新增或編輯個案的表單</li>
      </ul>
    </div>
    <div
      class="sticky bottom-0 left-0 right-0 flex justify-end mt-6 pt-4 from-cream-100 via-cream-100 to-transparent"
    >
      <button
        onclick={saveSettings}
        disabled={loading || !settings}
        class="px-6 py-2 bg-brand-primary hover:bg-brand-primary-dark text-white text-sm font-medium rounded-lg shadow-lg transition-colors disabled:opacity-50"
      >
        {loading ? '儲存中...' : '儲存設定'}
      </button>
    </div>
  </div>
  {#if message}
    <div
      class="fixed top-48 left-1/2 -translate-x-1/2 z-50 px-6 py-4 rounded-lg shadow-lg {message.type ===
      'success'
        ? 'bg-green-100 text-green-800'
        : message.type === 'error'
          ? 'bg-red-100 text-red-800'
          : 'bg-blue-100 text-blue-800'}"
    >
      {message.text}
    </div>
  {/if}
</div>
