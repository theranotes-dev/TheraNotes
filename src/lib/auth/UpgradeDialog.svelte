<!--
  升級舊版資料庫（登入與首次設定共用）：先詢問，升級期間顯示進行中，沒有完成時說明資料的狀態並可再試一次。
  畫布上沒有這個畫面，版面依 A32（修改密碼）與 A53（進行中）。
-->
<script lang="ts">
  import { errorDetail } from '#lib/errors.ts';
  import { t } from '#lib/i18n/index.svelte.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import ProgressBar from '#lib/ui/ProgressBar.svelte';
  import '#lib/case/case.css';
  import { UPGRADE_DISK_FULL, type UnlockFailure } from './unlockFailure.ts';

  type Props = {
    working?: boolean;
    /** 上一次升級沒有完成的原因 */
    failure?: UnlockFailure | null;
    onconfirm: () => void;
    oncancel: () => void;
  };

  let { working = false, failure = null, onconfirm, oncancel }: Props = $props();

  const focusOnMount = (node: HTMLElement) => node.focus();

  // 原本的 .db 仍可用舊版開啟；升級前的備份（.tndb）則是給還原用的
  let openableInOldVersion = $derived(failure?.kept?.toLowerCase().endsWith('.db') ?? false);
</script>

<Dialog
  open
  title={working ? undefined : t('upgradeDialog.title')}
  label={t('upgradeDialog.progress.title')}
  closeOnBackdrop={false}
  dismissible={!working}
  onclose={oncancel}
>
  {#if working}
    <Loader class="centered" label={t('upgradeDialog.progress.title')} />
    <p class="centered-text">{t('upgradeDialog.progress.help')}</p>
    <!-- 升級沒有可靠的進度可回報 -->
    <ProgressBar label={t('upgradeDialog.progress.title')} />
    <span class="cp-cap centered-text">{t('upgradeDialog.progress.after')}</span>
  {:else if failure}
    <Alert tone="danger" title={t('upgradeDialog.failed.title')}>
      <span>{t('upgradeDialog.failed.unchanged')}</span>
      <span>
        {failure.code === UPGRADE_DISK_FULL
          ? t('upgradeDialog.failed.diskFull')
          : t('upgradeDialog.failed.retry')}
      </span>
    </Alert>
    {#if failure.kept}
      <div class="cp-col kept">
        <span class="cp-cap">
          {openableInOldVersion
            ? t('upgradeDialog.failed.original')
            : t('upgradeDialog.failed.backup')}
        </span>
        <span class="cp-mono path">{failure.kept}</span>
      </div>
      {#if openableInOldVersion}
        <span class="cp-cap">{t('upgradeDialog.failed.oldVersion')}</span>
      {/if}
    {/if}
    {#if failure.detail}
      <span class="cp-cap detail">
        {t('upgradeDialog.failed.detail', { detail: errorDetail(failure.detail) })}
      </span>
    {/if}
  {:else}
    <p>{t('upgradeDialog.intro')}</p>
    <p>{t('upgradeDialog.noOldVersion')}</p>
    <p>{t('upgradeDialog.keepsOriginal')}</p>
  {/if}

  {#snippet actions()}
    {#if !working}
      <Button onclick={oncancel}>{t('common.cancel')}</Button>
      <!-- 進行中的畫面沒有按鈕，失敗後把焦點放回可以接著按的地方 -->
      <Button variant="primary" onclick={onconfirm} {@attach failure && focusOnMount}>
        {failure ? t('upgradeDialog.failed.again') : t('upgradeDialog.confirm')}
      </Button>
    {/if}
  {/snippet}
</Dialog>

<style>
  .kept {
    gap: 2px;
    padding: 10px 12px;
    border-radius: var(--radius-md);
    background: var(--bg-subtle);
  }
  .path {
    color: var(--ink);
  }
  .path,
  .detail {
    word-break: break-all;
  }
  :global(.tn-loader.centered) {
    align-self: center;
    margin-top: 4px;
  }
  .centered-text {
    text-align: center;
  }
</style>
