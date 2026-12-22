<!--
  新介面的外框：左邊側欄，右邊是目前的頁面（畫布 A0 的版面）。登入後才會出現。
  同時負責整個程式只需要一份的東西：操作訊息、關於、贊助提示、使用導覽，以及登入後的自動備份檢查。
-->
<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { page } from '$app/state';
  import Sidebar from './Sidebar.svelte';
  import Toaster from '#lib/ui/Toaster.svelte';
  import About from '#lib/components/About.svelte';
  import DonationDialog from '#lib/components/DonationDialog.svelte';
  import FloatingHeartButton from '#lib/components/FloatingHeartButton.svelte';
  import OnboardingTour from '#lib/components/OnboardingTour.svelte';
  import { caseOverviewSteps } from '#lib/config/tourSteps.ts';
  import { tourStore } from '#lib/stores/tourStore.ts';
  import {
    goToCases,
    goToSettings,
    SETTINGS_SECTIONS,
    type SettingsSection
  } from '#lib/navigation.ts';
  import { loadSchedulePreferences } from '#lib/preferences.svelte.ts';
  import { loadSidebar } from './sidebarData.svelte.ts';
  import type { Case } from '#lib/types.ts';

  let { children }: { children: Snippet } = $props();

  let caseCount = $state<number | null>(null);
  let showAbout = $state(false);
  let showDonationDialog = $state(false);
  let showFloatingButton = $state(false);

  async function loadCaseCount() {
    try {
      caseCount = (await invoke<Case[]>('list_cases')).length;
    } catch (error) {
      console.error('讀取個案數量失敗:', error);
    }
  }

  onMount(() => {
    void loadCaseCount();
    void loadSidebar();
    // 行事曆與今日頁都會用到晤談長度等設定，登入後先讀一次
    void loadSchedulePreferences();
    tourStore.checkAndShowTour();

    (async () => {
      // 晤談紀錄累積 20 筆後顯示一次贊助提示
      try {
        const hasShownPrompt = await invoke<boolean>('get_donation_prompt_shown');
        if (!hasShownPrompt) {
          const totalSessions = await invoke<number>('get_total_session_count');
          if (totalSessions >= 20) showFloatingButton = true;
        }
      } catch (error) {
        console.error('檢查贊助提示失敗:', error);
      }

      try {
        const result = await invoke<string[] | null>('check_and_auto_backup');
        if (result && result.length > 0) console.log('自動備份完成:', result);
      } catch (error) {
        console.error('自動備份檢查失敗:', error);
      }
    })();

    const refresh = () => {
      void loadCaseCount();
      void loadSidebar();
    };
    window.addEventListener('cases-changed', refresh);
    window.addEventListener('case-deleted', refresh);
    return () => {
      window.removeEventListener('cases-changed', refresh);
      window.removeEventListener('case-deleted', refresh);
    };
  });

  // 使用導覽（#81 會更新）是從個案頁開始介紹的：導覽開啟的那一刻若不在個案頁，先切過去。
  // 只在開啟的瞬間做一次，導覽中途帶使用者去設定頁時不干涉。
  let tourWasOpen = false;
  $effect(() => {
    const open = $tourStore.isOpen;
    if (open && !tourWasOpen && page.route.id !== '/cases') void goToCases();
    tourWasOpen = open;
  });

  // 使用導覽會帶使用者看設定頁的各分類
  function handleTourAction(action: { type: string; payload?: unknown }) {
    if (action.type === 'open-settings') {
      void goToSettings('general');
    } else if (
      action.type === 'switch-settings-tab' &&
      (SETTINGS_SECTIONS as readonly unknown[]).includes(action.payload)
    ) {
      void goToSettings(action.payload as SettingsSection);
    }
  }
</script>

<div class="shell">
  <Sidebar {caseCount} onabout={() => (showAbout = true)} />
  <div class="page">
    {@render children()}
  </div>
</div>

<Toaster />
<About bind:isOpen={showAbout} />
<DonationDialog bind:isOpen={showDonationDialog} onClose={() => (showDonationDialog = false)} />
{#if showFloatingButton}
  <FloatingHeartButton
    onClick={() => {
      showFloatingButton = false;
      showDonationDialog = true;
    }}
  />
{/if}
<OnboardingTour
  steps={caseOverviewSteps}
  isOpen={$tourStore.isOpen}
  onComplete={() => tourStore.completeTour()}
  onSkip={() => tourStore.skipTour()}
  onAction={handleTourAction}
/>

<style>
  .shell {
    display: flex;
    height: 100vh;
    background: var(--bg);
    color: var(--ink);
  }
  .page {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
  }
</style>
