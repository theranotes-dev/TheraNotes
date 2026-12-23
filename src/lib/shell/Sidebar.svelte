<!--
  側欄（畫布 A0、A1）。釘選、自訂群組與最近開啟在 SidebarGroups，語言切換在最下方。
  個案旁的數字是全部個案的數量，設定頁「側欄」可關掉。
-->
<script lang="ts">
  import { page } from '$app/state';
  import { resolve } from '$app/paths';
  import { activeNavItem, type NavItem } from '#lib/navigation.ts';
  import { t } from '#lib/i18n/index.svelte.ts';
  import { sidebarSettings } from './sidebarData.svelte.ts';
  import LanguageSwitch from '#lib/ui/LanguageSwitch.svelte';
  import { columnCss } from '#lib/ui/columnWidths.svelte.ts';
  import SidebarGroups from './SidebarGroups.svelte';

  type Props = {
    caseCount?: number | null;
  };

  let { caseCount = null }: Props = $props();

  let active = $derived(activeNavItem(page.route.id, page.params.section));

  function current(item: NavItem) {
    return active === item ? 'page' : undefined;
  }
</script>

<nav class="tn-sidebar side" aria-label={t('nav.main')} style:--column-width={columnCss('sidebar')}>
  <a class="tn-brand" href={resolve('/')}>
    <img src="/logo.png" width="28" height="28" alt="" />TheraNotes
  </a>

  <a class="tn-nav" href={resolve('/')} aria-current={current('today')} data-tour="nav-today">
    <svg class="i" viewBox="0 0 24 24" aria-hidden="true">
      <path d="M4 11l8-7 8 7v8.5a.5.5 0 0 1-.5.5H15v-6H9v6H4.5a.5.5 0 0 1-.5-.5z" />
    </svg>{t('nav.today')}
  </a>
  <a class="tn-nav" href={resolve('/cases')} aria-current={current('cases')} data-tour="nav-cases">
    <svg class="i" viewBox="0 0 24 24" aria-hidden="true">
      <circle cx="9" cy="8" r="3.5" />
      <path d="M2.5 20a6.5 6.5 0 0 1 13 0M16 4.6a3.5 3.5 0 0 1 0 6.8M18 14a6.5 6.5 0 0 1 3.5 6" />
    </svg>{t('nav.cases')}
    {#if caseCount && sidebarSettings.showCounts}
      <span class="tn-badge">{caseCount}</span>
    {/if}
  </a>
  <a
    class="tn-nav"
    href={resolve('/calendar')}
    aria-current={current('calendar')}
    data-tour="nav-calendar"
  >
    <svg class="i" viewBox="0 0 24 24" aria-hidden="true">
      <rect x="3.5" y="5" width="17" height="15.5" rx="2.5" />
      <path d="M3.5 10h17M8 3v4M16 3v4" />
    </svg>{t('nav.calendar')}
  </a>

  <SidebarGroups canAddGroup={(caseCount ?? 0) > 0} />

  <div class="tn-group">{t('nav.system')}</div>
  <a
    class="tn-nav"
    href={resolve('/settings/[[section=settingsSection]]', { section: 'backup' })}
    aria-current={current('backup')}
    data-tour="nav-backup"
  >
    <svg class="i" viewBox="0 0 24 24" aria-hidden="true">
      <rect x="4.5" y="10.5" width="15" height="10" rx="2.5" />
      <path d="M8 10.5V7.5a4 4 0 0 1 8 0v3" />
    </svg>{t('nav.backup')}
  </a>
  <a
    class="tn-nav"
    href={resolve('/settings/[[section=settingsSection]]', { section: 'general' })}
    aria-current={current('settings')}
    data-tour="nav-settings"
  >
    <svg class="i" viewBox="0 0 24 24" aria-hidden="true">
      <circle cx="12" cy="12" r="3" />
      <path
        d="M8.41 5.77Q9.5 5.14 9.59 3.91Q9.68 2.69 11.18 2.69L12.82 2.69Q14.32 2.69 14.41 3.91Q14.5 5.14 15.59 5.77Q16.69 6.41 17.8 5.87Q18.91 5.33 19.66 6.63L20.48 8.05Q21.23 9.35 20.21 10.04Q19.19 10.73 19.19 12Q19.19 13.27 20.21 13.96Q21.23 14.65 20.48 15.95L19.66 17.37Q18.91 18.67 17.8 18.13Q16.69 17.59 15.59 18.23Q14.5 18.86 14.41 20.09Q14.32 21.31 12.82 21.31L11.18 21.31Q9.68 21.31 9.59 20.09Q9.5 18.86 8.41 18.23Q7.31 17.59 6.2 18.13Q5.09 18.67 4.34 17.37L3.52 15.95Q2.77 14.65 3.79 13.96Q4.81 13.27 4.81 12Q4.81 10.73 3.79 10.04Q2.77 9.35 3.52 8.05L4.34 6.63Q5.09 5.33 6.2 5.87Q7.31 6.41 8.41 5.77Z"
      />
    </svg>{t('nav.settings')}
  </a>
  <a class="tn-nav" href={resolve('/about')} aria-current={current('about')}>
    <svg class="i" viewBox="0 0 24 24" aria-hidden="true">
      <circle cx="12" cy="12" r="9" />
      <path d="M12 11v5M12 8h.01" />
    </svg>{t('nav.about')}
  </a>

  <div class="foot"><LanguageSwitch /></div>
</nav>

<style>
  .side {
    display: flex;
    flex-direction: column;
    flex: none;
    width: var(--column-width);
    height: 100%;
    overflow-y: auto;
  }
  /* 貼齊側欄底部；項目多到要捲動時接在最後 */
  .foot {
    margin-top: auto;
    padding: 12px 4px 0;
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
