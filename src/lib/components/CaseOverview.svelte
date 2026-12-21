<!--
  行事曆頁目前沿用的 1.x 畫面：標題、隱藏已結案、搜尋與行事曆。新的行事曆（#70）完成後這個元件會被取代。
  個案清單已改用 #lib/case/ClientList.svelte。
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { isAuthenticated } from '#lib/stores/authStore.ts';
  import { uiStore } from '#lib/stores/uiStore.ts';
  import CalendarView from '#lib/components/CalendarView.svelte';
  import { t } from '#lib/i18n/index.svelte.ts';
  import type { Case } from '#lib/types.ts';

  let cases = $state<Case[]>([]);
  let error = $state<string | null>(null);
  let searchQuery = $state('');
  let hideClosedCases = $state(true);

  async function loadCases() {
    try {
      cases = await invoke<Case[]>('list_cases');
      error = null;
    } catch (e) {
      error = `讀取個案資料失敗: ${e}`;
      console.error(e);
    }
  }

  $effect(() => {
    if ($isAuthenticated) {
      loadCases();
      uiStore.init();
    }
  });

  onMount(() => {
    function handleSearch() {
      document.getElementById('case-search')?.focus();
    }
    // 個案新增、修改或刪除後重新讀取，行事曆才會顯示最新的資料
    const reload = () => void loadCases();

    window.addEventListener('app-search', handleSearch);
    window.addEventListener('case-deleted', reload);
    window.addEventListener('case-updated', reload);
    window.addEventListener('cases-changed', reload);

    return () => {
      window.removeEventListener('app-search', handleSearch);
      window.removeEventListener('case-deleted', reload);
      window.removeEventListener('case-updated', reload);
      window.removeEventListener('cases-changed', reload);
    };
  });
</script>

<main class="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 py-8 space-y-8">
  <div class="case-list-section">
    <div class="mb-6 space-y-4">
      <div class="flex justify-between items-center">
        <h2 class="text-3xl font-bold text-warm-gray-900">
          {t('nav.calendar')}
        </h2>

        <div class="flex items-center gap-4">
          <!-- 隱藏已結案核取方格 -->
          <label class="flex items-center gap-2 cursor-pointer">
            <input
              type="checkbox"
              bind:checked={hideClosedCases}
              class="w-4 h-4 text-brand-primary bg-cream-50 border-warm-gray-300 rounded focus:ring-brand-primary focus:ring-2"
            />
            <span class="text-sm font-medium text-warm-gray-700">隱藏已結案</span>
          </label>
        </div>
      </div>

      <!-- 搜尋欄 -->
      <div class="relative">
        <div class="absolute inset-y-0 left-0 pl-3 flex items-center pointer-events-none">
          <svg
            class="h-5 w-5 text-warm-gray-400"
            fill="none"
            stroke="currentColor"
            viewBox="0 0 24 24"
          >
            <path
              stroke-linecap="round"
              stroke-linejoin="round"
              stroke-width="2"
              d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z"
            ></path>
          </svg>
        </div>
        <input
          id="case-search"
          type="text"
          bind:value={searchQuery}
          placeholder="搜尋個案（姓名、代號、狀態、證號、#標籤）- 快捷鍵: Alt+F"
          class="block w-full pl-10 pr-3 py-3 border border-warm-gray-300 rounded-lg bg-cream-50 text-warm-gray-900 placeholder-warm-gray-400 focus:border-brand-primary focus:ring-2 focus:ring-brand-primary transition"
        />
        {#if searchQuery}
          <button
            onclick={() => (searchQuery = '')}
            class="absolute inset-y-0 right-0 pr-3 flex items-center text-warm-gray-400 hover:text-warm-gray-600"
          >
            <svg class="h-5 w-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path
                stroke-linecap="round"
                stroke-linejoin="round"
                stroke-width="2"
                d="M6 18L18 6M6 6l12 12"
              ></path>
            </svg>
          </button>
        {/if}
      </div>
    </div>

    {#if error}
      <p class="text-red-600 bg-red-50 border border-red-200 rounded-lg p-4">{error}</p>
    {:else if cases.length === 0}
      <p
        class="text-warm-gray-500 italic bg-cream-50 border border-warm-gray-200 rounded-lg p-6 text-center"
      >
        目前沒有任何個案資料。
      </p>
    {:else}
      <CalendarView {cases} {hideClosedCases} {searchQuery} />
    {/if}
  </div>
</main>
