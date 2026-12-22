<!--
  清除舊版附件資料夾的確認（畫布 A51）。只刪除已完整移入資料庫的檔案。
  - 升級後移入附件時（給 onkeep）：可以選「先保留」，之後不再詢問，刪除附件時也不更動原檔。
  - 從設定頁開啟時已經決定要清除，所以不含「亦可先保留」那一句。
-->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { errorText } from '#lib/errors.ts';
  import { plural, t } from '#lib/i18n/index.svelte.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import { withoutClosing } from '#lib/shell/closeGuard.ts';
  import { showToast } from '#lib/ui/toast.svelte.ts';
  import '#lib/case/case.css';
  import LegacyUnmoved from './LegacyUnmoved.svelte';

  type Props = {
    open?: boolean;
    path: string;
    count: number;
    /** 找不到檔案、無法移入的附件數 */
    missing?: number;
    /** 檔案還在，但沒有移入的附件數；清除時不會刪除它們 */
    failed?: number;
    ondone?: () => void;
    onkeep?: () => void;
  };
  let {
    open = $bindable(false),
    path,
    count,
    missing = 0,
    failed = 0,
    ondone,
    onkeep
  }: Props = $props();

  let busy = $state(false);
  let failure = $state('');

  $effect(() => {
    if (open) failure = '';
  });

  async function clear() {
    busy = true;
    failure = '';
    try {
      const removed = await withoutClosing(() =>
        invoke<number>('delete_legacy_attachment_originals')
      );
      open = false;
      showToast(plural('legacyCleanup.done', removed));
      ondone?.();
    } catch (error) {
      // 不印出內容：可能含有檔名，而檔名可能含有個案姓名
      console.error('清除舊版附件失敗');
      failure = errorText(error);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog
  bind:open
  title={t('legacyCleanup.title')}
  role="alertdialog"
  dismissible={!busy}
  onclose={onkeep}
>
  <p>{plural('legacyCleanup.moved', count)}</p>
  <div class="cp-col folder">
    <span class="cp-cap">{t('legacyCleanup.folder')}</span>
    <span class="cp-mono path">{path}</span>
  </div>
  <!-- 還有檔案留在舊資料夾時，不說整個資料夾都不再需要，免得使用者自行刪除 -->
  <p>{failed > 0 ? t('legacyCleanup.advice.movedOnly') : t('legacyCleanup.advice')}</p>
  <LegacyUnmoved {missing} {failed} />
  {#if onkeep}
    <span class="cp-cap">{t('legacyCleanup.later')}</span>
  {/if}
  {#if busy}
    <!-- 逐一比對後才刪除，附件多時需要一點時間 -->
    <Loader inline size="sm" label={t('legacyCleanup.clearing')} />
  {/if}
  {#if failure}
    <Alert tone="danger" title={t('legacyCleanup.failed')}>{failure}</Alert>
  {/if}
  {#snippet actions()}
    <Button
      onclick={() => {
        open = false;
        onkeep?.();
      }}
      disabled={busy}
    >
      {onkeep ? t('legacyCleanup.keep') : t('common.cancel')}
    </Button>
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
