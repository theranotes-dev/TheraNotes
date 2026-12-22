<!--
  升級後第一次登入時，把 1.x 放在資料庫旁的附件移入資料庫：
  移入期間顯示進度（畫布 A52），完成後詢問是否清除原檔（A51）；有檔案沒有移入時一併說明。
  沒有舊附件時什麼都不顯示。放在登入後的畫面，掛上時就開始。
-->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onMount } from 'svelte';
  import { plural, t } from '#lib/i18n/index.svelte.ts';
  import {
    moveLegacyAttachments,
    type LegacyAttachmentProgress,
    type LegacyAttachmentReport
  } from '#lib/legacyAttachments.ts';
  import LegacyCleanupDialog from '#lib/settings/LegacyCleanupDialog.svelte';
  import LegacyUnmoved from '#lib/settings/LegacyUnmoved.svelte';
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import ProgressBar from '#lib/ui/ProgressBar.svelte';
  import '#lib/case/case.css';

  /** 很快就做完時不顯示進度，免得畫面閃一下（例如每次登入都會再找一次找不到的檔案） */
  const SHOW_AFTER_MS = 300;

  let progress = $state<LegacyAttachmentProgress | null>(null);
  let slow = $state(false);
  let report = $state<LegacyAttachmentReport | null>(null);
  let cleanupOpen = $state(false);
  let noticeOpen = $state(false);

  onMount(() => {
    const timer = setTimeout(() => (slow = true), SHOW_AFTER_MS);
    void moveLegacyAttachments((next) => (progress = next)).then((result) => {
      clearTimeout(timer);
      report = result;
      cleanupOpen = result?.askToDelete ?? false;
      noticeOpen = !cleanupOpen && (result?.reportUnmoved ?? false);
    });
    return () => clearTimeout(timer);
  });

  /** 之後不再詢問；沒有記下時，下次登入會再問一次 */
  function keep() {
    invoke('keep_legacy_attachment_originals').catch((error) =>
      console.error('無法記下保留舊檔案的選擇:', error)
    );
  }
</script>

{#if progress && slow}
  <Dialog open label={t('legacyMove.title')} dismissible={false}>
    <Loader class="legacy-move-loader" label={t('legacyMove.title')} />
    <p class="centered-text">{t('legacyMove.help')}</p>
    <span class="cp-cap cp-mono centered-text">
      {plural('legacyMove.count', progress.total, { done: progress.done })}
    </span>
    <ProgressBar
      label={t('legacyMove.title')}
      value={Math.round((progress.done / progress.total) * 100)}
    />
    <span class="cp-cap centered-text">{t('legacyMove.unchanged')}</span>
  </Dialog>
{/if}

{#if report}
  <LegacyCleanupDialog
    bind:open={cleanupOpen}
    path={report.folder}
    count={report.originals}
    missing={report.missing}
    failed={report.failed}
    onkeep={keep}
  />
  <Dialog bind:open={noticeOpen} title={t('legacyMove.unmoved.title')}>
    <LegacyUnmoved missing={report.missing} failed={report.failed} />
    <div class="cp-col folder">
      <span class="cp-cap">{t('legacyCleanup.folder')}</span>
      <span class="cp-mono path">{report.folder}</span>
    </div>
    {#snippet actions()}
      <Button variant="primary" onclick={() => (noticeOpen = false)}>{t('common.close')}</Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  :global(.tn-loader.legacy-move-loader) {
    align-self: center;
    margin-top: 4px;
  }
  .centered-text {
    text-align: center;
  }
  .folder {
    gap: 2px;
    padding: 10px 12px;
    border-radius: var(--radius-md);
    background: var(--bg-subtle);
  }
  .path {
    color: var(--ink);
    word-break: break-all;
  }
</style>
