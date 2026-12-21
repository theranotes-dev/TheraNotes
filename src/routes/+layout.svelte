<script lang="ts">
  import '../app.css';
  // 設計系統：tokens 要先載入，元件樣式才讀得到變數
  import '#lib/design/tokens.css';
  import '#lib/design/theranotes.css';
  import { isAuthenticated } from '#lib/stores/authStore.ts';
  import AuthScreen from '#lib/auth/AuthScreen.svelte';
  import AppShell from '#lib/shell/AppShell.svelte';
  import { t } from '#lib/i18n/index.svelte.ts';
  import {
    focusCaseSearch,
    goToCalendar,
    goToCases,
    goToToday,
    startNewCase
  } from '#lib/navigation.ts';
  import { moveLegacyDrafts } from '#lib/drafts.ts';
  import { moveLegacyAttachments, type LegacyAttachmentProgress } from '#lib/legacyAttachments.ts';
  import { onMount, type Snippet } from 'svelte';
  let { children }: { children: Snippet } = $props();

  // 縮放狀態
  let zoomLevel = $state(1);
  const MIN_ZOOM = 0.5;
  const MAX_ZOOM = 2.0;
  const ZOOM_STEP = 0.1;
  const shortcutsDialogTitleId = `shortcuts-dialog-title-${Math.random().toString(36).slice(2)}`;

  import { invoke } from '@tauri-apps/api/core';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { exit } from '@tauri-apps/plugin-process';

  // 登入後，把舊版留在 localStorage 的明文草稿移進加密資料庫並清除
  // 舊版放在資料庫旁的明文附件移入資料庫時的進度
  let attachmentMoveProgress = $state<LegacyAttachmentProgress | null>(null);

  $effect(() => {
    if ($isAuthenticated) {
      void moveLegacyDrafts();
      void moveLegacyAttachments((progress) => (attachmentMoveProgress = progress));
    }
  });

  // 關閉時備份狀態
  let isBackingUp = $state(false);
  let backupProgress = $state('');

  onMount(() => {
    // 從 localStorage 讀取儲存的縮放等級
    const savedZoom = localStorage.getItem('app-zoom-level');
    if (savedZoom) {
      zoomLevel = parseFloat(savedZoom);
      applyZoom(zoomLevel);
    }

    // 監聽切換快捷鍵說明的事件
    function handleToggleShortcuts() {
      showShortcutsHelp = !showShortcutsHelp;
    }
    window.addEventListener('toggle-shortcuts-help', handleToggleShortcuts);

    // 儲存 unlisten 函數的變數（初始化為 undefined）
    let unlisten: (() => void) | undefined;

    // 監聽視窗關閉事件，執行「每次關閉時」的備份（非阻塞初始化）
    getCurrentWindow()
      .onCloseRequested(async (event) => {
        // 如果已經在備份中，不要重複處理
        if (isBackingUp) {
          event.preventDefault();
          return;
        }

        try {
          // 檢查是否需要執行關閉時備份
          const result = await invoke<string[] | null>('check_and_auto_backup_on_exit');

          if (result && result.length > 0) {
            // 阻止視窗關閉，顯示備份進度
            event.preventDefault();
            isBackingUp = true;
            backupProgress = '正在執行關閉時備份...';

            // 等待一小段時間讓使用者看到訊息
            await new Promise((resolve) => setTimeout(resolve, 800));

            backupProgress = '備份完成！';
            await new Promise((resolve) => setTimeout(resolve, 500));

            // 備份完成，退出應用程式
            await exit(0);
          }
          // 如果不需要備份，視窗會自動關閉
        } catch (error) {
          console.error('關閉時備份失敗:', error);
          // 即使備份失敗也允許關閉視窗
          await exit(1);
        }
      })
      .then((unlistenFn) => {
        unlisten = unlistenFn;
      });

    // Ctrl + 滑鼠滾輪縮放功能
    function handleZoom(event: WheelEvent) {
      if (event.ctrlKey) {
        event.preventDefault();

        // deltaY > 0 表示向下滾動（縮小），< 0 表示向上滾動（放大）
        const delta = event.deltaY > 0 ? -ZOOM_STEP : ZOOM_STEP;
        let newZoom = zoomLevel + delta;

        // 限制縮放範圍
        newZoom = Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, newZoom));

        zoomLevel = newZoom;
        applyZoom(newZoom);

        // 儲存到 localStorage
        localStorage.setItem('app-zoom-level', newZoom.toString());
      }
    }

    // 全域快捷鍵處理
    function handleKeyboard(event: KeyboardEvent) {
      // Ctrl+S 或 Cmd+S - 快速存檔
      if ((event.ctrlKey || event.metaKey) && event.key === 's') {
        event.preventDefault();
        triggerSave();
        return;
      }

      // Alt+1 今日、Alt+2 個案、Alt+3 行事曆（畫布 A24）
      if (event.altKey && ['1', '2', '3'].includes(event.key)) {
        event.preventDefault();
        if (event.key === '1') void goToToday();
        else if (event.key === '2') void goToCases();
        else void goToCalendar();
        return;
      }

      // Alt+N - 新增個案（捲動到新增表單）
      if (event.altKey && event.key === 'n') {
        event.preventDefault();
        triggerNewCase();
        return;
      }

      // Alt+F - 搜尋個案
      if (event.altKey && event.key === 'f') {
        event.preventDefault();
        triggerSearch();
        return;
      }

      // Esc - 關閉彈窗/取消操作
      if (event.key === 'Escape') {
        if (showShortcutsHelp) {
          showShortcutsHelp = false;
        } else {
          triggerEscape();
        }
        return;
      }

      // F1 或 Ctrl+/ - 顯示快捷鍵說明
      if (event.key === 'F1' || ((event.ctrlKey || event.metaKey) && event.key === '/')) {
        event.preventDefault();
        showShortcutsHelp = !showShortcutsHelp;
        return;
      }
    }

    // 添加事件監聽器
    window.addEventListener('wheel', handleZoom, { passive: false });
    window.addEventListener('keydown', handleKeyboard);

    // 清理函式（同步返回）
    return () => {
      window.removeEventListener('wheel', handleZoom);
      window.removeEventListener('keydown', handleKeyboard);
      window.removeEventListener('toggle-shortcuts-help', handleToggleShortcuts);
      // 使用可選鏈調用，因為組件卸載時 unlisten 可能還未初始化完成
      unlisten?.();
    };
  });

  function applyZoom(zoom: number) {
    document.documentElement.style.zoom = zoom.toString();
  }

  function triggerSave() {
    // 觸發自定義的存檔事件，讓各元件可以監聽
    const saveEvent = new CustomEvent('app-save-trigger', {
      detail: { timestamp: Date.now() }
    });
    window.dispatchEvent(saveEvent);

    // 顯示通知
    showSaveNotification();
  }

  let showNotification = $state(false);
  let notificationMessage = $state('');
  let showShortcutsHelp = $state(false);

  function handleShortcutsOverlayKey(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.preventDefault();
      showShortcutsHelp = false;
      return;
    }

    if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      showShortcutsHelp = false;
    }
  }

  function showSaveNotification() {
    notificationMessage = `已觸發存檔 (縮放: ${Math.round(zoomLevel * 100)}%)`;
    showNotification = true;

    setTimeout(() => {
      showNotification = false;
    }, 2000);
  }

  // 快捷鍵觸發函式
  function triggerNewCase() {
    void startNewCase().then(() => showKeyboardNotification('跳轉到新增個案'));
  }

  function triggerSearch() {
    void focusCaseSearch().then(() => showKeyboardNotification('開啟搜尋功能'));
  }

  function triggerEscape() {
    const event = new CustomEvent('app-escape');
    window.dispatchEvent(event);
  }

  function showKeyboardNotification(message: string) {
    notificationMessage = message;
    showNotification = true;

    setTimeout(() => {
      showNotification = false;
    }, 1500);
  }
