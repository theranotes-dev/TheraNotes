<!--
  側欄（畫布 A0、A1）。釘選、自訂群組與最近開啟在 SidebarGroups，語言切換在最下方。
  個案旁的數字是全部個案的數量，設定頁「側欄」可關掉。
  收合後只剩一排圖示（A159）；視窗較窄時自動收合，展開時蓋在內容上方。見 panes.svelte.ts。
-->
<script lang="ts">
  import { page } from '$app/state';
  import { resolve } from '$app/paths';
  import { activeNavItem, type NavItem } from '#lib/navigation.ts';
  import { t } from '#lib/i18n/index.svelte.ts';
  import { sidebarSettings } from './sidebarData.svelte.ts';
  import LanguageSwitch from '#lib/ui/LanguageSwitch.svelte';
  import { columnCss, columnWidth } from '#lib/ui/columnWidths.svelte.ts';
  import { closeOver, isDocked, isOver } from './panes.svelte.ts';
  import PaneToggle from './PaneToggle.svelte';
  import SidebarGroups from './SidebarGroups.svelte';

  type Props = {
    caseCount?: number | null;
  };

  let { caseCount = null }: Props = $props();

  let active = $derived(activeNavItem(page.route.id, page.params.section));
  let docked = $derived(isDocked('sidebar'));
  let over = $derived(isOver('sidebar'));

  function current(item: NavItem) {
    return active === item ? 'page' : undefined;
  }

  /** 蓋在內容上方時，選了連結就收回；換頁由 AppShell 處理，這裡是按了目前所在的項目 */
  function onPicked(event: MouseEvent) {
    if (over && event.target instanceof Element && event.target.closest('a')) closeOver();
  }
</script>

