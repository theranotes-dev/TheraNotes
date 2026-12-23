<!-- 立即備份（畫布 A28）：選資料夾後備份，進行中顯示進度，完成後以操作訊息說明。 -->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { open as openDialog } from '@tauri-apps/plugin-dialog';
  import { errorText } from '#lib/errors.ts';
  import { t } from '#lib/i18n/index.svelte.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import PathField from '#lib/ui/PathField.svelte';
  import ProgressBar from '#lib/ui/ProgressBar.svelte';
  import { showToast } from '#lib/ui/toast.svelte.ts';
  import '#lib/case/case.css';
  import { withoutClosing } from '#lib/shell/closeGuard.ts';
  import { FOLDER_MISSING } from './backup.ts';
  import BackupStatus from './BackupStatus.svelte';

  type Props = {
    open?: boolean;
    /** 預先填入的資料夾 */
    folder: string;
    /** 預設的備份位置，由程式在備份時建立 */
    defaultFolder: string;
    last: Date | null;
    /** 備份完成後 */
    ondone: () => void;
  };

  let { open = $bindable(false), folder, defaultFolder, last, ondone }: Props = $props();

  let target = $state('');
  let error = $state('');
  let failed = $state('');
  let busy = $state(false);
  let progress = $state(0);
  const uid = $props.id();

  // 只在開啟的那一刻帶入資料夾，之後使用者改的內容不被蓋掉
  let wasOpen = false;
  $effect(() => {
    if (open && !wasOpen) {
      target = folder;
      error = failed = '';
      busy = false;
    }
    wasOpen = open;
  });

  async function browse() {
    try {
      const selected = await openDialog({
        directory: true,
        multiple: false,
        defaultPath: target.trim() || undefined
      });
      if (typeof selected === 'string') {
        target = selected;
        error = '';
      }
    } catch (browseError) {
      console.error('選擇資料夾失敗:', browseError);
    }
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    failed = '';
    error = target.trim() ? '' : t('backupDialog.empty');
    if (error) return;
    busy = true;
    progress = 0;
    let unlisten = () => {};
    try {
      unlisten = await listen<number>('backup-progress', (e) => (progress = e.payload));
      const chosen = target.trim();
      const backupDir = chosen === defaultFolder ? null : chosen;
      await withoutClosing(() => invoke('backup_database', { backupDir }));
      open = false;
      showToast(t('backupDialog.done'));
      ondone();
    } catch (backupError) {
      console.error('備份失敗:', backupError);
      const reason = errorText(backupError);
      if (String(backupError) === FOLDER_MISSING) error = reason;
      else failed = reason;
    } finally {
      unlisten();
      busy = false;
    }
  }
</script>

<Dialog
  bind:open
  title={busy ? undefined : t('backupDialog.title')}
  label={t('backupDialog.progress')}
  dismissible={!busy}
  closeOnBackdrop={false}
>
  {#if busy}
    <Loader class="centered" label={t('backupDialog.progress')} />
    <ProgressBar label={t('backupDialog.progress')} value={progress} />
  {:else}
    <form id="backup-{uid}" class="cp-col form" onsubmit={submit} novalidate>
      <PathField
        label={t('backupDialog.folder')}
        bind:value={target}
        {error}
        focusOnMount
        onbrowse={browse}
        onchange={() => (error = '')}
      />
      <span class="cp-cap">{t('backupDialog.help')}</span>
      <div class="cp-cap"><BackupStatus {last} /></div>
      {#if failed}
        <Alert tone="danger" title={t('backupDialog.failed')}>{failed}</Alert>
      {/if}
    </form>
  {/if}
  {#snippet actions()}
    {#if !busy}
      <Button onclick={() => (open = false)}>{t('common.cancel')}</Button>
      <Button variant="primary" type="submit" form="backup-{uid}">
        {t('backupDialog.submit')}
      </Button>
    {/if}
  {/snippet}
</Dialog>

<style>
  .form {
    gap: 12px;
  }
  :global(.tn-loader.centered) {
    align-self: center;
    margin-top: 4px;
  }
</style>
