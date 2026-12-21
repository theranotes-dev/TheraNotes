<!-- 設定「備份與加密」頁的「資料庫密碼」區塊：修改密碼、重新產生還原碼（畫布 A19）。 -->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onMount } from 'svelte';
  import '#lib/auth/auth.css';
  import { t } from '#lib/i18n/index.svelte.ts';
  import Button from '#lib/ui/Button.svelte';
  import ChangePasswordDialog from './ChangePasswordDialog.svelte';
  import RegenerateCodeDialog from './RegenerateCodeDialog.svelte';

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
      ? t('security.recovery.issued', { date: info.recoveryIssuedAt })
      : t('security.recovery.present');
  });
</script>

<section class="pane" aria-labelledby="security-title">
  <h2 id="security-title">{t('security.title')}</h2>
  {#if info}
    <div class="row">
      <span class="text">
        {info.passwordChangedAt
          ? t('security.passwordChanged', { date: info.passwordChangedAt })
          : t('security.passwordChanged.unknown')}
      </span>
      <Button onclick={() => (changing = true)}>{t('changePassword.title')}</Button>
    </div>
    <div class="row divided">
      <div class="text">
        <span>{recoveryLine}</span>
        <span class="auth-cap">{t('security.recovery.help')}</span>
      </div>
      <Button onclick={() => (regenerating = true)}>
        {info.hasRecoveryCode ? t('security.recovery.regenerate') : t('security.recovery.generate')}
      </Button>
    </div>
  {/if}
</section>

<ChangePasswordDialog bind:open={changing} {path} onchanged={load} />
<RegenerateCodeDialog
  bind:open={regenerating}
  {path}
  hasCode={info?.hasRecoveryCode ?? false}
  onissued={load}
/>

<style>
  .pane {
    display: flex;
    flex-direction: column;
    gap: 14px;
    margin-top: 24px;
    padding: 18px 22px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius-lg);
    color: var(--ink);
    font-family: var(--font-sans);
  }
  h2 {
    margin: 0;
    font: var(--text-h3);
    font-size: 16px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .row.divided {
    border-top: 1px solid var(--line);
    padding-top: 14px;
  }
  .text {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
    font-size: 14px;
  }
  .row :global(.tn-btn) {
    flex: none;
  }
</style>