</script>

<!-- 存檔通知 -->
{#if showNotification}
  <div
    class="fixed top-4 right-4 z-50 bg-brand-primary text-white px-6 py-3 rounded-lg shadow-lg animate-fade-in"
  >
    {notificationMessage}
  </div>
{/if}

<!-- 關閉時備份進度 -->
{#if attachmentMoveProgress && attachmentMoveProgress.total > 0}
  <div
    class="fixed inset-0 bg-black bg-opacity-70 z-50 flex items-center justify-center"
    role="status"
    aria-live="polite"
  >
    <div class="bg-cream-50 rounded-xl shadow-2xl p-8 border border-warm-gray-300 text-center w-80">
      <p class="text-lg font-semibold text-warm-gray-900 mb-2">正在將附件移入資料庫</p>
      <p class="text-sm text-warm-gray-600 mb-4">
        {attachmentMoveProgress.done}／{attachmentMoveProgress.total}
      </p>
      <div class="h-2 bg-warm-gray-200 rounded-full overflow-hidden">
        <div
          class="h-full bg-brand-primary transition-all"
          style="width: {Math.round(
            (attachmentMoveProgress.done / attachmentMoveProgress.total) * 100
          )}%"
        ></div>
      </div>
    </div>
  </div>
{/if}

{#if isBackingUp}
  <div class="fixed inset-0 bg-black bg-opacity-70 z-50 flex items-center justify-center">
    <div class="bg-cream-50 rounded-xl shadow-2xl p-8 border border-warm-gray-300 text-center">
      <div class="mb-4">
        <svg
          class="w-16 h-16 mx-auto text-brand-primary animate-spin"
          fill="none"
          stroke="currentColor"
          viewBox="0 0 24 24"
        >
          <path
            stroke-linecap="round"
            stroke-linejoin="round"
            stroke-width="2"
            d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15"
          ></path>
        </svg>
      </div>
      <h2 class="text-xl font-bold text-warm-gray-900 mb-2">{backupProgress}</h2>
      <p class="text-sm text-warm-gray-600">請稍候，不要關閉應用程式...</p>
    </div>
  </div>
{/if}

<!-- 快捷鍵說明彈窗 -->
{#if showShortcutsHelp}
  <div
    class="fixed inset-0 bg-black bg-opacity-50 z-50 flex items-center justify-center p-4"
    role="button"
    tabindex="0"
    onclick={(event) => {
      if (event.target === event.currentTarget) {
        showShortcutsHelp = false;
      }
    }}
    onkeydown={handleShortcutsOverlayKey}
  >
    <div
      class="bg-cream-50 rounded-xl shadow-2xl max-w-2xl w-full p-6 border border-warm-gray-300"
      role="dialog"
      aria-modal="true"
      aria-labelledby={shortcutsDialogTitleId}
      tabindex="-1"
    >
      <div class="flex justify-between items-center mb-6">
        <h2 id={shortcutsDialogTitleId} class="text-2xl font-bold text-warm-gray-900">
          鍵盤快捷鍵
        </h2>
        <button
          onclick={() => (showShortcutsHelp = false)}
          class="text-warm-gray-500 hover:text-warm-gray-700 transition"
          aria-label="關閉快捷鍵說明"
        >
          <svg class="w-6 h-6" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path
              stroke-linecap="round"
              stroke-linejoin="round"
              stroke-width="2"
              d="M6 18L18 6M6 6l12 12"
            ></path>
          </svg>
        </button>
      </div>

      <div class="space-y-4">
        <div class="grid grid-cols-1 md:grid-cols-2 gap-3">
          <div class="bg-cream-100 p-3 rounded-lg">
            <kbd class="px-2 py-1 bg-warm-gray-200 rounded text-sm font-semibold">Ctrl</kbd> +
            <kbd class="px-2 py-1 bg-warm-gray-200 rounded text-sm font-semibold">滾輪</kbd>
            <p class="text-sm text-warm-gray-700 mt-1">縮放畫面 (50%-200%)</p>
          </div>

          <div class="bg-cream-100 p-3 rounded-lg">
            <kbd class="px-2 py-1 bg-warm-gray-200 rounded text-sm font-semibold">Ctrl</kbd> +
            <kbd class="px-2 py-1 bg-warm-gray-200 rounded text-sm font-semibold">S</kbd>
            <p class="text-sm text-warm-gray-700 mt-1">快速儲存表單</p>
          </div>

          <div class="bg-cream-100 p-3 rounded-lg">
            <kbd class="px-2 py-1 bg-warm-gray-200 rounded text-sm font-semibold">Alt</kbd> +
            <kbd class="px-2 py-1 bg-warm-gray-200 rounded text-sm font-semibold">1</kbd>
            <p class="text-sm text-warm-gray-700 mt-1">{t('nav.today')}</p>
          </div>
          <div class="bg-cream-100 p-3 rounded-lg">
            <kbd class="px-2 py-1 bg-warm-gray-200 rounded text-sm font-semibold">Alt</kbd> +
            <kbd class="px-2 py-1 bg-warm-gray-200 rounded text-sm font-semibold">2</kbd>
            <p class="text-sm text-warm-gray-700 mt-1">{t('nav.cases')}</p>
          </div>
          <div class="bg-cream-100 p-3 rounded-lg">
            <kbd class="px-2 py-1 bg-warm-gray-200 rounded text-sm font-semibold">Alt</kbd> +
            <kbd class="px-2 py-1 bg-warm-gray-200 rounded text-sm font-semibold">3</kbd>
            <p class="text-sm text-warm-gray-700 mt-1">{t('nav.calendar')}</p>
          </div>

          <div class="bg-cream-100 p-3 rounded-lg">
            <kbd class="px-2 py-1 bg-warm-gray-200 rounded text-sm font-semibold">Alt</kbd> +
            <kbd class="px-2 py-1 bg-warm-gray-200 rounded text-sm font-semibold">N</kbd>
            <p class="text-sm text-warm-gray-700 mt-1">跳轉到新增個案</p>
          </div>

          <div class="bg-cream-100 p-3 rounded-lg">
            <kbd class="px-2 py-1 bg-warm-gray-200 rounded text-sm font-semibold">Alt</kbd> +
            <kbd class="px-2 py-1 bg-warm-gray-200 rounded text-sm font-semibold">F</kbd>
            <p class="text-sm text-warm-gray-700 mt-1">搜尋個案</p>
          </div>

          <div class="bg-cream-100 p-3 rounded-lg">
            <kbd class="px-2 py-1 bg-warm-gray-200 rounded text-sm font-semibold">F1</kbd> 或
            <kbd class="px-2 py-1 bg-warm-gray-200 rounded text-sm font-semibold">Ctrl</kbd>
            + <kbd class="px-2 py-1 bg-warm-gray-200 rounded text-sm font-semibold">/</kbd>
            <p class="text-sm text-warm-gray-700 mt-1">顯示/隱藏此快捷鍵說明</p>
          </div>
        </div>

        <div class="mt-6 p-4 bg-brand-secondary rounded-lg">
          <h3 class="font-semibold text-warm-gray-900 mb-2">💡 自動儲存功能</h3>
          <p class="text-sm text-warm-gray-700">
            所有表單內容都會自動儲存到本機，即使意外關閉也不會遺失資料。下次開啟時會詢問是否恢復未完成的內容。
          </p>
        </div>
      </div>
    </div>
  </div>
{/if}

{#if $isAuthenticated}
  <AppShell>
    {@render children?.()}
  </AppShell>
{:else}
  <AuthScreen />
{/if}

<style>
  @keyframes fade-in {
    from {
      opacity: 0;
      transform: translateY(-10px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  :global(.animate-fade-in) {
    animation: fade-in 0.3s ease-out;
  }
</style>
