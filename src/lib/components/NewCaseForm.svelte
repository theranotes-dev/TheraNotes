<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { ask, message } from '@tauri-apps/plugin-dialog';
  import { onDestroy, onMount } from 'svelte';
  import { createDraft } from '#lib/drafts.ts';
  import {
    FIELD_CONFIGS,
    CATEGORY_ORDER,
    snakeToCamel,
    type FieldMetadata
  } from '#lib/fieldConfig.ts';
  import AttachmentUploader, { type PendingFile } from './AttachmentUploader.svelte';

  // Props
  let { onCaseAdded }: { onCaseAdded: () => void } = $props();

  // 必填欄位（固定顯示）
  let clientId = $state('');
  let name = $state('');

  // 待上傳的附件
  let pendingAttachment1 = $state<PendingFile | null>(null);
  let pendingAttachment2 = $state<PendingFile | null>(null);
  let pendingAttachment3 = $state<PendingFile | null>(null);
  let pendingFamilyGenogram = $state<PendingFile | null>(null);

  // 動態欄位狀態（使用 Record 來儲存所有欄位值）
  let formData = $state<Record<string, any>>({
    gender: '其他',
    birth_date: '',
    identifier_no: '',
    phone: '',
    email: '',
    address: '',
    risk_level: '低',
    report_status: '未通報',
    case_status: '晤談中',
    case_manager: '',
    case_open_date: '',
    case_close_date: '',
    case_close_reason: '',
    case_source: '',
    is_recorded: 0,
    recurr_day_of_week: null,
    recurr_start_time: '',
    is_flexible_time: 0,
    counseling_location: '',
    emergency_contact_name: '',
    emergency_contact_relation: '',
    emergency_contact_phone: '',
    occupation: '',
    education_level: '',
    department: '',
    family_situation: '',
    family_genogram: '',
    service_plan: '',
    case_conceptualization: '',
    psychiatric_diagnosis: '',
    medication: '',
    medical_history: '',
    related_person_name: '',
    related_person_role: '',
    professional_contact: '',
    case_tags: '',
    remarks: '',
    attachment_1: '',
    attachment_2: '',
    attachment_3: ''
  });

  // 欄位可見性設定
  interface FieldVisibilitySettings {
    [key: string]: boolean;
  }

  let fieldVisibility = $state<FieldVisibilitySettings>({});
  let isLoadingSettings = $state(true);

  // 表單元素引用
  let formElement: HTMLFormElement;

  // 自動儲存的草稿存在加密資料庫
  const draft = createDraft({ kind: 'new_case' });
  // 草稿讀取與詢問結束後才開始自動儲存
  let isDraftReady = $state(false);

  // 載入欄位可見性設定
  async function loadFieldVisibilitySettings() {
    try {
      const settings = await invoke<FieldVisibilitySettings>('get_field_visibility_settings');
      fieldVisibility = settings;
    } catch (error) {
      console.error('載入欄位可見性設定失敗:', error);
      // 使用預設值：全部顯示
      fieldVisibility = {};
      FIELD_CONFIGS.forEach((field) => {
        fieldVisibility[`show_${field.name}`] = true;
      });
    } finally {
      isLoadingSettings = false;
    }
  }

  // 檢查欄位是否應該顯示
  function isFieldVisible(fieldName: string): boolean {
    const key = `show_${fieldName}`;
    return fieldVisibility[key] !== false; // 預設顯示
  }

  // 取得分類下的可見欄位（排除 displayOnly 欄位）
  function getVisibleFieldsInCategory(category: string): FieldMetadata[] {
    return FIELD_CONFIGS.filter(
      (field) => field.category === category && isFieldVisible(field.name) && !field.displayOnly
    );
  }

  // 載入自動儲存的資料
  onMount(() => {
    // 先載入欄位可見性設定
    loadFieldVisibilitySettings();

    // 載入自動儲存
    (async () => {
      try {
        const saved = await draft.load();
        if (saved === null) return;

        let data;
        try {
          data = JSON.parse(saved);
        } catch {
          await draft.discard();
          return;
        }

        const shouldRestore = await ask('偵測到未完成的個案資料，是否要恢復？', {
          title: '恢復資料',
          kind: 'info'
        });

        if (shouldRestore) {
          clientId = data.clientId || '';
          name = data.name || '';
          Object.keys(formData).forEach((key) => {
            if (data[key] !== undefined) {
              formData[key] = data[key];
            }
          });
        } else {
          // 使用者選擇不恢復，清除草稿並重置表單
          await draft.discard();
          resetForm();
        }
      } catch {
        console.error('恢復自動儲存失敗');
      } finally {
        isDraftReady = true;
      }
    })();

    // 監聽 Ctrl+S 存檔事件
    function handleSaveEvent(event: Event) {
      // 只有當前表單的父容器可見時才提交
      if (formElement && formElement.offsetParent !== null) {
        handleSubmit();
      }
    }

    window.addEventListener('app-save-trigger', handleSaveEvent);

    return () => {
      window.removeEventListener('app-save-trigger', handleSaveEvent);
    };
  });

  // 離開表單時，把還沒寫入的草稿寫入資料庫
  onDestroy(() => {
    void draft.flush();
  });

  // 監聽表單變更，自動儲存
  $effect(() => {
    if (!isDraftReady) return;
    // 只有當有內容時才儲存
    if (clientId || name) {
      const saveData = {
        clientId,
        name,
        ...formData
      };
      draft.save(JSON.stringify(saveData));
    }
  });

  // 重置表單
  function resetForm() {
    clientId = '';
    name = '';
    // 清除待上傳的附件
    pendingAttachment1 = null;
    pendingAttachment2 = null;
    pendingAttachment3 = null;
    pendingFamilyGenogram = null;
    formData = {
      gender: '其他',
      birth_date: '',
      identifier_no: '',
      phone: '',
      email: '',
      address: '',
      risk_level: '低',
      report_status: '未通報',
      case_status: '晤談中',
      case_manager: '',
      case_open_date: '',
      case_close_date: '',
      case_close_reason: '',
      case_source: '',
      is_recorded: 0,
      recurr_day_of_week: null,
      recurr_start_time: '',
      is_flexible_time: 0,
      counseling_location: '',
      emergency_contact_name: '',
      emergency_contact_relation: '',
      emergency_contact_phone: '',
      occupation: '',
      education_level: '',
      department: '',
      family_situation: '',
      family_genogram: '',
      service_plan: '',
      case_conceptualization: '',
      psychiatric_diagnosis: '',
      medication: '',
      medical_history: '',
      related_person_name: '',
      related_person_role: '',
      professional_contact: '',
      case_tags: '',
      remarks: '',
      attachment_1: '',
      attachment_2: '',
      attachment_3: ''
    };
  }

  // 處理雙擊事件：自動生成個案代號
  async function handleClientIdDblClick() {
    try {
      // 1. 獲取當前資料庫個案總數
      const caseCount = await invoke<number>('get_case_count');

      // 2. 計算民國年份（西元年 - 1911）
      const now = new Date();
      const rocYear = now.getFullYear() - 1911;

      // 3. 計算流水號（現有個案數+1），至少三位數
      const serialNumber = (caseCount + 1).toString().padStart(3, '0');

      // 4. 組合成個案代號
      const newClientId = `${rocYear}${serialNumber}`;

      // 5. 填入欄位
      clientId = newClientId;
    } catch (error) {
      console.error('自動生成個案代號失敗:', error);
      await message(`自動生成個案代號失敗：${error}`, {
        title: 'TheraNotes',
        kind: 'error'
      });
    }
  }

  // 上傳待處理的檔案：存進資料庫，並把參照寫入新個案的對應欄位
  async function uploadPendingFile(
    pending: PendingFile,
    caseId: number,
    slot: string
  ): Promise<string> {
    if (pending.type === 'file' && pending.filePath) {
      return invoke<string>('upload_attachment', {
        filePath: pending.filePath,
        caseId,
        slot
      });
    } else if (pending.type === 'paste' && pending.fileData && pending.fileName) {
      return invoke<string>('upload_pasted_image', {
        imageData: pending.fileData,
        fileName: pending.fileName,
        caseId,
        slot
      });
    }
    throw new Error('無效的待上傳檔案資訊');
  }

  // 提交表單
  async function handleSubmit(event?: Event) {
    event?.preventDefault();

    // 簡單的必填驗證
    if (!clientId || !name) {
      await message('個案代號、姓名為必填欄位！', {
        title: 'TheraNotes',
        kind: 'error'
      });
      return;
    }

    try {
      // 準備提交資料
      const submitData: Record<string, any> = {
        clientId,
        name
      };

      // 處理所有動態欄位
      FIELD_CONFIGS.forEach((field) => {
        const camelName = snakeToCamel(field.name);
        let value = formData[field.name];

        // 處理特殊欄位類型
        if (field.name === 'is_recorded' || field.name === 'is_flexible_time') {
          // 從字串選項轉換為布林值
          if (value === '是') value = true;
          else if (value === '否') value = false;
          else value = value ? true : false;
        } else if (field.name === 'recurr_day_of_week') {
          // 轉換為數字或 null
          value = value ? parseInt(value, 10) : null;
        } else if (field.name === 'birth_date' || field.name === 'identifier_no') {
          // 這些欄位在 Rust 後端是必填的 String 類型，不能為 null
          // 如果是空字串，就保持空字串
          value = value || '';
        } else if (value === '') {
          // 其他欄位空字串轉換為 null
          value = null;
        }

        submitData[camelName] = value;
      });

      const newCaseId = await invoke<number>('add_case', submitData);

      // 附件要等個案建立後才能存入（附件屬於個案）
      const pendingUploads: [PendingFile | null, string, string][] = [
        [pendingAttachment1, 'attachment_1', '附件1'],
        [pendingAttachment2, 'attachment_2', '附件2'],
        [pendingAttachment3, 'attachment_3', '附件3'],
        [pendingFamilyGenogram, 'family_genogram', '家庭圖']
      ];
      const failedUploads: string[] = [];
      for (const [pending, slot, label] of pendingUploads) {
        if (!pending) continue;
        try {
          await uploadPendingFile(pending, newCaseId, slot);
        } catch (error) {
          failedUploads.push(`${label}：${error}`);
        }
      }

      if (failedUploads.length > 0) {
        await message(`個案已新增，但以下附件未能儲存：\n${failedUploads.join('\n')}`, {
          title: 'TheraNotes',
          kind: 'warning'
        });
      } else {
        await message('成功新增個案！', {
          title: 'TheraNotes',
          kind: 'info'
        });
      }

      // 清除自動儲存
      await draft.discard();

      // 重置表單
      resetForm();

      // 呼叫父元件傳來的方法，來重新整理列表！
      onCaseAdded();
    } catch (error) {
      console.error(error);
      await message(`新增個案失敗：${error}`, {
        title: 'TheraNotes',
        kind: 'error'
      });
    }
  }

  // 取得欄位值（用於 checkbox 類型）
  function getFieldValue(fieldName: string): any {
    const value = formData[fieldName];
    if (fieldName === 'is_recorded' || fieldName === 'is_flexible_time') {
      return value === 1 || value === '是';
    }
    return value;
  }

  // 設定欄位值（用於 checkbox 類型）
  function setFieldValue(fieldName: string, value: any) {
    if (fieldName === 'is_recorded' || fieldName === 'is_flexible_time') {
      formData[fieldName] = value ? 1 : 0;
    } else {
      formData[fieldName] = value;
    }
  }
