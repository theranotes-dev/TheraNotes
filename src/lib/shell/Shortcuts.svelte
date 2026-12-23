<!--
  全域的鍵盤快捷鍵、按住 Ctrl 捲動滾輪縮放，以及 F1 顯示的說明視窗。
  按鍵的定義在 shortcuts.ts。
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { page } from '$app/state';
  import { stepZoom } from '#lib/appearance/display.svelte.ts';
  import { t } from '#lib/i18n/index.svelte.ts';
  import {
    focusCaseSearch,
    goToCalendar,
    goToCases,
    goToToday,
    newRecord,
    startNewCase
  } from '#lib/navigation.ts';
  import ShortcutRows from '#lib/settings/ShortcutRows.svelte';
  import { holdsZoomKey, matchShortcut, SHORTCUT_GROUPS } from '#lib/shortcuts.ts';
  import { isAuthenticated } from '#lib/stores/authStore.ts';
  import { startTour } from '#lib/tour/tour.svelte.ts';
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import { togglePane } from './panes.svelte.ts';
  import { openSearch } from './search.svelte.ts';

  let helpOpen = $state(false);

  /** 正在寫紀錄或填寫個案資料，不離開目前的頁面 */
  function writing(): boolean {
    const route = page.route.id ?? '';
    return route.startsWith('/cases/') && route !== '/cases/[id=integer]';
  }

  /** 新增紀錄：開著某位個案時直接開始寫；沒有選擇個案時先到個案清單挑選 */
  function addRecord() {
    if (writing()) return;
    if (page.route.id === '/cases/[id=integer]') return newRecord(Number(page.params.id));
    return focusCaseSearch();
  }

  // 登入後才有作用
  const run = {
    search: () => openSearch(),
    today: () => goToToday(),
    cases: () => goToCases(),
    calendar: () => goToCalendar(),
    findClient: () => focusCaseSearch(),
    newCase: () => startNewCase(),
    newRecord: addRecord,
    toggleSidebar: () => togglePane('sidebar'),
    // 只有開著個案時，清單才能收合；還沒選擇個案時一律顯示
    toggleClientList: () => {
      if (page.route.id === '/cases/[id=integer]') void togglePane('clientList');
    },
    // 正在編輯的表單自己接收
    save: () => window.dispatchEvent(new CustomEvent('app-save-trigger'))
  };

  function onkeydown(event: KeyboardEvent) {
    const shortcut = matchShortcut(event);
    if (!shortcut) {
      // Windows 的 WebView 預設按 F5 或 Ctrl R 會重新載入，還沒保存的內容會消失。開發時保留
      const reload =
        event.key === 'F5' ||
        ((event.ctrlKey || event.metaKey) && event.key?.toLowerCase() === 'r');
      if (reload && import.meta.env.PROD) event.preventDefault();
      return;
    }
    // 登入前也攔下，不出現 WebView 內建的尋找列與存檔視窗
    event.preventDefault();
    // 按住不放只算一次
    if (event.repeat) return;
    if (shortcut === 'help' && helpOpen) {
      helpOpen = false;
      return;
    }
    // 對話框開著時不換頁也不觸發背景的功能：還原碼只顯示一次，還原也不能中途離開
    if (document.querySelector('dialog[open]')) return;
    if (shortcut === 'help') helpOpen = true;
    else if ($isAuthenticated) void run[shortcut]();
  }

  onMount(() => {
    // 在設定頁的幾個縮放級距間切換。觸控板一次會送出很多事件，換一級後稍等一下才接受下一次，
    // 免得一下子跳到底
    let lastStep = 0;
    function onwheel(event: WheelEvent) {
      if (!holdsZoomKey(event)) return;
      event.preventDefault();
      if (event.deltaY === 0 || event.timeStamp - lastStep < 150) return;
      lastStep = event.timeStamp;
      // 向下捲動縮小，向上捲動放大
      stepZoom(event.deltaY > 0 ? -1 : 1);
    }
    // 要取消瀏覽器自己的縮放，不能是 passive
    window.addEventListener('wheel', onwheel, { passive: false });
    return () => window.removeEventListener('wheel', onwheel);
  });
</script>

<svelte:window {onkeydown} />

<Dialog bind:open={helpOpen} title={t('settings.section.shortcuts')} width={680}>
  <div class="groups">
    {#each SHORTCUT_GROUPS as group (group.title)}
      <section>
        <h4>{t(group.title)}</h4>
        <ShortcutRows items={group.items} />
      </section>
    {/each}
  </div>
  {#snippet actions()}
    <!-- 導覽會換頁，登入後且沒有正在填寫的表單時才提供 -->
    {#if $isAuthenticated && !writing()}
      <Button
        onclick={() => {
          helpOpen = false;
          startTour();
        }}
      >
        {t('today.noCases.tour')}
      </Button>
    {/if}
    <!-- 看完按 Enter 就關閉，不會誤觸導覽 -->
    <Button autofocus onclick={() => (helpOpen = false)}>{t('common.close')}</Button>
  {/snippet}
</Dialog>

<style>
  .groups {
    columns: 2 260px;
    column-gap: 32px;
  }
  section {
    break-inside: avoid;
    /* 不用 margin：WebKit 會把它留到下一欄的開頭，兩欄標題就不齊 */
    padding-bottom: 16px;
  }
  h4 {
    margin: 0 0 4px;
    font-size: 14px;
    font-weight: 700;
  }
</style>
