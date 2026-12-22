<!-- 設定「備份與加密」頁的「資料庫密碼」區塊：修改密碼、重新產生還原碼（畫布 A19）。 -->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onMount } from 'svelte';
  import '#lib/case/case.css';
  import { formatYmd } from '#lib/i18n/format.ts';
  import { t } from '#lib/i18n/index.svelte.ts';
  import Button from '#lib/ui/Button.svelte';
  import ChangePasswordDialog from './ChangePasswordDialog.svelte';
  import RegenerateCodeDialog from './RegenerateCodeDialog.svelte';
  import SettingsPane from './SettingsPane.svelte';

  type SecurityInfo = {
    passwordChangedAt: string | null;
    recoveryIssuedAt: string | null;
    hasRecoveryCode: boolean;
  };

  let info = $state<SecurityInfo | null>(null);
  let path = $state('');
  let changing = $state(false);
  let regenerating = $state(false);

  async function load() {
    try {
      info = await invoke<SecurityInfo>('security_info');
      path = (await invoke<{ path: string }>('database_location')).path;
    } catch (e) {
      console.error('讀取密碼與還原碼的紀錄失敗:', e);
    }
  }

  onMount(load);

  let recoveryLine = $derived.by(() => {
    if (!info) return '';
    if (!info.hasRecoveryCode) return t('security.recovery.none');
    return info.recoveryIssuedAt
      ? t('security.recovery.issued', { date: formatYmd(info.recoveryIssuedAt) })
      : t('security.recovery.present');
  });
</script>

<SettingsPane title={t('security.title')}>
  {#if info}
    <div class="cp-row wrap set-row">
      <span class="text">
        {info.passwordChangedAt
          ? t('security.passwordChanged', { date: formatYmd(info.passwordChangedAt) })
          : t('security.passwordChanged.unknown')}
      </span>
      <Button onclick={() => (changing = true)}>{t('changePassword.title')}</Button>
    </div>
    <div class="cp-row wrap set-row">
      <div class="cp-col text">
        <span>{recoveryLine}</span>
        <span class="cp-cap">{t('security.recovery.help')}</span>
      </div>
      <Button onclick={() => (regenerating = true)}>
        {info.hasRecoveryCode ? t('security.recovery.regenerate') : t('security.recovery.generate')}
      </Button>
    </div>
  {/if}
</SettingsPane>

<ChangePasswordDialog bind:open={changing} {path} onchanged={load} />
<RegenerateCodeDialog
  bind:open={regenerating}
  {path}
  hasCode={info?.hasRecoveryCode ?? false}
  onissued={load}
/>

<style>
  .wrap {
    flex-wrap: wrap;
  }
  .text {
    flex: 1 1 260px;
    font-size: 14px;
  }
</style>
