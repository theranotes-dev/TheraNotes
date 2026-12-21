<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import type { Case, Session } from '#lib/types.ts';
  import EditCaseForm from './EditCaseForm.svelte';
  import SessionList from './SessionList.svelte';
  import SessionForm from './SessionForm.svelte';
  import ExportSessionDialog from './ExportSessionDialog.svelte';
  import { goToCases, takeRecordRequest } from '#lib/navigation.ts';
  import { FIELD_CONFIGS, getFieldMetadata, CATEGORY_ORDER } from '#lib/fieldConfig.ts';

  // 這個元件會從個案頁的路由（/cases/編號）接收要顯示的個案 ID
  let { caseId }: { caseId: number } = $props();

  // 存放從後端抓取到的完整個案資料
  let caseData = $state<Case | null>(null);
  let error = $state<string | null>(null);
  let isEditing = $state(false); // 控制顯示/編輯模式

  // 欄位可見性設定
  let fieldVisibility = $state<Record<string, boolean>>({});
  let isLoadingSettings = $state(true);

  // 諮商紀錄相關狀態
  // 從今日頁按「寫紀錄」過來時，直接開啟新增紀錄的表單並帶入那一場的日期與時間。
  // 存檔或取消後就清掉，之後再按新增紀錄是一般的預設值。
  // svelte-ignore state_referenced_locally
  let recordRequest = $state(takeRecordRequest(caseId));
  // svelte-ignore state_referenced_locally
  let isAddingSession = $state(recordRequest !== null);
  let sessionSection = $state<HTMLElement>();
  let scrolledToForm = false;

  // 紀錄區塊在個案資料下方：資料載入後捲到表單，不必自己往下找
  $effect(() => {
    if (recordRequest && caseData && sessionSection && !scrolledToForm) {
      scrolledToForm = true;
      sessionSection.scrollIntoView({ block: 'start' });
    }
  });
  let editingSession = $state<Session | null>(null);
  let sessionListRef = $state<any>(null);

  // 匯出對話框狀態
  let showExportDialog = $state(false);
  let allSessions = $state<Session[]>([]);

  // 載入欄位可見性設定
  async function loadFieldVisibility() {
    try {
      const settings = await invoke<Record<string, boolean>>('get_field_visibility_settings');

      // 後端的欄位名稱格式為 show_field_name，需要轉換為 field_name
      fieldVisibility = {};
      for (const [key, value] of Object.entries(settings)) {
        // 移除 show_ 前綴
        const fieldName = key.replace(/^show_/, '');
        fieldVisibility[fieldName] = value;
      }

      isLoadingSettings = false;
    } catch (e) {
      console.error('載入欄位設定失敗:', e);
      // 使用預設值：顯示所有欄位
      fieldVisibility = {};
      FIELD_CONFIGS.forEach((field) => {
        fieldVisibility[field.name] = true;
      });
      isLoadingSettings = false;
    }
  }

  // 載入個案資料
  async function fetchCaseDetails() {
    if (caseId) {
      try {
        console.log(`正在為 ID: ${caseId} 的個案載入詳細資料...`);
        caseData = await invoke<Case>('get_case_details', { id: caseId });
        error = null;
      } catch (e) {
        error = `無法載入個案資料: ${e}`;
        console.error(e);
      }
    }
  }

  // Effect 會監視 caseId，一旦有值就去後端抓取資料和設定
  $effect(() => {
    loadFieldVisibility();
    fetchCaseDetails();
  });

  // 更新成功後的回調
  function handleCaseUpdated() {
    isEditing = false;
    fetchCaseDetails(); // 重新載入最新資料

    // 發送自定義事件，通知其他組件個案已更新（例如行事曆視圖）
    window.dispatchEvent(
      new CustomEvent('case-updated', {
        detail: { caseId: caseId }
      })
    );
  }

  // 取消編輯
  function handleCancel() {
    isEditing = false;
  }

  // 刪除個案
  async function handleDelete() {
    if (!caseData) return;

    const { ask } = await import('@tauri-apps/plugin-dialog');
    const confirmed = await ask(
      `確定要刪除個案「${caseData.name}」嗎？\n\n此操作將同時刪除所有相關的諮商紀錄，且無法復原！`,
      {
        title: '確認刪除',
        kind: 'warning'
      }
    );

    if (!confirmed) return;

    try {
      await invoke('delete_case', { id: caseId });
      alert('個案已成功刪除');

      // 觸發自訂事件，通知個案總覽頁面重新載入列表
      window.dispatchEvent(new CustomEvent('case-deleted'));

      // 回到個案清單
      void goToCases();
    } catch (e) {
      console.error(e);
      alert(`刪除個案失敗：${e}`);
    }
  }

  // 諮商紀錄相關處理函式
  function handleAddSession() {
    isAddingSession = true;
    editingSession = null;
  }

  function handleEditSession(session: Session) {
    editingSession = session;
    isAddingSession = false;
  }

  function handleSessionSaved() {
    isAddingSession = false;
    recordRequest = null;
    editingSession = null;
    // 重新載入諮商紀錄列表
    if (sessionListRef?.refresh) {
      sessionListRef.refresh();
    }
  }

  function handleSessionCancel() {
    isAddingSession = false;
    recordRequest = null;
    editingSession = null;
  }

  // 開啟匯出對話框
  async function handleExport() {
    try {
      // 載入所有諮商紀錄（用於匯出選擇）
      allSessions = await invoke<Session[]>('list_sessions', { caseId });
      showExportDialog = true;
    } catch (e) {
      console.error('載入諮商紀錄失敗:', e);
      alert(`無法開啟匯出功能：${e}`);
    }
  }

  function handleExportClose() {
    showExportDialog = false;
  }

  // 取得欄位顯示值的輔助函數
  function getFieldDisplayValue(fieldName: string, value: any): string {
    if (value === null || value === undefined || value === '') {
      return '—';
    }

    // 特殊處理某些欄位
    if (fieldName === 'is_recorded') {
      return value === 1 ? '是' : '否';
    }
    if (fieldName === 'is_flexible_time') {
      return value === 1 ? '是' : '否';
    }
    if (fieldName === 'recurr_day_of_week') {
      const days = ['', '週一', '週二', '週三', '週四', '週五', '週六', '週日'];
      return days[value] || value;
    }
    if (fieldName === 'leave_count') {
      return `${value} 次`;
    }

    return value;
  }

  // 開啟附件
  async function handleOpenAttachment(relativePath: string) {
    if (!relativePath) return;

    try {
      await invoke('open_attachment', { relativePath });
    } catch (error) {
      console.error('開啟附件失敗:', error);
      alert(`無法開啟附件：${error}`);
    }
  }

  // 取得檔案名稱（從路徑中提取）
  function getAttachmentFileName(path: string): string {
    if (!path) return '';
    const parts = path.split('/');
    return parts[parts.length - 1];
  }

  // 取得檔案類型圖示
  function getAttachmentIcon(path: string): string {
    if (!path) return '📎';

    const fileName = getAttachmentFileName(path);
    const ext = fileName.split('.').pop()?.toLowerCase() || '';

    switch (ext) {
      case 'jpg':
      case 'jpeg':
      case 'png':
        return '🖼️';
      case 'pdf':
        return '📄';
      case 'txt':
        return '📝';
      case 'docx':
        return '📘';
      default:
        return '📎';
    }
  }

  // 根據分類取得可見的欄位
  function getVisibleFieldsByCategory(category: string) {
    return FIELD_CONFIGS.filter((field) => field.category === category).filter(
      (field) => fieldVisibility[field.name] === true
    );
  }

  // 檢查某個分類是否有任何可見欄位
  function hasCategoryVisibleFields(category: string): boolean {
    return getVisibleFieldsByCategory(category).length > 0;
  }
