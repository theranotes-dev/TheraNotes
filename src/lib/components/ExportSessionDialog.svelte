<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { save } from '@tauri-apps/plugin-dialog';
  import type { Session } from '#lib/types.ts';

  let {
    caseId,
    caseName,
    clientId,
    sessions,
    onClose
  }: {
    caseId: number;
    caseName: string;
    clientId: string;
    sessions: Session[];
    onClose: () => void;
  } = $props();

  // 狀態
  let selectedSessionIds = $state<Set<number>>(new Set());
  let includeCaseInfo = $state(true);
  let exportFormat = $state<'txt' | 'pdf' | 'docx'>('docx');
  let isExporting = $state(false);
  let error = $state<string | null>(null);

  // 全選/取消全選
  function toggleSelectAll() {
    if (selectedSessionIds.size === sessions.length) {
      selectedSessionIds = new Set<number>();
    } else {
      selectedSessionIds = new Set<number>(sessions.map((s: Session) => s.id));
    }
  }

  // 切換單個選項
  function toggleSession(sessionId: number) {
    const newSet = new Set(selectedSessionIds);
    if (newSet.has(sessionId)) {
      newSet.delete(sessionId);
    } else {
      newSet.add(sessionId);
    }
    selectedSessionIds = newSet;
  }

  // 快速選擇：前 N 次（第二次點擊取消選取）
  function selectFirst(n: number) {
    const targetIds = new Set<number>(
      sessions.slice(0, Math.min(n, sessions.length)).map((s: Session) => s.id)
    );

    // 檢查是否所有目標都已選中（代表第二次點擊）
    const allSelected = Array.from(targetIds).every((id: number) => selectedSessionIds.has(id));

    if (allSelected) {
      // 取消選取
      selectedSessionIds = new Set<number>();
    } else {
      // 選取
      selectedSessionIds = targetIds;
    }
  }

  // 快速選擇：最近 N 次（第二次點擊取消選取）
  function selectLast(n: number) {
    const targetIds = new Set<number>(
      sessions.slice(-Math.min(n, sessions.length)).map((s: Session) => s.id)
    );

    // 檢查是否所有目標都已選中（代表第二次點擊）
    const allSelected = Array.from(targetIds).every((id: number) => selectedSessionIds.has(id));

    if (allSelected) {
      // 取消選取
      selectedSessionIds = new Set<number>();
    } else {
      // 選取
      selectedSessionIds = targetIds;
    }
  }

  // 獲取檔案副檔名
  function getFileExtension() {
    switch (exportFormat) {
      case 'txt':
        return '.txt';
      case 'pdf':
        return '.pdf';
      case 'docx':
        return '.docx';
    }
  }

  // 獲取檔案類型過濾器
  function getFileFilter() {
    switch (exportFormat) {
      case 'txt':
        return [{ name: '純文字檔案', extensions: ['txt'] }];
      case 'pdf':
        return [{ name: 'PDF 文件', extensions: ['pdf'] }];
      case 'docx':
        return [{ name: 'Word 文件', extensions: ['docx'] }];
    }
  }

  // 執行匯出
  async function handleExport() {
    if (selectedSessionIds.size === 0) {
      error = '請至少選擇一筆諮商紀錄';
      return;
    }

    try {
      isExporting = true;
      error = null;

      // 取得選中的紀錄並按日期排序
      const selectedSessions = sessions
        .filter((s: Session) => selectedSessionIds.has(s.id))
        .sort((a: Session, b: Session) => a.session_date.localeCompare(b.session_date));

      // 建立檔案名稱：個案代號_姓名_最早標題-最晚標題_日期
      const today = new Date().toISOString().split('T')[0];
      let filenameParts = [clientId, caseName];

      if (selectedSessions.length > 0) {
        const firstTitle = selectedSessions[0].title || '未命名';
        const lastTitle = selectedSessions[selectedSessions.length - 1].title || '未命名';

        if (selectedSessions.length === 1) {
          filenameParts.push(firstTitle);
        } else {
          filenameParts.push(`${firstTitle}-${lastTitle}`);
        }
      }

      filenameParts.push(today);

      // 清理檔名中的非法字元
      const defaultFilename =
        filenameParts.join('_').replace(/[<>:"/\\|?*]/g, '_') + getFileExtension();

      // 選擇儲存位置
      const savePath = await save({
        defaultPath: defaultFilename,
        filters: getFileFilter()
      });

      if (!savePath) {
        isExporting = false;
        return; // 使用者取消
      }

      // 呼叫後端匯出
      await invoke('export_sessions', {
        request: {
          case_id: caseId,
          session_ids: Array.from(selectedSessionIds),
          format: exportFormat,
          include_case_info: includeCaseInfo,
          output_path: savePath
        }
      });

      alert(`匯出成功！\n檔案已儲存至：${savePath}`);
      onClose();
    } catch (e) {
      error = `匯出失敗：${e}`;
      console.error(e);
    } finally {
      isExporting = false;
    }
  }
</script>

<!-- 對話框背景遮罩 -->
<div
  class="fixed inset-0 bg-black bg-opacity-50 flex items-center justify-center z-50 p-4"
  onclick={onClose}
>
  <!-- 對話框內容 -->
  <div
    class="bg-cream-50 rounded-xl shadow-2xl max-w-3xl w-full max-h-[90vh] overflow-hidden"
    onclick={(e) => e.stopPropagation()}
  >
    <!-- 標題列 -->
    <div class="bg-brand-primary text-white px-6 py-4 flex justify-between items-center">
      <h2 class="text-xl font-bold">匯出諮商紀錄</h2>
      <button
        onclick={onClose}
        class="text-white hover:text-cream-100 text-2xl leading-none"
        aria-label="關閉"
      >
        ×
      </button>
    </div>

    <!-- 內容區域 -->
    <div class="p-6 space-y-6 overflow-y-auto max-h-[calc(90vh-120px)]">
      <!-- 個案資訊 -->
      <div class="bg-cream-100 rounded-lg p-4 border border-warm-gray-200">
        <h3 class="font-semibold text-warm-gray-900 mb-2">個案資訊</h3>
        <p class="text-sm text-warm-gray-700">代號：{clientId} | 姓名：{caseName}</p>
        <p class="text-sm text-warm-gray-700">共有 {sessions.length} 筆諮商紀錄</p>
      </div>

      <!-- 選擇諮商紀錄 -->
      <div>
        <div class="flex justify-between items-center mb-3">
          <h3 class="font-semibold text-warm-gray-900">選擇要匯出的紀錄</h3>
          <div class="flex gap-2">
            <button
              onclick={toggleSelectAll}
              class="text-sm px-3 py-1 rounded bg-warm-gray-200 hover:bg-warm-gray-300 text-warm-gray-800 transition"
            >
              {selectedSessionIds.size === sessions.length ? '取消全選' : '全選'}
            </button>
            <button
              onclick={() => selectFirst(5)}
              class="text-sm px-3 py-1 rounded bg-warm-gray-200 hover:bg-warm-gray-300 text-warm-gray-800 transition"
            >
              最近5次
            </button>
            <button
              onclick={() => selectLast(5)}
              class="text-sm px-3 py-1 rounded bg-warm-gray-200 hover:bg-warm-gray-300 text-warm-gray-800 transition"
            >
              前5次
            </button>
          </div>
        </div>

        <div
          class="space-y-2 max-h-64 overflow-y-auto bg-cream-100 rounded-lg p-3 border border-warm-gray-200"
        >
          {#if sessions.length === 0}
            <p class="text-sm text-warm-gray-500 italic">沒有諮商紀錄</p>
          {:else}
            {#each sessions as session, index (session.id)}
              <label
                class="flex items-center gap-3 p-2 rounded hover:bg-cream-200 cursor-pointer transition"
              >
                <input
                  type="checkbox"
                  checked={selectedSessionIds.has(session.id)}
                  onchange={() => toggleSession(session.id)}
                  class="w-4 h-4 rounded border-warm-gray-300 text-brand-primary focus:ring-brand-primary"
                />
                <div class="flex-1">
                  <div class="text-sm font-medium text-warm-gray-900">
                    第 {sessions.length - index} 次 - {session.title || '未命名'}
                  </div>
                  <div class="text-xs text-warm-gray-600">
                    {session.session_date}
                    {#if session.session_time}
                      {session.session_time}
                    {/if}
                  </div>
                </div>
              </label>
            {/each}
          {/if}
        </div>

        <p class="text-sm text-warm-gray-600 mt-2">
          已選擇 {selectedSessionIds.size} / {sessions.length} 筆紀錄
        </p>
      </div>

      <!-- 匯出選項 -->
      <div class="space-y-4">
        <h3 class="font-semibold text-warm-gray-900">匯出選項</h3>

        <!-- 是否包含個案資訊 -->
        <label class="flex items-center gap-3 cursor-pointer">
          <input
            type="checkbox"
            bind:checked={includeCaseInfo}
            class="w-4 h-4 rounded border-warm-gray-300 text-brand-primary focus:ring-brand-primary"
          />
          <span class="text-sm text-warm-gray-800">一併匯出個案詳細資料</span>
        </label>

        <!-- 匯出格式 -->
        <div>
          <label class="block text-sm font-medium text-warm-gray-700 mb-2">匯出格式</label>
          <div class="flex gap-3">
            <label class="flex items-center gap-2 cursor-pointer">
              <input
                type="radio"
                bind:group={exportFormat}
                value="docx"
                class="w-4 h-4 text-brand-primary focus:ring-brand-primary"
              />
              <span class="text-sm text-warm-gray-800">Word (DOCX) - 推薦</span>
            </label>
            <label class="flex items-center gap-2 cursor-pointer">
              <input
                type="radio"
                bind:group={exportFormat}
                value="pdf"
                class="w-4 h-4 text-brand-primary focus:ring-brand-primary"
              />
              <span class="text-sm text-warm-gray-800">PDF</span>
            </label>
            <label class="flex items-center gap-2 cursor-pointer">
              <input
                type="radio"
                bind:group={exportFormat}
                value="txt"
                class="w-4 h-4 text-brand-primary focus:ring-brand-primary"
              />
              <span class="text-sm text-warm-gray-800">純文字 (TXT)</span>
            </label>
          </div>
          <p class="text-xs text-warm-gray-500 mt-2">
            ℹ️ 現階段PDF匯出效果不佳，建議優先使用 Word 或 TXT 格式
          </p>
        </div>
      </div>

      <!-- 錯誤訊息 -->
      {#if error}
        <div class="bg-red-50 border border-red-200 rounded-lg p-3">
          <p class="text-sm text-red-700">{error}</p>
        </div>
      {/if}
    </div>

    <!-- 底部按鈕列 -->
    <div class="bg-cream-100 px-6 py-4 flex justify-end gap-3 border-t border-warm-gray-200">
      <button
        onclick={onClose}
        disabled={isExporting}
        class="px-4 py-2 rounded-lg border border-warm-gray-300 bg-white text-warm-gray-700 hover:bg-warm-gray-50 transition disabled:opacity-50 disabled:cursor-not-allowed"
      >
        取消
      </button>
      <button
        onclick={handleExport}
        disabled={isExporting || selectedSessionIds.size === 0}
        class="px-4 py-2 rounded-lg bg-brand-primary text-white hover:bg-brand-coral-light transition disabled:opacity-50 disabled:cursor-not-allowed flex items-center gap-2"
      >
        {#if isExporting}
          <span
            class="inline-block w-4 h-4 border-2 border-white border-t-transparent rounded-full animate-spin"
          ></span>
          匯出中...
        {:else}
          開始匯出
        {/if}
      </button>
    </div>
  </div>
</div>
