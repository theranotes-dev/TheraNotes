<!--
  關閉視窗時的自動備份（畫布 A46）：設定為「每次關閉時」才會出現，備份完成後自動關閉，也可以略過。
  備份失敗不擋關閉；後端會記下來，下次開啟時於今日頁與設定頁說明。
-->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { exit } from '@tauri-apps/plugin-process';
  import { onMount } from 'svelte';
  import { t } from '#lib/i18n/index.svelte.ts';
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import ProgressBar from '#lib/ui/ProgressBar.svelte';
  import { flushDrafts } from '#lib/drafts.ts';
  import { problems, showProblem, showToast, toasts } from '#lib/ui/toast.svelte.ts';
  import { closingNote, isClosingHeld, withoutClosing } from './closeGuard.ts';

  let closing = $state(false);
  let progress = $state(0);

  onMount(() => {
    const stops = [
      getCurrentWindow().onCloseRequested(async (event) => {
        if (closing || isClosingHeld()) {
          event.preventDefault();
          const note = closingNote();
          if (note && !toasts.some((toast) => toast.message === note)) showToast(note);
          return;
        }
        // 剛輸入的內容還沒存成草稿時先存。存不進去就先不關閉，說明後再按一次才關閉
        if (!(await flushDrafts())) {
          const next = t('closing.draftFailed.next');
          if (!problems.some((problem) => problem.body === next)) {
            event.preventDefault();
            showProblem(t('record.draftFailed'), next, 'record.draftFailed');
            return;
          }
        }
        let due = false;
        try {
          due = await invoke<boolean>('backup_due_on_exit');
        } catch (error) {
          console.error('讀取備份設定失敗:', error);
        }
        // 等待的期間可能又按了一次關閉，或開始了不能中斷的工作
        if (closing || isClosingHeld()) {
          event.preventDefault();
          return;
        }
        if (!due) return;
        event.preventDefault();
        closing = true;
        progress = 0;
        // 結束前不再處理其他事，例如從檔案總管開啟的資料庫
        await withoutClosing(async () => {
          try {
            await invoke('auto_backup_on_exit');
          } catch (error) {
            console.error('關閉時備份失敗:', error);
          }
          await exit(0);
        });
      }),
      listen<number>('backup-progress', (event) => (progress = event.payload))
    ];
    return () => {
      for (const stop of stops) void stop.then((unlisten) => unlisten());
    };
  });
</script>

{#if closing}
  <Dialog open label={t('closingBackup.title')} dismissible={false}>
    <Loader class="closing-loader" label={t('closingBackup.title')} />
    <p class="help">{t('closingBackup.help')}</p>
    <ProgressBar label={t('closingBackup.title')} value={progress} />
    <div class="skip"><Button onclick={() => exit(0)}>{t('closingBackup.skip')}</Button></div>
  </Dialog>
{/if}

<style>
  :global(.tn-loader.closing-loader) {
    align-self: center;
    margin-top: 4px;
  }
  .help {
    text-align: center;
  }
  .skip {
    display: flex;
    justify-content: center;
    margin-top: 4px;
  }
</style>
