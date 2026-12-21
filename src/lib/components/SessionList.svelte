<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import type { Session } from '#lib/types.ts';

  let {
    caseId,
    caseName,
    clientId,
    onAddSession,
    onEditSession,
    onExport
  }: {
    caseId: number;
    caseName: string;
    clientId: string;
    onAddSession: () => void;
    onEditSession: (session: Session) => void;
    onExport: () => void;
  } = $props();

  let sessions = $state<Session[]>([]);
  let error = $state<string | null>(null);
  let isLoading = $state(false);
  let expandedSessionId = $state<number | null>(null); // 追蹤展開的紀錄 ID

  // 切換展開/收合
  function toggleExpand(sessionId: number) {
    expandedSessionId = expandedSessionId === sessionId ? null : sessionId;
  }

  // 載入諮商紀錄列表
  async function loadSessions() {
    isLoading = true;
    try {
      sessions = await invoke<Session[]>('list_sessions', { caseId });
      error = null;
    } catch (e) {
      error = `無法載入諮商紀錄: ${e}`;
      console.error(e);
    } finally {
      isLoading = false;
    }
  }

  // 刪除諮商紀錄
  async function handleDelete(session: Session) {
    const { ask } = await import('@tauri-apps/plugin-dialog');
    const confirmed = await ask(
      `確定要刪除「${session.title || '未命名'}」的諮商紀錄嗎？\n\n此操作無法復原！`,
      {
        title: '確認刪除',
        kind: 'warning'
      }
    );

    if (!confirmed) return;

    try {
      await invoke('delete_session', { id: session.id });
      alert('諮商紀錄已成功刪除');
      loadSessions(); // 重新載入列表
    } catch (e) {
      console.error(e);
      alert(`刪除諮商紀錄失敗：${e}`);
    }
  }

  // 初始載入
  $effect(() => {
    loadSessions();
  });

  // 對外暴露重新載入方法
  export function refresh() {
    loadSessions();
  }
</script>

<div class="space-y-4">
  <div class="flex justify-between items-center">
    <h3 class="text-lg font-bold text-warm-gray-900">諮商紀錄</h3>
    <div class="flex gap-3">
      <button
        onclick={onExport}
        class="bg-warm-gray-600 hover:bg-warm-gray-700 text-white font-bold py-2 px-4 rounded-lg shadow-md transition-all"
      >
        匯出紀錄
      </button>
      <button
        onclick={onAddSession}
        class="bg-brand-primary hover:bg-brand-coral-light text-white font-bold py-2 px-4 rounded-lg shadow-md transition-all"
      >
        新增紀錄
      </button>
    </div>
  </div>

  {#if isLoading}
    <p class="text-warm-gray-500 animate-pulse">載入中...</p>
  {:else if error}
    <p class="text-red-500">{error}</p>
  {:else if sessions.length === 0}
    <p class="text-warm-gray-500 italic">目前沒有任何諮商紀錄</p>
  {:else}
    <div class="space-y-3">
      {#each sessions as session (session.id)}
        {@const isExpanded = expandedSessionId === session.id}
        <div
          class="bg-cream-50 border border-warm-gray-200 rounded-lg overflow-hidden transition-shadow hover:shadow-md"
        >
          <!-- 標題列 (可點擊) -->
          <div
            class="p-4 cursor-pointer hover:bg-cream-100 transition-colors"
            onclick={() => toggleExpand(session.id)}
          >
            <div class="flex items-start justify-between">
              <div class="flex-1">
                <div class="flex items-center gap-3">
                  <!-- 展開/收合圖示 -->
                  <span
                    class="text-warm-gray-400 text-sm transition-transform duration-200"
                    class:rotate-90={isExpanded}
                  >
                    ▶
                  </span>
                  <h4 class="text-base font-semibold text-warm-gray-900">
                    {session.title || '未命名'}
                  </h4>
                  <span class="text-sm text-warm-gray-500">
                    {session.session_date}
                    {#if session.session_time}
                      <span class="ml-1">{session.session_time}</span>
                    {/if}
                  </span>
                </div>
                <!-- 收合時顯示預覽 -->
                {#if !isExpanded && session.notes}
                  <p class="mt-2 ml-6 text-sm text-warm-gray-600 line-clamp-2">{session.notes}</p>
                {/if}
              </div>

              <!-- 操作按鈕 -->
              <div class="flex gap-2 ml-4" onclick={(e) => e.stopPropagation()}>
                <button
                  onclick={() => onEditSession(session)}
                  class="text-blue-600 hover:text-blue-800 text-sm font-medium"
                >
                  編輯
                </button>
                <button
                  onclick={() => handleDelete(session)}
                  class="text-red-600 hover:text-red-800 text-sm font-medium"
                >
                  刪除
                </button>
              </div>
            </div>
          </div>

          <!-- 展開的詳細內容 -->
          {#if isExpanded}
            <div class="px-4 pb-4 pt-2 border-t border-warm-gray-200 bg-cream-100 space-y-4">
              {#if session.notes}
                <div>
                  <h5 class="text-sm font-semibold text-warm-gray-700 mb-2">諮商紀錄</h5>
                  <div
                    class="text-sm text-warm-gray-700 whitespace-pre-wrap bg-cream-50 p-3 rounded-lg border border-warm-gray-200 shadow-md"
                  >
                    {session.notes}
                  </div>
                </div>
              {/if}

              {#if session.psychologist_notes}
                <div>
                  <h5 class="text-sm font-semibold text-warm-gray-700 mb-2">心理師札記</h5>
                  <div
                    class="text-sm text-warm-gray-700 whitespace-pre-wrap bg-cream-50 p-3 rounded-lg border border-warm-gray-200 shadow-md"
                  >
                    {session.psychologist_notes}
                  </div>
                </div>
              {/if}

              {#if !session.notes && !session.psychologist_notes}
                <p class="text-sm text-warm-gray-500 italic">此紀錄尚無內容</p>
              {/if}
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
</div>
