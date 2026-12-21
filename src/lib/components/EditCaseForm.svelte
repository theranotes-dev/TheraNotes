<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { ask } from '@tauri-apps/plugin-dialog';
  import { onDestroy, onMount } from 'svelte';
  import { createDraft } from '#lib/drafts.ts';
  import type { Case } from '#lib/types.ts';
  import {
    FIELD_CONFIGS,
    CATEGORY_ORDER,
    snakeToCamel,
    type FieldMetadata
  } from '#lib/fieldConfig.ts';
  import AttachmentUploader, { type PendingFile } from './AttachmentUploader.svelte';

  // Props
  let {
    caseData,
    onCaseUpdated,
    onCancel
  }: {
    caseData: Case;
    onCaseUpdated: () => void;
    onCancel: () => void;
  } = $props();

  // 必填欄位（固定顯示）
  let clientId = $state(caseData.client_id);
  let name = $state(caseData.name);

  // 動態欄位狀態（使用 Record 來儲存所有欄位值）
  let formData = $state<Record<string, any>>({});

  // 待上傳的附件
  let pendingAttachment1 = $state<PendingFile | null>(null);
  let pendingAttachment2 = $state<PendingFile | null>(null);
  let pendingAttachment3 = $state<PendingFile | null>(null);
  let pendingFamilyGenogram = $state<PendingFile | null>(null);

  // 初始化 formData
  function initializeFormData() {
    formData = {
      gender: caseData.gender || '其他',
      birth_date: caseData.birth_date || '',
      identifier_no: caseData.identifier_no || '',
      phone: caseData.phone || '',
      email: caseData.email || '',
      address: caseData.address || '',
      risk_level: caseData.risk_level || '低',
      report_status: caseData.report_status || '未通報',
      case_status: caseData.case_status || '晤談中',
      case_manager: caseData.case_manager || '',
      case_open_date: caseData.case_open_date || '',
      case_close_date: caseData.case_close_date || '',
      case_close_reason: caseData.case_close_reason || '',
      case_source: caseData.case_source || '',
      is_recorded: caseData.is_recorded || 0,
      recurr_day_of_week: caseData.recurr_day_of_week || null,
      recurr_start_time: caseData.recurr_start_time || '',
      is_flexible_time: caseData.is_flexible_time || 0,
      counseling_location: caseData.counseling_location || '',
      emergency_contact_name: caseData.emergency_contact_name || '',
      emergency_contact_relation: caseData.emergency_contact_relation || '',
      emergency_contact_phone: caseData.emergency_contact_phone || '',
      occupation: caseData.occupation || '',
      education_level: caseData.education_level || '',
      department: caseData.department || '',
      family_situation: caseData.family_situation || '',
      family_genogram: caseData.family_genogram || '',
      service_plan: caseData.service_plan || '',
      case_conceptualization: caseData.case_conceptualization || '',
      psychiatric_diagnosis: caseData.psychiatric_diagnosis || '',
      medication: caseData.medication || '',
      medical_history: caseData.medical_history || '',
      related_person_name: caseData.related_person_name || '',
      related_person_role: caseData.related_person_role || '',
      professional_contact: caseData.professional_contact || '',
      case_tags: caseData.case_tags || '',
      remarks: caseData.remarks || '',
      attachment_1: caseData.attachment_1 || '',
      attachment_2: caseData.attachment_2 || '',
      attachment_3: caseData.attachment_3 || ''
    };
  }

  // 初始化時載入資料
  initializeFormData();

  // 欄位可見性設定
  interface FieldVisibilitySettings {
    [key: string]: boolean;
  }

  let fieldVisibility = $state<FieldVisibilitySettings>({});
  let isLoadingSettings = $state(true);

  // 表單元素引用
  let formElement: HTMLFormElement;

  // 自動儲存的草稿存在加密資料庫（一位個案一份）
  const draft = createDraft({ kind: 'edit_case', caseId: caseData.id });
  // 草稿讀取與詢問結束後才開始自動儲存
  let isDraftReady = $state(false);
  // 表單尚未修改時的內容，用來判斷有沒有需要暫存的變更
  let pristineContent = '';
  // 資料庫裡目前是否有這份表單的草稿
  let hasStoredDraft = false;

  function draftContent(): string {
    return JSON.stringify({ clientId, name, ...formData });
  }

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

  // 監聽 Ctrl+S 存檔事件
  onMount(() => {
    // 先載入欄位可見性設定
    loadFieldVisibilitySettings();

    pristineContent = draftContent();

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

        const shouldRestore = await ask('偵測到此個案有未儲存的編輯，是否要恢復？', {
          title: '恢復資料',
          kind: 'info'
        });

        if (shouldRestore) {
          hasStoredDraft = true;
          clientId = data.clientId || caseData.client_id;
          name = data.name || caseData.name;
          Object.keys(formData).forEach((key) => {
            if (data[key] !== undefined) {
              formData[key] = data[key];
            }
          });
        } else {
          // 使用者選擇不恢復，清除草稿並重置為原始個案資料
          await draft.discard();
          initializeFormData();
        }
      } catch {
        console.error('恢復自動儲存失敗');
      } finally {
        isDraftReady = true;
      }
    })();

    function handleSaveEvent() {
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

  // 自動儲存表單變更
  $effect(() => {
    const content = draftContent();
    if (!isDraftReady) return;

    if (content !== pristineContent) {
      hasStoredDraft = true;
      draft.save(content);
    } else if (hasStoredDraft) {
      // 改回原本的內容：沒有需要保留的草稿
      hasStoredDraft = false;
      void draft.discard();
    }
  });

  // 上傳待處理的檔案
  async function uploadPendingFile(pending: PendingFile): Promise<string> {
    if (pending.type === 'file' && pending.filePath) {
      // 從檔案路徑上傳
      const relativePath = await invoke<string>('upload_attachment', {
        filePath: pending.filePath,
        caseId: caseData.id
      });
      return relativePath;
    } else if (pending.type === 'paste' && pending.fileData && pending.fileName) {
      // 從貼上的數據上傳
      const relativePath = await invoke<string>('upload_pasted_image', {
        imageData: pending.fileData,
        fileName: pending.fileName,
        caseId: caseData.id
      });
      return relativePath;
    }
    throw new Error('無效的待上傳檔案資訊');
  }

  // 提交表單
  async function handleSubmit() {
    // 簡單的必填驗證
    if (!clientId || !name) {
      alert('個案代號、姓名為必填欄位！');
      return;
    }

    try {
      // 先處理待上傳的附件
      if (pendingAttachment1) {
        formData.attachment_1 = await uploadPendingFile(pendingAttachment1);
        pendingAttachment1 = null;
      }
      if (pendingAttachment2) {
        formData.attachment_2 = await uploadPendingFile(pendingAttachment2);
        pendingAttachment2 = null;
      }
      if (pendingAttachment3) {
        formData.attachment_3 = await uploadPendingFile(pendingAttachment3);
        pendingAttachment3 = null;
      }
      if (pendingFamilyGenogram) {
        formData.family_genogram = await uploadPendingFile(pendingFamilyGenogram);
        pendingFamilyGenogram = null;
      }

      // 構建更新的個案資料物件
      const updatedCase: Case = {
        id: caseData.id,
        client_id: clientId,
        name,
        gender: formData.gender || '其他',
        birth_date: formData.birth_date || '',
        identifier_no: formData.identifier_no || '',
        phone: formData.phone || null,
        email: formData.email || null,
        address: formData.address || null,
        risk_level: formData.risk_level || null,
        report_status: formData.report_status || null,
        case_status: formData.case_status || '晤談中',
        case_manager: formData.case_manager || null,
        case_open_date: formData.case_open_date || null,
        case_close_date: formData.case_close_date || null,
        case_close_reason: formData.case_close_reason || null,
        case_source: formData.case_source || null,
        is_recorded: formData.is_recorded === '是' || formData.is_recorded === 1 ? 1 : 0,
        recurr_day_of_week: formData.recurr_day_of_week
          ? parseInt(formData.recurr_day_of_week.toString(), 10)
          : null,
        recurr_start_time: formData.recurr_start_time || null,
        is_flexible_time:
          formData.is_flexible_time === '是' || formData.is_flexible_time === 1 ? 1 : 0,
        counseling_location: formData.counseling_location || null,
        emergency_contact_name: formData.emergency_contact_name || null,
        emergency_contact_relation: formData.emergency_contact_relation || null,
        emergency_contact_phone: formData.emergency_contact_phone || null,
        occupation: formData.occupation || null,
        education_level: formData.education_level || null,
        department: formData.department || null,
        family_situation: formData.family_situation || null,
        family_genogram: formData.family_genogram || null,
        service_plan: formData.service_plan || null,
        case_conceptualization: formData.case_conceptualization || null,
        psychiatric_diagnosis: formData.psychiatric_diagnosis || null,
        medication: formData.medication || null,
        medical_history: formData.medical_history || null,
        related_person_name: formData.related_person_name || null,
        related_person_role: formData.related_person_role || null,
        professional_contact: formData.professional_contact || null,
        case_tags: formData.case_tags || null,
        remarks: formData.remarks || null,
        attachment_1: formData.attachment_1 || null,
        attachment_2: formData.attachment_2 || null,
        attachment_3: formData.attachment_3 || null,
        created_at: caseData.created_at
      };

      await invoke('update_case', { caseData: updatedCase });

      alert('成功更新個案！');

      // 清除自動儲存
      await draft.discard();

      onCaseUpdated();
    } catch (error) {
      console.error(error);
      alert(`更新個案失敗：${error}`);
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

<form bind:this={formElement} onsubmit={handleSubmit} class="space-y-6">
  {#if isLoadingSettings}
    <div class="text-center py-8">
      <p class="text-warm-gray-600">載入設定中...</p>
    </div>
  {:else}
    <!-- 必填欄位（固定顯示） -->
    <div class="grid grid-cols-1 md:grid-cols-2 gap-x-10 gap-y-10 py-10">
      <div class="form-field">
        <label for="clientId" class="block text-sm font-medium text-warm-gray-700">
          個案代號 *
        </label>
        <input
          type="text"
          id="clientId"
          bind:value={clientId}
          class="mt-1 block w-full rounded-lg border-warm-gray-400 py-3 bg-cream-50 shadow-md focus:border-brand-primary focus:ring-2 focus:ring-brand-primary transition sm:text-sm"
        />
      </div>

      <div class="form-field">
        <label for="name" class="block text-sm font-medium text-warm-gray-700">個案姓名 *</label>
        <input
          type="text"
          id="name"
          bind:value={name}
          class="mt-1 block w-full rounded-lg border-warm-gray-400 py-3 bg-cream-50 shadow-md focus:border-brand-primary focus:ring-2 focus:ring-brand-primary transition sm:text-sm"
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
          <div class="grid grid-cols-1 md:grid-cols-2 gap-x-10 gap-y-10">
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
                    class="mt-1 block w-full rounded-lg border-warm-gray-400 py-3 bg-cream-50 shadow-md focus:border-brand-primary focus:ring-2 focus:ring-brand-primary transition sm:text-sm"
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
                      class="h-4 w-4 rounded border-warm-gray-300 text-brand-primary focus:ring-2 focus:ring-brand-primary transition"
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
                      class="mt-1 block w-full rounded-lg border-warm-gray-400 py-3 bg-cream-50 shadow-md focus:border-brand-primary focus:ring-2 focus:ring-brand-primary transition sm:text-sm"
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
                    class="mt-1 block w-full rounded-lg border-warm-gray-400 py-3 bg-cream-50 shadow-md focus:border-brand-primary focus:ring-2 focus:ring-brand-primary transition sm:text-sm"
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
                    class="mt-1 block w-full rounded-lg border-warm-gray-400 py-3 bg-cream-50 shadow-md focus:border-brand-primary focus:ring-2 focus:ring-brand-primary transition sm:text-sm disabled:opacity-50 disabled:cursor-not-allowed"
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
                    class="mt-1 block w-full rounded-lg border-warm-gray-400 py-3 bg-cream-50 shadow-md focus:border-brand-primary focus:ring-2 focus:ring-brand-primary transition sm:text-sm disabled:opacity-50 disabled:cursor-not-allowed"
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
                    class="mt-1 block w-full rounded-lg border-warm-gray-400 py-3 px-3 bg-cream-50 shadow-md focus:border-brand-primary focus:ring-2 focus:ring-brand-primary transition sm:text-sm"
                  ></textarea>
                </div>
              {:else if field.type === 'file'}
                <div class="form-field md:col-span-2">
                  {#if field.name === 'attachment_1'}
                    <AttachmentUploader
                      caseName={name}
                      fieldLabel={field.label}
                      bind:currentPath={formData[field.name]}
                      bind:pendingUpload={pendingAttachment1}
                      onDeleteSuccess={() => {
                        formData[field.name] = '';
                      }}
                    />
                  {:else if field.name === 'attachment_2'}
                    <AttachmentUploader
                      caseName={name}
                      fieldLabel={field.label}
                      bind:currentPath={formData[field.name]}
                      bind:pendingUpload={pendingAttachment2}
                      onDeleteSuccess={() => {
                        formData[field.name] = '';
                      }}
                    />
                  {:else if field.name === 'attachment_3'}
                    <AttachmentUploader
                      caseName={name}
                      fieldLabel={field.label}
                      bind:currentPath={formData[field.name]}
                      bind:pendingUpload={pendingAttachment3}
                      onDeleteSuccess={() => {
                        formData[field.name] = '';
                      }}
                    />
                  {:else if field.name === 'family_genogram'}
                    <AttachmentUploader
                      caseName={name}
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
    <div class="flex justify-end gap-3">
      <button
        type="button"
        onclick={onCancel}
        class="bg-warm-gray-300 hover:bg-warm-gray-400 text-warm-gray-800 font-bold py-2 px-4 rounded-lg shadow-md transition-all"
      >
        取消
      </button>
      <button
        type="submit"
        class="bg-brand-primary hover:bg-brand-coral-light text-white font-bold py-2 px-4 rounded-lg shadow-md transition-all"
      >
        儲存變更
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
