<script lang="ts">
  import { tabStore } from '#lib/stores/tabStore.ts';
  import Tab from '#lib/components/Tab.svelte';
  import { onMount } from 'svelte';
  import { openUrl } from '@tauri-apps/plugin-opener';
  import { invoke } from '@tauri-apps/api/core';

  // 為了之後顯示內容，我們先把會用到的「頁面元件」都引入進來
  import CaseOverview from '#lib/components/CaseOverview.svelte';
  import CaseDetail from '#lib/components/CaseDetail.svelte';
  import Settings from '#lib/components/Settings.svelte';
  import DonationDialog from '#lib/components/DonationDialog.svelte';
  import FloatingHeartButton from '#lib/components/FloatingHeartButton.svelte';
  import About from '#lib/components/About.svelte';

  // 用 $derived 找出目前作用中的 tab 物件，方便我們使用
  let activeTab = $derived($tabStore.tabs.find((t) => t.id === $tabStore.activeTabId));

  // 彈窗狀態
  let showAbout = $state(false);
  let showSettings = $state(false);
  let showDonationDialog = $state(false);
  let showFloatingButton = $state(false);
  let settingsActiveTab = $state<'general' | 'backup' | 'form'>('general');

  // 監聽快捷鍵事件
  onMount(() => {
    function handleGoToOverview() {
      tabStore.setActiveTab('overview');
    }

    function handleToggleShortcuts() {
      // 觸發快捷鍵說明彈窗（在 +layout.svelte）
      const event = new CustomEvent('toggle-shortcuts-help');
      window.dispatchEvent(event);
    }

    function handleTourActionRequest(event: any) {
      handleTourAction(event.detail);
    }

    window.addEventListener('app-goto-overview', handleGoToOverview);
    window.addEventListener('tour-action-request', handleTourActionRequest);

    // 檢查贊助提示邏輯（異步執行）
    (async () => {
      try {
        const hasShownPrompt = await invoke<boolean>('get_donation_prompt_shown');

        if (!hasShownPrompt) {
          const totalSessions = await invoke<number>('get_total_session_count');

          if (totalSessions >= 20) {
            // 顯示懸浮按鈕
            showFloatingButton = true;
          }
        }
      } catch (error) {
        console.error('檢查贊助提示失敗:', error);
      }

      // 檢查並執行自動備份
      try {
        const result = await invoke<string[] | null>('check_and_auto_backup');
        if (result && result.length > 0) {
          console.log('自動備份完成:', result);
        }
      } catch (error) {
        console.error('自動備份檢查失敗:', error);
      }
    })();

    return () => {
      window.removeEventListener('app-goto-overview', handleGoToOverview);
      window.removeEventListener('tour-action-request', handleTourActionRequest);
    };
  });

  function handleFloatingButtonClick() {
    showFloatingButton = false;
    showDonationDialog = true;
  }

  function handleDonationDialogClose() {
    showDonationDialog = false;
  }

  function openShortcutsHelp() {
    const event = new CustomEvent('toggle-shortcuts-help');
    window.dispatchEvent(event);
  }

  function startTour() {
    // 切換到個案總覽頁面
    tabStore.setActiveTab('overview');
    // 等待頁面切換完成後啟動導覽
    setTimeout(() => {
      const event = new CustomEvent('app-start-tour');
      window.dispatchEvent(event);
    }, 100);
  }

  // 處理導覽動作
  function handleTourAction(action: any) {
    if (!action) return;

    switch (action.type) {
      case 'open-settings':
        showSettings = true;
        settingsActiveTab = 'general';
        break;
      case 'switch-settings-tab':
        if (action.payload) {
          settingsActiveTab = action.payload;
        }
        break;
    }
  }

  async function openSponsorLink(event: MouseEvent) {
    event.preventDefault();
    try {
      await openUrl('https://portaly.cc/TheraNotes/support');
    } catch (error) {
      console.error('無法開啟贊助連結:', error);
      alert('無法開啟贊助連結，請手動訪問：https://portaly.cc/TheraNotes/support');
    }
  }
</script>

