<!-- 刪除個案的確認（畫布 A14）：先建議匯出，輸入個案代號後才能刪除。 -->
<script lang="ts">
  import { revealItemInDir } from '@tauri-apps/plugin-opener';

  import './case.css';
  import { plural, t } from '#lib/i18n/index.svelte.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import TextField from '#lib/ui/TextField.svelte';

  type Props = {
    open: boolean;
    name: string;
    clientId: string;
    records: number;
    files: number;
    /** 有附件的原檔仍留在舊版附件資料夾，會一併刪除 */
    originals?: boolean;
    busy?: boolean;
    /** 刪除失敗的原因 */
    failed?: string;
    /** 由這個視窗匯出的結果 */
    exported?: { count: number; path: string } | null;
    onexport: () => void;
    onconfirm: () => void;
  };
  let {
    open = $bindable(),
    name,
    clientId,
    records,
    files,
    originals = false,
    busy = false,
    failed = '',
    exported = null,
    onexport,
    onconfirm
  }: Props = $props();

  let typed = $state('');
  let matches = $derived(typed.trim() === clientId.trim());
  /** 打不開資料夾的檔案位置；重新匯出後就不是同一個檔案 */
  let folderFailed = $state('');

  async function openFolder(path: string) {
    folderFailed = '';
    try {
      await revealItemInDir(path);
    } catch (error) {
      console.error('開啟資料夾失敗:', error);
      folderFailed = path;
    }
  }

  // 每次開啟都要重新輸入
  $effect(() => {
    if (open) {
      typed = '';
      folderFailed = '';
    }
  });
</script>

<Dialog bind:open title={t('deleteCase.title', { name })} role="alertdialog" dismissible={!busy}>
  <div class="cp-col content">
    <p class="ink">
      {t('case.delete.body', { records, files })}{#if originals}{t('files.delete.original')}{/if}
    </p>
    <div class="cp-row export">
      <!-- 匯出後的訊息放在這裡：右下角的操作訊息會被這個視窗蓋住 -->
      <span class="cp-cap cp-sp" aria-live="polite">
        {exported ? plural('export.done', exported.count) : t('deleteCase.exportHint')}
      </span>
      {#if exported}
        {@const path = exported.path}
        <button type="button" class="tn-btn small" onclick={() => void openFolder(path)}>
          {t('export.openFolder')}
        </button>
      {/if}
      <button type="button" class="tn-btn small" onclick={onexport}>{t('case.export')}</button>
    </div>
    {#if folderFailed && folderFailed === exported?.path}
      <Alert tone="danger" title={t('export.openFolderFailed')} onclose={() => (folderFailed = '')}>
        {t('export.savedAt', { path: folderFailed })}
      </Alert>
    {/if}
    <TextField
      label={t('deleteCase.confirmLabel', { code: clientId })}
      bind:value={typed}
      placeholder={clientId}
      autocomplete="off"
      spellcheck="false"
      class="code"
    />
    {#if failed}
      <Alert tone="danger" title={t('deleteCase.failed')}>{failed}</Alert>
    {/if}
  </div>
  {#snippet actions()}
    <Button onclick={() => (open = false)} disabled={busy}>{t('common.cancel')}</Button>
    <Button variant="danger" disabled={!matches || busy} onclick={onconfirm}>
      {t('deleteCase.confirm')}
    </Button>
  {/snippet}
</Dialog>

<style>
  .content {
    gap: 12px;
  }
  .ink {
    color: var(--ink);
  }
  .export {
    padding: 10px 14px;
    border-radius: var(--radius-md);
    background: var(--bg-subtle);
  }
  .small {
    height: 32px;
  }
  .content :global(.tn-field) {
    width: auto;
  }
  .content :global(.code .tn-input) {
    font-family: var(--font-mono);
  }
</style>
