<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { isAuthenticated } from '#lib/stores/authStore.ts';
  import { uiStore } from '#lib/stores/uiStore.ts';
  import { tourStore } from '#lib/stores/tourStore.ts';
  import NewCaseForm from '#lib/components/NewCaseForm.svelte';
  import CaseCard from '#lib/components/CaseCard.svelte';
  import CalendarView from '#lib/components/CalendarView.svelte';
  import HashTagList from '#lib/components/HashTagList.svelte';
  import OnboardingTour from '#lib/components/OnboardingTour.svelte';
  import { caseOverviewSteps } from '#lib/config/tourSteps.ts';

  // --- 介面定義 ---
  import type { Case } from '#lib/types.ts';

  // --- 狀態變數 ---
  let cases = $state<Case[]>([]);
  let error = $state<string | null>(null);
  let sortBy = $state('nextSession'); // 預設排序方式
  $inspect(sortBy); // <-- [新增！] 監視 sortBy 變數
  let searchQuery = $state(''); // 搜尋關鍵字
  let hideClosedCases = $state(true); // 預設隱藏已結案個案

  // 從 store 取得 UI 狀態
  let viewMode = $derived(($uiStore.view_mode as 'list' | 'calendar') || 'list');
  let isFormVisible = $derived($uiStore.is_form_visible ?? true);

  // --- 資料載入邏輯 ---
  async function loadCases() {
    try {
      cases = await invoke<Case[]>('list_cases');
      error = null;
    } catch (e) {
      error = `讀取個案資料失敗: ${e}`;
      console.error(e);
    }
  }

  // --- Svelte 5 Effects ---
  // Effect for initial data load on authentication
  $effect(() => {
    if ($isAuthenticated) {
      loadCases();
      // 初始化 UI 狀態
      uiStore.init();
      // 檢查是否需要顯示導覽
      tourStore.checkAndShowTour();
    }
  });

  // 監聽快捷鍵事件
  import { onMount } from 'svelte';

  onMount(() => {
    function handleNewCase() {
      // 展開表單
      uiStore.setFormVisible(true);
      // 滾動到表單位置
      setTimeout(() => {
        const formSection = document.querySelector('.form-section');
        if (formSection) {
          formSection.scrollIntoView({ behavior: 'smooth', block: 'start' });
        }
      }, 100);
    }

    function handleSearch() {
      // 聚焦到搜尋輸入框
      const searchInput = document.getElementById('case-search');
      if (searchInput) {
        searchInput.focus();
      }
    }

    function handleStartTour() {
      tourStore.startTour();
    }

    function handleCaseDeleted() {
      // 當個案被刪除時，重新載入個案列表
      loadCases();
    }

    function handleCaseUpdated() {
      // 當個案被更新時，重新載入個案列表（以確保行事曆視圖能夠顯示最新的個案資料）
      loadCases();
    }

    window.addEventListener('app-new-case', handleNewCase);
    window.addEventListener('app-search', handleSearch);
    window.addEventListener('app-start-tour', handleStartTour);
    window.addEventListener('case-deleted', handleCaseDeleted);
    window.addEventListener('case-updated', handleCaseUpdated);

    return () => {
      window.removeEventListener('app-new-case', handleNewCase);
      window.removeEventListener('app-search', handleSearch);
      window.removeEventListener('app-start-tour', handleStartTour);
      window.removeEventListener('case-deleted', handleCaseDeleted);
      window.removeEventListener('case-updated', handleCaseUpdated);
    };
  });

  // 處理標籤點擊
  function handleTagClick(tag: string) {
    searchQuery = `#${tag}`;

    // 聚焦到搜尋輸入框
    const searchInput = document.getElementById('case-search');
    if (searchInput) {
      searchInput.focus();
    }
  }

  // --- 輔助函式 ---
  function getNextSessionTimestamp(caseItem: Case): number {
    if (caseItem.recurr_day_of_week === null || !caseItem.recurr_start_time) {
      return Infinity;
    }
    const now = new Date();
    const nextSession = new Date(now);

    // [關鍵修正！] 將我們的 1-7 系統，轉換成 JavaScript 的 0-6 系統
    const dayOfWeek_1_to_7 = caseItem.recurr_day_of_week;
    const dayOfWeek_0_to_6 = dayOfWeek_1_to_7 % 7; // 1->1, 2->2, ..., 6->6, 7->0

    const [hours, minutes] = caseItem.recurr_start_time.split(':').map(Number);

    // 後續的計算，全部使用轉換後的 dayOfWeek_0_to_6
    let dayDifference = dayOfWeek_0_to_6 - now.getDay();
    if (dayDifference < 0) {
      dayDifference += 7;
    }

    nextSession.setDate(now.getDate() + dayDifference);
    nextSession.setHours(hours, minutes, 0, 0);

    return nextSession.getTime();
  }

  // --- 搜尋與排序邏輯 ---
  let sortedCases = $state<Case[]>([]);
  let filteredCases = $state<Case[]>([]);

  $effect(() => {
    // 明確讀取所有依賴的響應式變數以確保正確觸發
    const currentCases = cases;
    const shouldHide = hideClosedCases;
    const query = searchQuery;
    const currentSortBy = sortBy;

    // 先篩選
    let filtered = [...currentCases];

    // 1. 根據「隱藏已結案」篩選
    if (shouldHide) {
      filtered = filtered.filter(
        (c) => c.case_status !== '結案' && c.case_status !== '取消' && c.case_status !== '轉介'
      );
    }

    // 2. 根據搜尋關鍵字篩選
    if (query.trim()) {
      const searchTerm = query.toLowerCase();
      filtered = filtered.filter((c) => {
        // 原有的搜尋條件
        const matchesBasic =
          c.name.toLowerCase().includes(searchTerm) ||
          c.client_id.toLowerCase().includes(searchTerm) ||
          c.case_status.toLowerCase().includes(searchTerm) ||
          (c.identifier_no && c.identifier_no.toLowerCase().includes(searchTerm));

        // 新增：標籤搜尋（支援 # 符號）
        const matchesTags =
          c.case_tags &&
          (c.case_tags.toLowerCase().includes(searchTerm) ||
            c.case_tags.toLowerCase().includes(`#${searchTerm}`));

        return matchesBasic || matchesTags;
      });
    }

    // 再排序
    const sorted = [...filtered];
    switch (currentSortBy) {
      case 'nextSession':
        sorted.sort((a, b) => getNextSessionTimestamp(a) - getNextSessionTimestamp(b));
        break;
      case 'name':
        sorted.sort((a, b) => a.name.localeCompare(b.name, 'zh-Hant'));
        break;
      case 'createdAt':
        sorted.sort((a, b) => b.created_at.localeCompare(a.created_at));
        break;
      default:
        break;
    }

    filteredCases = filtered;
    sortedCases = sorted;
  });