</script>

<form
  bind:this={formElement}
  onsubmit={handleSubmit}
  class="space-y-6 bg-cream-50 p-6 rounded-xl border border-warm-gray-200"
>
  {#if isLoadingSettings}
    <div class="text-center py-8">
      <p class="text-warm-gray-600">載入設定中...</p>
    </div>
  {:else}
    <!-- 必填欄位（固定顯示） -->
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

    <!-- 動態欄位（依分類渲染） -->
    {#each CATEGORY_ORDER as category}
      {@const visibleFields = getVisibleFieldsInCategory(category)}
      {#if visibleFields.length > 0}
        <div class="space-y-4">
          <h3 class="text-md font-semibold text-warm-gray-800 border-b border-warm-gray-300 pb-2">
            {category}
          </h3>
          <div class="grid grid-cols-1 md:grid-cols-2 gap-x-6 gap-y-6">
            {#each visibleFields as field}
              {#if field.type === 'text'}
                <div
                  class="form-field {field.name === 'address' ||
                  field.name === 'case_source' ||
                  field.name === 'counseling_location'
                    ? 'md:col-span-2'
                    : ''}"
                >
                  <label for={field.name} class="block text-sm font-medium text-warm-gray-700">
                    {field.label}{#if field.required}
                      *{/if}
                    {#if field.hint}<span class="text-xs text-warm-gray-500">
                        ({field.hint})
                      </span>{/if}
                  </label>
                  <input
                    type="text"
                    id={field.name}
                    bind:value={formData[field.name]}
                    placeholder={field.placeholder || ''}
                    class="mt-1 block w-full rounded-lg border-warm-gray-300 py-3 px-3 bg-cream-100 text-warm-gray-900 shadow-sm focus:border-brand-primary focus:ring-2 focus:ring-brand-primary sm:text-sm transition"
                  />
                </div>
              {:else if field.type === 'select'}
                {#if field.name === 'is_recorded' || field.name === 'is_flexible_time'}
                  <!-- Checkbox 類型的 select -->
                  <div class="flex items-center">
                    <input
                      type="checkbox"
                      id={field.name}
                      checked={getFieldValue(field.name)}
                      onchange={(e) => setFieldValue(field.name, e.currentTarget.checked)}
                      class="h-5 w-5 rounded border-warm-gray-300 text-brand-primary focus:ring-2 focus:ring-brand-primary transition"
                    />
                    <label for={field.name} class="ml-2 block text-sm text-warm-gray-900">
                      {field.label}
                    </label>
                  </div>
                {:else}
                  <!-- 一般 select -->
                  <div class="form-field">
                    <label for={field.name} class="block text-sm font-medium text-warm-gray-700">
                      {field.label}{#if field.required}
                        *{/if}
                    </label>
                    <select
                      id={field.name}
                      bind:value={formData[field.name]}
                      class="mt-1 block w-full rounded-lg border-warm-gray-300 py-3 px-3 bg-cream-100 text-warm-gray-900 shadow-sm focus:border-brand-primary focus:ring-2 focus:ring-brand-primary sm:text-sm transition"
                    >
                      {#if field.options}
                        {#each field.options as option}
                          <option value={option}>{option}</option>
                        {/each}
                      {/if}
                    </select>
                  </div>
                {/if}
              {:else if field.type === 'date'}
                <div class="form-field">
                  <label for={field.name} class="block text-sm font-medium text-warm-gray-700">
                    {field.label}{#if field.required}
                      *{/if}
                  </label>
                  <input
                    type="date"
                    id={field.name}
                    bind:value={formData[field.name]}
                    class="mt-1 block w-full rounded-lg border-warm-gray-300 py-3 px-3 bg-cream-100 text-warm-gray-900 shadow-sm focus:border-brand-primary focus:ring-2 focus:ring-brand-primary sm:text-sm transition"
                  />
                </div>
              {:else if field.type === 'time'}
                <div class="form-field">
                  <label for={field.name} class="block text-sm font-medium text-warm-gray-700">
                    {field.label}{#if field.required}
                      *{/if}
                  </label>
                  <input
                    type="time"
                    id={field.name}
                    bind:value={formData[field.name]}
                    disabled={field.name === 'recurr_start_time' &&
                      getFieldValue('is_flexible_time')}
                    class="mt-1 block w-full rounded-lg border-warm-gray-300 py-3 px-3 bg-cream-100 text-warm-gray-900 shadow-sm focus:border-brand-primary focus:ring-2 focus:ring-brand-primary sm:text-sm transition disabled:opacity-50 disabled:cursor-not-allowed"
                  />
                </div>
              {:else if field.type === 'number'}
                <div class="form-field">
                  <label for={field.name} class="block text-sm font-medium text-warm-gray-700">
                    {field.label}{#if field.required}
                      *{/if}
                  </label>
                  <input
                    type="number"
                    id={field.name}
                    bind:value={formData[field.name]}
                    min={field.min}
                    max={field.max}
                    placeholder={field.placeholder || ''}
                    disabled={field.name === 'recurr_day_of_week' &&
                      getFieldValue('is_flexible_time')}
                    class="mt-1 block w-full rounded-lg border-warm-gray-300 py-3 px-3 bg-cream-100 text-warm-gray-900 shadow-sm focus:border-brand-primary focus:ring-2 focus:ring-brand-primary sm:text-sm transition disabled:opacity-50 disabled:cursor-not-allowed"
                  />
                </div>
              {:else if field.type === 'textarea'}
                <div class="form-field md:col-span-2">
                  <label for={field.name} class="block text-sm font-medium text-warm-gray-700">
                    {field.label}{#if field.required}
                      *{/if}
                  </label>
                  <textarea
                    id={field.name}
                    bind:value={formData[field.name]}
                    rows={field.rows || 3}
                    placeholder={field.placeholder || ''}
                    class="mt-1 block w-full rounded-lg border-warm-gray-300 py-3 px-3 bg-cream-100 text-warm-gray-900 placeholder-warm-gray-400 shadow-sm focus:border-brand-primary focus:ring-2 focus:ring-brand-primary sm:text-sm transition"
                  ></textarea>
                </div>
              {:else if field.type === 'file'}
                <div class="form-field md:col-span-2">
                  {#if field.name === 'attachment_1'}
                    <AttachmentUploader
                      caseName={name || '新個案'}
                      fieldLabel={field.label}
                      bind:currentPath={formData[field.name]}
                      bind:pendingUpload={pendingAttachment1}
                      onDeleteSuccess={() => {
                        formData[field.name] = '';
                      }}
                    />
                  {:else if field.name === 'attachment_2'}
                    <AttachmentUploader
                      caseName={name || '新個案'}
                      fieldLabel={field.label}
                      bind:currentPath={formData[field.name]}
                      bind:pendingUpload={pendingAttachment2}
                      onDeleteSuccess={() => {
                        formData[field.name] = '';
                      }}
                    />
                  {:else if field.name === 'attachment_3'}
                    <AttachmentUploader
                      caseName={name || '新個案'}
                      fieldLabel={field.label}
                      bind:currentPath={formData[field.name]}
                      bind:pendingUpload={pendingAttachment3}
                      onDeleteSuccess={() => {
                        formData[field.name] = '';
                      }}
                    />
                  {:else if field.name === 'family_genogram'}
                    <AttachmentUploader
                      caseName={name || '新個案'}
                      fieldLabel={field.label}
                      bind:currentPath={formData[field.name]}
                      bind:pendingUpload={pendingFamilyGenogram}
                      onDeleteSuccess={() => {
                        formData[field.name] = '';
                      }}
                    />
                  {/if}
                </div>
              {/if}
            {/each}
          </div>
        </div>
      {/if}
    {/each}

    <!-- 提交按鈕 -->
    <div class="flex justify-end pt-4">
      <button
        type="submit"
        class="bg-brand-primary hover:bg-brand-coral-light text-white font-semibold py-3 px-6 rounded-lg shadow-md hover:shadow-lg transition-all"
      >
        儲存個案
      </button>
    </div>
  {/if}
</form>

<style>
  /* 分類標題樣式 */
  h3 {
    margin-top: 1.5rem;
  }

  h3:first-of-type {
    margin-top: 0;
  }
</style>
