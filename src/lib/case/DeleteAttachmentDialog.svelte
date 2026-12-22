<!-- 刪除附件的確認（畫布 A43）。 -->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';

  import { t } from '#lib/i18n/index.svelte.ts';
  import type { Session } from '#lib/types.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import { deleteErrorText, ownerLine, type Attachment } from './attachments.ts';

  type Props = {
    /** 要刪除的附件；null 時關閉 */
    item: Attachment | null;
    caseId: number;
    caseName: string;
    sessions: Session[];
    /** 個案的家庭圖就是這份附件，刪除後該欄位會一併清空 */
    genogram: boolean;
    ondeleted: () => void;
  };
  let { item = $bindable(), caseId, caseName, sessions, genogram, ondeleted }: Props = $props();

  let busy = $state(false);
  let failed = $state('');

  function close() {
    item = null;
    failed = '';
  }

  async function remove() {
    if (!item) return;
    busy = true;
    failed = '';
    try {
      await invoke('delete_attachment', { caseId, reference: item.reference });
      close();
      ondeleted();
    } catch (error) {
      console.error('刪除附件失敗:', error);
      failed = deleteErrorText(error);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog
  open={item !== null}
  title={item ? t('files.delete.title', { name: item.fileName }) : ''}
  role="alertdialog"
  dismissible={!busy}
  onclose={close}
>
  {#if item}
    <p>{ownerLine(caseName, item, sessions)}</p>
    <p class="ink">
      {t('files.delete.body')}{#if genogram}{t('files.delete.genogram')}{/if}{#if item.original}{t(
          'files.delete.original'
        )}{/if}
    </p>
    {#if failed}
      <Alert tone="danger" title={t('files.delete.failed')}>{failed}</Alert>
    {/if}
  {/if}
  {#snippet actions()}
    <Button onclick={close} disabled={busy}>{t('common.cancel')}</Button>
    <Button variant="danger" onclick={() => void remove()} disabled={busy}>
      {t('files.delete.confirm')}
    </Button>
  {/snippet}
</Dialog>

<style>
  .ink {
    color: var(--ink);
  }
</style>
