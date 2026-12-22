<!--
  清除舊版附件資料夾的確認。文字取自畫布 A51（升級完成時的提示）；從設定頁開啟時已經決定要清除，
  所以不含「亦可先保留」那一句。只刪除已完整移入資料庫的檔案。
-->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { plural, t } from '#lib/i18n/index.svelte.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import { showToast } from '#lib/ui/toast.svelte.ts';
  import '#lib/case/case.css';

  type Props = { open?: boolean; path: string; count: number; ondone: () => void };
  let { open = $bindable(false), path, count, ondone }: Props = $props();

  let busy = $state(false);
  let failed = $state('');

  $effect(() => {
    if (open) failed = '';
  });

  async function clear() {
    busy = true;
    failed = '';
    try {
      const removed = await invoke<number>('delete_legacy_attachment_originals');
      open = false;
      showToast(plural('legacyCleanup.done', removed));
      ondone();
    } catch (error) {
      // 不印出內容：可能含有檔名，而檔名可能含有個案姓名
      console.error('清除舊版附件失敗');
      failed = String(error);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog bind:open title={t('legacyCleanup.title')} role="alertdialog" dismissible={!busy}>
  <p>{plural('legacyCleanup.moved', count)}</p>
  <div class="cp-col folder">
    <span class="cp-cap">{t('legacyCleanup.folder')}</span>
    <span class="cp-mono path">{path}</span>
  </div>
  <p>{t('legacyCleanup.advice')}</p>
  {#if failed}
    <Alert tone="danger" title={t('legacyCleanup.failed')}>{failed}</Alert>
  {/if}
  {#snippet actions()}
    <Button onclick={() => (open = false)} disabled={busy}>{t('common.cancel')}</Button>
    <Button variant="primary" onclick={clear} disabled={busy}>
      {t('settings.backup.legacy.clear')}
    </Button>
  {/snippet}
</Dialog>

<style>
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