<div class="flex h-screen flex-col bg-cream-100">
  <!-- Header with Brand -->
  <div class="bg-cream-50 border-b border-warm-gray-200 shadow-sm">
    <div class="px-6 py-3 flex items-center justify-between">
      <div class="flex items-center gap-3">
        <img src="/logo.png" alt="TheraNotes" class="w-10 h-10 drop-shadow-md" />
        <h1 class="text-xl font-bold text-warm-gray-900">TheraNotes</h1>
      </div>

      <div class="flex items-center gap-2">
        <!-- 使用導覽按鈕 -->
        <button
          onclick={startTour}
          class="relative flex items-center gap-2 px-4 py-2 text-sm font-medium text-warm-gray-700 transition-colors duration-200 rounded-lg hover:text-brand-primary hover:bg-brand-secondary tour-pulse"
          title="重新觀看使用導覽"
        >
          <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path
              stroke-linecap="round"
              stroke-linejoin="round"
              stroke-width="2"
              d="M8.228 9c.549-1.165 2.03-2 3.772-2 2.21 0 4 1.343 4 3 0 1.4-1.278 2.575-3.006 2.907-.542.104-.994.54-.994 1.093m0 3h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z"
            ></path>
          </svg>
          <span>使用導覽</span>
        </button>

        <!-- 設定按鈕 -->
        <button
          onclick={() => {
            showSettings = true;
          }}
          class="relative flex items-center gap-2 px-4 py-2 text-sm font-medium text-warm-gray-700 transition-colors duration-200 rounded-lg hover:text-brand-primary hover:bg-cream-100"
          title="設定"
        >
          <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path
              stroke-linecap="round"
              stroke-linejoin="round"
              stroke-width="2"
              d="M10.325 4.317c.426-1.756 2.924-1.756 3.35 0a1.724 1.724 0 002.573 1.066c1.543-.94 3.31.826 2.37 2.37a1.724 1.724 0 001.065 2.572c1.756.426 1.756 2.924 0 3.35a1.724 1.724 0 00-1.066 2.573c.94 1.543-.826 3.31-2.37 2.37a1.724 1.724 0 00-2.572 1.065c-.426 1.756-2.924 1.756-3.35 0a1.724 1.724 0 00-2.573-1.066c-1.543.94-3.31-.826-2.37-2.37a1.724 1.724 0 00-1.065-2.572c-1.756-.426-1.756-2.924 0-3.35a1.724 1.724 0 001.066-2.573c-.94-1.543.826-3.31 2.37-2.37.996.608 2.296.07 2.572-1.065z"
            ></path>
            <path
              stroke-linecap="round"
              stroke-linejoin="round"
              stroke-width="2"
              d="M15 12a3 3 0 11-6 0 3 3 0 016 0z"
            ></path>
          </svg>
          <span>設定</span>
        </button>

        <!-- 關於 TheraNotes 按鈕 -->
        <button
          onclick={() => (showAbout = true)}
          class="flex items-center gap-2 px-4 py-2 text-sm font-medium text-warm-gray-700 transition-colors duration-200 rounded-lg hover:text-brand-primary hover:bg-cream-100"
          title="關於 TheraNotes"
        >
          <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path
              stroke-linecap="round"
              stroke-linejoin="round"
              stroke-width="2"
              d="M13 16h-1v-4h-1m1-4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z"
            ></path>
          </svg>
          <span>關於</span>
        </button>

        <!-- 快捷鍵說明按鈕 -->
        <button
          onclick={openShortcutsHelp}
          class="flex items-center gap-2 px-4 py-2 text-sm font-medium text-warm-gray-700 transition-colors duration-200 rounded-lg hover:text-brand-primary hover:bg-cream-100"
          title="鍵盤快捷鍵說明 (F1)"
        >
          <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path
              stroke-linecap="round"
              stroke-linejoin="round"
              stroke-width="2"
              d="M12 4v1m6 11h2m-6 0h-2v4m0-11v3m0 0h.01M12 12h4.01M16 20h4M4 12h4m12 0h.01M5 8h2a1 1 0 001-1V5a1 1 0 00-1-1H5a1 1 0 00-1 1v2a1 1 0 001 1zm12 0h2a1 1 0 001-1V5a1 1 0 00-1-1h-2a1 1 0 00-1 1v2a1 1 0 001 1zM5 20h2a1 1 0 001-1v-2a1 1 0 00-1-1H5a1 1 0 00-1 1v2a1 1 0 001 1z"
            ></path>
          </svg>
          <span>快捷鍵</span>
        </button>
      </div>
    </div>
  </div>

  <!-- Tabs -->
  <div class="flex border-b border-warm-gray-200 bg-cream-50">
    {#each $tabStore.tabs as tab (tab.id)}
      <Tab {tab} isActive={tab.id === $tabStore.activeTabId} />
    {/each}
  </div>

  <!-- Main Content -->
  <div class="flex-1 overflow-y-auto">
    <!-- 個案總覽頁面 -->
    {#if $tabStore.tabs.some((t) => t.type === 'overview')}
      <div class:hidden={$tabStore.activeTabId !== 'overview'}>
        <CaseOverview />
      </div>
    {/if}

    <!-- 為每個個案分頁創建獨立的組件實例，用 CSS 控制顯示/隱藏 -->
    {#each $tabStore.tabs as tab (tab.id)}
      {#if tab.type === 'caseDetail'}
        {#if tab.caseId !== undefined}
          <div class:hidden={tab.id !== $tabStore.activeTabId}>
            <CaseDetail caseId={tab.caseId} />
          </div>
        {:else}
          <div class:hidden={tab.id !== $tabStore.activeTabId}>
            <p class="p-6 text-red-500">錯誤：無法顯示個案詳細資料，因為缺少個案 ID。</p>
          </div>
        {/if}
      {/if}
    {/each}
  </div>
</div>
<!-- 關於 TheraNotes 彈窗 -->
<About bind:isOpen={showAbout} />

<!-- 設定彈窗 -->
<Settings bind:isOpen={showSettings} bind:activeTab={settingsActiveTab} />

<!-- 贊助對話框 -->
<DonationDialog bind:isOpen={showDonationDialog} onClose={handleDonationDialogClose} />

<!-- 懸浮愛心按鈕 -->
{#if showFloatingButton}
  <FloatingHeartButton onClick={handleFloatingButtonClick} />
{/if}

<style>
  .tour-pulse {
    animation: subtle-pulse 3s ease-in-out infinite;
  }

  @keyframes subtle-pulse {
    0%,
    100% {
      opacity: 1;
    }
    50% {
      opacity: 0.85;
    }
  }
</style>