{#snippet icon(item: NavItem)}
  <svg class="i" viewBox="0 0 24 24" aria-hidden="true">
    {#if item === 'today'}
      <path d="M4 11l8-7 8 7v8.5a.5.5 0 0 1-.5.5H15v-6H9v6H4.5a.5.5 0 0 1-.5-.5z" />
    {:else if item === 'cases'}
      <circle cx="9" cy="8" r="3.5" />
      <path d="M2.5 20a6.5 6.5 0 0 1 13 0M16 4.6a3.5 3.5 0 0 1 0 6.8M18 14a6.5 6.5 0 0 1 3.5 6" />
    {:else if item === 'calendar'}
      <rect x="3.5" y="5" width="17" height="15.5" rx="2.5" />
      <path d="M3.5 10h17M8 3v4M16 3v4" />
    {:else if item === 'backup'}
      <rect x="4.5" y="10.5" width="15" height="10" rx="2.5" />
      <path d="M8 10.5V7.5a4 4 0 0 1 8 0v3" />
    {:else if item === 'settings'}
      <circle cx="12" cy="12" r="3" />
      <path
        d="M8.41 5.77Q9.5 5.14 9.59 3.91Q9.68 2.69 11.18 2.69L12.82 2.69Q14.32 2.69 14.41 3.91Q14.5 5.14 15.59 5.77Q16.69 6.41 17.8 5.87Q18.91 5.33 19.66 6.63L20.48 8.05Q21.23 9.35 20.21 10.04Q19.19 10.73 19.19 12Q19.19 13.27 20.21 13.96Q21.23 14.65 20.48 15.95L19.66 17.37Q18.91 18.67 17.8 18.13Q16.69 17.59 15.59 18.23Q14.5 18.86 14.41 20.09Q14.32 21.31 12.82 21.31L11.18 21.31Q9.68 21.31 9.59 20.09Q9.5 18.86 8.41 18.23Q7.31 17.59 6.2 18.13Q5.09 18.67 4.34 17.37L3.52 15.95Q2.77 14.65 3.79 13.96Q4.81 13.27 4.81 12Q4.81 10.73 3.79 10.04Q2.77 9.35 3.52 8.05L4.34 6.63Q5.09 5.33 6.2 5.87Q7.31 6.41 8.41 5.77Z"
      />
    {:else}
      <circle cx="12" cy="12" r="9" />
      <path d="M12 11v5M12 8h.01" />
    {/if}
  </svg>
{/snippet}

<!-- 導覽的六個連結，展開與收合時都是這些；mini 是只有圖示的樣子 -->
{#snippet mainLinks(mini: boolean)}
  <a
    class={mini ? 'mini' : 'tn-nav'}
    href={resolve('/')}
    aria-current={current('today')}
    title={mini ? t('nav.today') : undefined}
    data-tour="nav-today"
  >
    {@render icon('today')}<span class={mini ? 'tn-sr-only' : undefined}>{t('nav.today')}</span>
  </a>
  <a
    class={mini ? 'mini' : 'tn-nav'}
    href={resolve('/cases')}
    aria-current={current('cases')}
    title={mini ? t('nav.cases') : undefined}
    data-tour="nav-cases"
  >
    {@render icon('cases')}<span class={mini ? 'tn-sr-only' : undefined}>{t('nav.cases')}</span>
    {#if caseCount && sidebarSettings.showCounts && !mini}
      <span class="tn-badge">{caseCount}</span>
    {/if}
  </a>
  <a
    class={mini ? 'mini' : 'tn-nav'}
    href={resolve('/calendar')}
    aria-current={current('calendar')}
    title={mini ? t('nav.calendar') : undefined}
    data-tour="nav-calendar"
  >
    {@render icon('calendar')}<span class={mini ? 'tn-sr-only' : undefined}>
      {t('nav.calendar')}
    </span>
  </a>
{/snippet}

{#snippet systemLinks(mini: boolean)}
  <a
    class={mini ? 'mini' : 'tn-nav'}
    href={resolve('/settings/[[section=settingsSection]]', { section: 'backup' })}
    aria-current={current('backup')}
    title={mini ? t('nav.backup') : undefined}
    data-tour="nav-backup"
  >
    {@render icon('backup')}<span class={mini ? 'tn-sr-only' : undefined}>{t('nav.backup')}</span>
  </a>
  <a
    class={mini ? 'mini' : 'tn-nav'}
    href={resolve('/settings/[[section=settingsSection]]', { section: 'general' })}
    aria-current={current('settings')}
    title={mini ? t('nav.settings') : undefined}
    data-tour="nav-settings"
  >
    {@render icon('settings')}<span class={mini ? 'tn-sr-only' : undefined}>
      {t('nav.settings')}
    </span>
  </a>
  <a
    class={mini ? 'mini' : 'tn-nav'}
    href={resolve('/about')}
    aria-current={current('about')}
    title={mini ? t('nav.about') : undefined}
  >
    {@render icon('about')}<span class={mini ? 'tn-sr-only' : undefined}>{t('nav.about')}</span>
  </a>
{/snippet}

{#if !docked}
  <!-- 展開的側欄蓋在上面時，下面這排不能用 -->
  <nav
    class="rail"
    data-pane={over ? undefined : 'sidebar'}
    aria-label={t('nav.main')}
    inert={over}
  >
    <PaneToggle pane="sidebar" expanded={false} large />
    <div class="gap"></div>
    {@render mainLinks(true)}
    <div class="push"></div>
    {@render systemLinks(true)}
  </nav>
{/if}

{#if docked || over}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
  <nav
    class={['tn-sidebar side', over && 'over']}
    data-pane="sidebar"
    aria-label={t('nav.main')}
    style:--column-width={over ? `${columnWidth('sidebar')}px` : columnCss('sidebar')}
    onclick={onPicked}
  >
    <div class="brand-row">
      <a class="tn-brand" href={resolve('/')}>
        <img src="/logo.png" width="28" height="28" alt="" />TheraNotes
      </a>
      <PaneToggle pane="sidebar" expanded />
    </div>

    {@render mainLinks(false)}

    <SidebarGroups canAddGroup={(caseCount ?? 0) > 0} />

    <div class="tn-group">{t('nav.system')}</div>
    {@render systemLinks(false)}

    <div class="foot"><LanguageSwitch /></div>
  </nav>
{/if}

<style>
  .side {
    display: flex;
    flex-direction: column;
    flex: none;
    width: var(--column-width);
    height: 100%;
    overflow-y: auto;
    /* 用 Tab 移到下面的項目時，不被固定在底部的語言切換蓋住 */
    scroll-padding-bottom: 68px;
  }
  /* 蓋在內容上方；選單與提示的 z-index 是 60 */
  .side.over {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    z-index: 30;
    max-width: calc(100% - 48px);
    box-shadow: var(--shadow-lg);
  }
  .rail {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    flex: none;
    width: 64px;
    height: 100%;
    box-sizing: border-box;
    padding: 12px 0;
    overflow-y: auto;
    background: var(--bg-subtle);
    border-right: 1px solid var(--line);
  }
  .rail .gap {
    flex: none;
    height: 4px;
  }
  .rail .push {
    flex: 1;
  }
  .mini {
    display: grid;
    place-content: center;
    flex: none;
    width: 40px;
    height: 40px;
    border-radius: var(--radius-md);
    color: var(--ink-muted);
  }
  .mini:hover {
    background: var(--surface-hover);
    color: var(--ink);
  }
  .mini[aria-current='page'] {
    background: var(--brand-soft);
    color: var(--brand-strong);
  }
  .mini .i {
    width: 20px;
    height: 20px;
  }
  .brand-row {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
  }
  .brand-row > :global(button) {
    margin-top: -2px;
  }
  /* 固定在側欄底部；項目多到要捲動時，其他項目從後面捲過去。負的外距抵銷側欄自己的內距 */
  .foot {
    position: sticky;
    bottom: calc(-1 * var(--space-4));
    margin: auto calc(-1 * var(--space-3)) calc(-1 * var(--space-4));
    padding: 12px calc(var(--space-3) + 4px) var(--space-4);
    background: var(--bg-subtle);
  }
  /* 設計系統的 tn-nav 是寫給 button 的，連結要拿掉底線 */
  a.tn-nav {
    text-decoration: none;
  }
  .i {
    width: 18px;
    height: 18px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.75;
    stroke-linecap: round;
    stroke-linejoin: round;
    flex: none;
  }
</style>
