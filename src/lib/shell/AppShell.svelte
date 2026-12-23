<!--
  新介面的外框：左邊側欄，右邊是目前的頁面（畫布 A0 的版面）。登入後才會出現。
  同時負責整個程式只需要一份的東西：Ctrl F 搜尋、操作訊息、贊助提示、操作導覽，以及登入後的自動備份檢查。
-->
<script lang="ts">
  import { BACKUP_FINISHED } from '#lib/settings/backup.ts';
  import { onMount, type Snippet } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { page } from '$app/state';
  import CaseDragTip from './CaseDragTip.svelte';
  import SearchDialog from './SearchDialog.svelte';
  import Sidebar from './Sidebar.svelte';
  import {
    adjustFields,
    fieldAdjusting,
    groupPicking,
    pickGroups
  } from '#lib/case/caseActions.svelte.ts';
  import FieldChooser from '#lib/case/FieldChooser.svelte';
  import GroupPicker from '#lib/case/GroupPicker.svelte';
  import ColumnResizer from '#lib/ui/ColumnResizer.svelte';
  import { t } from '#lib/i18n/index.svelte.ts';
  import Toaster from '#lib/ui/Toaster.svelte';
  import DonationReminder from '#lib/about/DonationReminder.svelte';
  import Tour from '#lib/tour/Tour.svelte';
  import { offerTour } from '#lib/tour/tour.svelte.ts';
  import { goToCalendar, goToCases, goToSettings, openCase } from '#lib/navigation.ts';
  import {
    loadFormatPreferences,
    loadGeneralPreferences,
    loadSchedulePreferences
  } from '#lib/preferences.svelte.ts';
  import {
    readLastRoute,
    rememberRoute,
    startRoute,
    type StartRoute
  } from '#lib/settings/startPage.ts';
  import { closeOver, isDocked, onOutsidePress } from './panes.svelte.ts';
  import { loadSidebar, loadSidebarSettings } from './sidebarData.svelte.ts';
  import type { Case } from '#lib/types.ts';

  let { children }: { children: Snippet } = $props();

  let caseCount = $state<number | null>(null);
  let reminderShown = $state(false);

  /** 新增個案：「建立個案」在畫面右下角 */
  const CLIENT_FORM_ROUTE = '/cases/new';

  // 上次離開的畫面要在記下這次的畫面之前先讀出來
  const lastRoute = readLastRoute();

  $effect(() => {
    // page.url 變了就表示換了頁
    void page.url;
    rememberRoute(window.location.hash);
    // 蓋在內容上方的側欄或清單，換頁後就收回
    closeOver();
  });

  function onEscape(event: KeyboardEvent) {
    if (event.key !== 'Escape' || event.defaultPrevented) return;
    // 正在選字（注音、拼音）時按的 Esc 屬於輸入法；視窗開著時是關閉視窗
    if (event.isComposing || event.keyCode === 229) return;
    if (!document.querySelector('dialog[open]')) closeOver();
  }

  /** 登入後依設定開啟今日、個案或上次離開的畫面 */
  async function openStartPage() {
    const preferences = await loadGeneralPreferences();
    // 只有停在首頁（今日）時才換頁，例如重新整理後停在原本的頁面就不動
    if (page.route.id !== '/') return;
    const route: StartRoute = startRoute(preferences.startPage, lastRoute);
    if (route.kind === 'cases') await goToCases({ replaceState: true });
    else if (route.kind === 'case') await openCase(route.id);
    else if (route.kind === 'calendar') await goToCalendar();
    else if (route.kind === 'settings') await goToSettings(route.section);
  }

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
    void loadSidebarSettings();
    // 行事曆與今日頁都會用到晤談長度等設定，登入後先讀一次
    void loadSchedulePreferences();
    void loadFormatPreferences();
    void openStartPage();
    const cancelTour = offerTour();

    (async () => {
      try {
        await invoke<boolean>('check_and_auto_backup');
      } catch (error) {
        // 後端會記下來，今日頁與設定頁會說明
        console.error('自動備份失敗:', error);
      }
      window.dispatchEvent(new CustomEvent(BACKUP_FINISHED));
    })();

    const refresh = () => {
      void loadCaseCount();
      void loadSidebar();
    };
    window.addEventListener('cases-changed', refresh);
    window.addEventListener('case-deleted', refresh);
    return () => {
      cancelTour();
      window.removeEventListener('cases-changed', refresh);
      window.removeEventListener('case-deleted', refresh);
    };
  });
</script>

<svelte:window onpointerdowncapture={onOutsidePress} onkeydown={onEscape} onresize={closeOver} />

<div class="shell">
  <Sidebar {caseCount} />
  {#if isDocked('sidebar')}
    <ColumnResizer column="sidebar" label={t('columns.sidebar')} />
  {/if}
  <div class="page">
    {@render children()}
  </div>
</div>

<SearchDialog />
<CaseDragTip />
<!-- 選擇個案的群組：個案頁的「更多操作」與各處的右鍵選單都會開啟 -->
<GroupPicker
  bind:open={() => groupPicking.current !== null, (open) => !open && pickGroups(null)}
  caseId={groupPicking.current?.id ?? 0}
  name={groupPicking.current?.name ?? ''}
/>
<FieldChooser
  bind:open={() => fieldAdjusting.current !== null, (open) => !open && adjustFields(null)}
  caseId={fieldAdjusting.current?.id ?? 0}
  name={fieldAdjusting.current?.name ?? ''}
/>
<Toaster raised={reminderShown || page.route.id === CLIENT_FORM_ROUTE} />
<DonationReminder bind:shown={reminderShown} />
<Tour />

<style>
  .shell {
    position: relative;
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
