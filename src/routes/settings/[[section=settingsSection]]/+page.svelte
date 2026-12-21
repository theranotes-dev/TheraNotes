<!--
  設定（畫布 A15）：左邊是分類，右邊是該分類的內容。
  骨架只有 1.x 已有的三類，內容也先沿用 1.x 的畫面；新的設定頁與其他分類在 #75 加入。
-->
<script lang="ts">
  import { page } from '$app/state';
  import { t, type MessageKey } from '#lib/i18n/index.svelte.ts';
  import { resolve } from '$app/paths';
  import { SETTINGS_SECTIONS, type SettingsSection } from '#lib/navigation.ts';
  import GeneralSettings from '#lib/components/settings/GeneralSettings.svelte';
  import ScheduleSettings from '#lib/components/settings/ScheduleSettings.svelte';
  import FormSettings from '#lib/components/settings/FormSettings.svelte';
  import BackupSettings from '#lib/components/settings/BackupSettings.svelte';
  import PasswordSection from '#lib/components/settings/PasswordSection.svelte';

  let section = $derived((page.params.section ?? 'general') as SettingsSection);

  const labelKeys = {
    general: 'settings.section.general',
    form: 'settings.section.form',
    backup: 'settings.section.backup'
  } satisfies Record<SettingsSection, MessageKey>;
  const label = (s: SettingsSection) => t(labelKeys[s]);
</script>

<div class="screen">
  <nav class="crumb" aria-label={t('settings.breadcrumb')}>
    <a href={resolve('/settings/[[section=settingsSection]]', { section: 'general' })}>
      {t('settings.title')}
    </a>
    <span aria-hidden="true">/</span>
    <b>{label(section)}</b>
  </nav>
  <h1>{t('settings.title')}</h1>
  <div class="layout">
    <nav class="sections" aria-label={t('settings.sections')}>
      {#each SETTINGS_SECTIONS as s (s)}
        <a
          class="tn-nav"
          href={resolve('/settings/[[section=settingsSection]]', { section: s })}
          aria-current={s === section ? 'page' : undefined}
        >
          {label(s)}
        </a>
      {/each}
    </nav>
    <div class="panel settings-panel settings-panel-{section}">
      {#if section === 'general'}
        <ScheduleSettings />
        <GeneralSettings />
      {:else if section === 'form'}
        <FormSettings />
      {:else}
        <BackupSettings />
        <PasswordSection />
      {/if}
    </div>
  </div>
</div>

<style>
  .screen {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 16px 32px 32px;
  }
  .crumb {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    color: var(--ink-muted);
  }
  .crumb a {
    color: var(--ink-muted);
    text-decoration: none;
  }
  .crumb a:hover {
    color: var(--brand-strong);
    text-decoration: underline;
  }
  .crumb b {
    color: var(--ink);
    font-weight: 500;
  }
  h1 {
    margin: 0;
    font: var(--text-h2);
  }
  .layout {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 32px;
  }
  .sections {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: none;
    width: 180px;
  }
  a.tn-nav {
    text-decoration: none;
  }
  .panel {
    flex: 999 1 520px;
    max-width: 760px;
    min-width: 0;
  }
</style>