</script>

<main class="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 py-8 space-y-8">
  <div class="case-list-section">
    <div class="mb-6 space-y-4">
      <div class="flex justify-between items-center">
        <h2 class="text-3xl font-bold text-warm-gray-900">個案總覽</h2>

        <div class="flex items-center gap-4">
          <!-- 視圖切換按鈕 -->
          <div class="flex items-center gap-2 bg-cream-100 rounded-lg p-1">
            <button
              class="view-toggle-btn"
              class:active={viewMode === 'list'}
              onclick={() => uiStore.setViewMode('list')}
              type="button"
            >
              <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  stroke-width="2"
                  d="M4 6h16M4 12h16M4 18h16"
                ></path>
              </svg>
              列表
            </button>
            <button
              class="view-toggle-btn"
              class:active={viewMode === 'calendar'}
              onclick={() => uiStore.setViewMode('calendar')}
              type="button"
            >
              <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  stroke-width="2"
                  d="M8 7V3m8 4V3m-9 8h10M5 21h14a2 2 0 002-2V7a2 2 0 00-2-2H5a2 2 0 00-2 2v12a2 2 0 002 2z"
                ></path>
              </svg>
              行事曆
            </button>
          </div>

          <!-- 隱藏已結案核取方格 -->
          <label class="flex items-center gap-2 cursor-pointer">
            <input
              type="checkbox"
              bind:checked={hideClosedCases}
              class="w-4 h-4 text-brand-primary bg-cream-50 border-warm-gray-300 rounded focus:ring-brand-primary focus:ring-2"
            />
            <span class="text-sm font-medium text-warm-gray-700">隱藏已結案</span>
          </label>

          <!-- 排序選單（僅列表模式顯示） -->
          {#if viewMode === 'list'}
            <div class="flex items-center gap-2">
              <label for="sort-by" class="text-sm font-medium text-warm-gray-700">排序方式:</label>
              <select
                id="sort-by"
                bind:value={sortBy}
                class="rounded-lg border-warm-gray-300 shadow-sm text-sm py-2 px-3 bg-cream-50 text-warm-gray-900 focus:border-brand-primary focus:ring-2 focus:ring-brand-primary transition"
              >
                <option value="nextSession">依下次晤談</option>
                <option value="createdAt">依建立日期</option>
                <option value="name">依姓名</option>
              </select>
            </div>
          {/if}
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

      <!-- 新增：Hash-tag 列表 -->
      <HashTagList {cases} onTagClick={handleTagClick} />

      <!-- 搜尋結果統計 -->
      {#if searchQuery}
        <p class="text-sm text-warm-gray-600">
          找到 <span class="font-semibold text-brand-primary">{filteredCases.length}</span>
          筆符合「{searchQuery}」的個案
        </p>
      {/if}
    </div>

    {#if error}
      <p class="text-red-600 bg-red-50 border border-red-200 rounded-lg p-4">{error}</p>
    {:else if cases.length === 0}
      <p
        class="text-warm-gray-500 italic bg-cream-50 border border-warm-gray-200 rounded-lg p-6 text-center"
      >
        目前沒有任何個案資料，請在下方新增第一筆個案。
      </p>
    {:else}
      {#if viewMode === 'list'}
        <!-- 列表視圖 -->
        <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-6">
          {#each sortedCases as caseItem (caseItem.id)}
            <CaseCard case={caseItem} />
          {/each}
        </div>
      {:else}
        <!-- 行事曆視圖 -->
        <CalendarView {cases} {hideClosedCases} {searchQuery} />
      {/if}
    {/if}
  </div>

  <hr class="border-warm-gray-200" />

  <div class="form-section">
    <h2
      class="text-3xl font-bold text-warm-gray-900 mb-4 cursor-pointer select-none flex items-center gap-2 hover:text-brand-primary transition"
      onclick={() => uiStore.setFormVisible(!isFormVisible)}
    >
      {#if isFormVisible}
        <span>🔽</span>
      {:else}
        <span>▶️</span>
      {/if}
      新增個案
    </h2>

    {#if isFormVisible}
      <NewCaseForm onCaseAdded={loadCases} />
    {/if}
  </div>
</main>

<!-- 導覽系統 -->
<OnboardingTour
  steps={caseOverviewSteps}
  isOpen={$tourStore.isOpen}
  onComplete={() => tourStore.completeTour()}
  onSkip={() => tourStore.skipTour()}
  onAction={(action) => {
    const event = new CustomEvent('tour-action-request', { detail: action });
    window.dispatchEvent(event);
  }}
/>

<style>
  .view-toggle-btn {
    @apply px-3 py-2 rounded-md text-sm font-medium;
    @apply flex items-center gap-2;
    @apply text-warm-gray-700 bg-transparent;
    @apply hover:bg-white transition-all duration-200;
  }

  .view-toggle-btn.active {
    @apply bg-white text-brand-primary shadow-sm;
  }
</style>