</script>

<div class="p-6 sm:p-8 max-w-6xl mx-auto">
  {#if error}
    <p class="text-red-600 bg-red-50 border border-red-200 rounded-lg p-4">{error}</p>
  {:else if !caseData || isLoadingSettings}
    <p class="animate-pulse text-warm-gray-600">載入中...</p>
  {:else}
    <!-- 頂部操作按鈕 -->
    <div class="flex justify-between items-center mb-8">
      <div>
        {#if !isEditing}
          <button
            onclick={handleDelete}
            class="bg-red-500 hover:bg-red-600 text-white font-semibold py-3 px-6 rounded-lg shadow-md hover:shadow-lg transition-all"
          >
            刪除個案
          </button>
        {/if}
      </div>
      <div>
        {#if !isEditing}
          <button
            onclick={() => (isEditing = true)}
            class="bg-brand-primary hover:bg-brand-coral-light text-white font-semibold py-3 px-6 rounded-lg shadow-md hover:shadow-lg transition-all"
          >
            編輯個案
          </button>
        {/if}
      </div>
    </div>

    {#if isEditing}
      <!-- 編輯模式 -->
      <EditCaseForm {caseData} onCaseUpdated={handleCaseUpdated} onCancel={handleCancel} />
    {:else}
      <!-- 顯示模式 - 動態渲染 -->
      <div class="space-y-8">
        <!-- 必填欄位：個案代號與姓名（始終顯示） -->
        <div class="bg-cream-50 rounded-xl p-6 border border-warm-gray-200">
          <h2 class="text-2xl font-bold text-warm-gray-900 border-b border-warm-gray-300 pb-3 mb-6">
            基本資料
          </h2>
          <dl class="grid grid-cols-1 gap-x-6 gap-y-4 sm:grid-cols-2">
            <div class="sm:col-span-1">
              <dt class="text-sm font-medium text-warm-gray-600">個案代號</dt>
              <dd class="mt-1 text-base text-warm-gray-900 font-semibold">{caseData.client_id}</dd>
            </div>
            <div class="sm:col-span-1">
              <dt class="text-sm font-medium text-warm-gray-600">姓名</dt>
              <dd class="mt-1 text-base text-warm-gray-900 font-semibold">{caseData.name}</dd>
            </div>

            <!-- 動態顯示基本資訊分類的其他欄位 -->
            {#each getVisibleFieldsByCategory('基本資訊') as field}
              <div class="sm:col-span-1">
                <dt class="text-sm font-medium text-warm-gray-600">{field.label}</dt>
                <dd class="mt-1 text-base text-warm-gray-900">
                  {getFieldDisplayValue(field.name, caseData[field.name as keyof Case])}
                </dd>
              </div>
            {/each}
          </dl>
        </div>

        <!-- 動態渲染其他分類 -->
        {#each CATEGORY_ORDER as category}
          {#if category !== '基本資訊' && hasCategoryVisibleFields(category)}
            <div class="bg-cream-50 rounded-xl p-6 border border-warm-gray-200">
              <h2
                class="text-2xl font-bold text-warm-gray-900 border-b border-warm-gray-300 pb-3 mb-6"
              >
                {category}
              </h2>
              <dl class="grid grid-cols-1 gap-x-6 gap-y-4 sm:grid-cols-2">
                {#each getVisibleFieldsByCategory(category) as field}
                  {@const rawValue = caseData[field.name as keyof Case]}
                  {@const value = getFieldDisplayValue(field.name, rawValue)}
                  {@const isLongText = field.type === 'textarea'}
                  {@const isFile = field.type === 'file'}

                  <div class={isLongText || isFile ? 'sm:col-span-2' : 'sm:col-span-1'}>
                    <dt class="text-sm font-medium text-warm-gray-600">{field.label}</dt>
                    {#if isFile && rawValue}
                      <!-- 附件特殊顯示 -->
                      <dd class="mt-2">
                        <button
                          onclick={() => handleOpenAttachment(String(rawValue))}
                          class="inline-flex items-center gap-2 px-4 py-2 bg-cream-50 hover:bg-warm-gray-100 border border-warm-gray-300 rounded-lg transition-colors"
                        >
                          <span class="text-xl">{getAttachmentIcon(String(rawValue))}</span>
                          <div class="text-left">
                            <p class="text-sm font-medium text-warm-gray-900">
                              {getAttachmentFileName(String(rawValue))}
                            </p>
                            <p class="text-xs text-warm-gray-500">點擊開啟</p>
                          </div>
                        </button>
                      </dd>
                    {:else}
                      <dd
                        class={`mt-1 text-base text-warm-gray-900 ${isLongText ? 'whitespace-pre-wrap' : ''}`}
                      >
                        {value}
                      </dd>
                    {/if}
                  </div>
                {/each}
              </dl>
            </div>
          {/if}
        {/each}

        <!-- 諮商紀錄區塊（始終顯示） -->
        <div
          bind:this={sessionSection}
          class="bg-cream-50 rounded-xl p-6 border border-warm-gray-200"
        >
          <h2 class="text-2xl font-bold text-warm-gray-900 border-b border-warm-gray-300 pb-3 mb-6">
            諮商紀錄
          </h2>

          {#if isAddingSession || editingSession}
            <SessionForm
              {caseId}
              sessionData={editingSession}
              {caseData}
              initialDate={recordRequest?.date}
              initialTime={recordRequest?.time}
              onSaved={handleSessionSaved}
              onCancel={handleSessionCancel}
            />
          {:else}
            <SessionList
              bind:this={sessionListRef}
              {caseId}
              caseName={caseData.name}
              clientId={caseData.client_id}
              onAddSession={handleAddSession}
              onEditSession={handleEditSession}
              onExport={handleExport}
            />
          {/if}
        </div>
      </div>
    {/if}
  {/if}

  <!-- 底部留白區域，方便捲動查看 -->
  <div class="h-64"></div>
</div>

<!-- 匯出對話框 -->
{#if showExportDialog && caseData}
  <ExportSessionDialog
    {caseId}
    caseName={caseData.name}
    clientId={caseData.client_id}
    sessions={allSessions}
    onClose={handleExportClose}
  />
{/if}
