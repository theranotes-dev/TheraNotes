<!--
  從檔案總管或 Finder 對 .tndb 點兩下：
  - 還沒登入時直接改用那個資料庫，回到登入頁。
  - 已登入時先詢問，確認後關閉目前的資料庫。
  - 備份檔改以還原的方式處理；其他不能直接開啟的檔案說明原因，不變更資料庫位置。
  程式啟動時與開著的期間都會收到，後端先記著，由這裡取出處理。
-->
<script lang="ts">
  import '#lib/case/case.css';
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { onMount } from 'svelte';
  import { authFlow } from '#lib/auth/authFlow.svelte.ts';
  import { flushDrafts } from '#lib/drafts.ts';
  import { t, type MessageKey } from '#lib/i18n/index.svelte.ts';
  import RestoreDialog from '#lib/settings/RestoreDialog.svelte';
  import { isAuthenticated } from '#lib/stores/authStore.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import { isClosingHeld } from './closeGuard.ts';
  import { startOver } from './startOver.ts';

  type Refusal =
    'NOT_FOUND' | 'NOT_A_DATABASE' | 'BACKUP' | 'UNFINISHED_UPGRADE' | 'TEMPORARY' | 'NOT_WRITABLE';
  type Opened = { path: string; name: string; current: boolean; refusal: Refusal | null };

  /** 有不能中斷的工作時，隔多久再看一次 */
  const RETRY_MS = 1000;

  /** 可能有還沒取出的檔案 */
  let waiting = $state(false);
  /** 已登入，等使用者確認要不要改用 */
  let asking = $state<Opened | null>(null);
  /** 不能開啟的檔案與原因 */
  let refused = $state<{ name: string; reason: MessageKey } | null>(null);
  let backup = $state('');
  let restoring = $state(false);
  let hasCurrent = $state(true);

  let busy = $state(false);
  let failure = $state<{ title: MessageKey; next: MessageKey } | null>(null);

  onMount(() => {
    const arrived = () => (waiting = true);
    const listening = listen('database-file-opened', arrived);
    // 開始聽之後才看啟動時帶來的檔案，兩者之間不會漏掉
    listening.then(arrived, arrived);
    return () => void listening.then((stop) => stop());
  });

  $effect(() => {
    if (!waiting || authFlow.occupied || busy) return;
    if (isClosingHeld()) {
      // 匯出、備份、還原等工作做到一半：檔案留在後端，做完再處理
      waiting = false;
      setTimeout(() => (waiting = true), RETRY_MS);
      return;
    }
    waiting = false;
    void take();
  });

  async function take() {
    let opened: Opened | null = null;
    try {
      opened = await invoke<Opened | null>('take_opened_file');
    } catch (error) {
      console.error('讀取要開啟的檔案失敗:', error);
    }
    if (!opened || opened.current) return;
    asking = null;
    refused = null;
    failure = null;
    if (opened.refusal === 'BACKUP') {
      await startRestore(opened.path);
    } else if (opened.refusal) {
      refused = { name: opened.name, reason: `openFile.refused.${opened.refusal}` as MessageKey };
    } else if ($isAuthenticated) {
      asking = opened;
    } else {
      await openDatabase(opened);
    }
  }

  async function startRestore(path: string) {
    try {
      hasCurrent = (await invoke<{ exists: boolean }>('database_location')).exists;
    } catch (error) {
      console.error('讀取資料庫位置失敗:', error);
      hasCurrent = true;
    }
    // 還原前會先保留目前的資料，剛輸入的內容也要在裡面
    if ($isAuthenticated) await flushDrafts();
    backup = path;
    restoring = true;
  }

  async function openDatabase(opened: Opened) {
    if (busy) return;
    failure = null;
    if (isClosingHeld()) {
      failure = { title: 'openFile.busy', next: 'openFile.busy.next' };
      return;
    }
    busy = true;
    try {
      if ($isAuthenticated && !(await flushDrafts())) {
        failure = { title: 'record.draftFailed', next: 'openFile.draftFailed.next' };
        return;
      }
      await invoke('set_existing_db_path', { dbFilePath: opened.path });
    } catch (error) {
      console.error('變更資料庫位置失敗:', error);
      if (asking) failure = { title: 'openFile.failed', next: 'openFile.failed.next' };
      else refused = { name: opened.name, reason: 'openFile.failed.next' };
      return;
    } finally {
      busy = false;
    }
    startOver();
  }
</script>

{#if asking}
  <Dialog open title={t('openFile.ask.title')} dismissible={!busy} onclose={() => (asking = null)}>
    {#if busy}
      <Loader label={t('openFile.opening')} />
    {:else}
      <div class="cp-col body">
        <p>{t('openFile.ask.body')}</p>
        <span class="cp-mono path">{asking?.path}</span>
        {#if failure}
          <Alert tone="danger" title={t(failure.title)}>{t(failure.next)}</Alert>
        {/if}
      </div>
    {/if}
    {#snippet actions()}
      {#if !busy}
        <Button onclick={() => (asking = null)}>{t('common.cancel')}</Button>
        <Button variant="primary" onclick={() => asking && openDatabase(asking)}>
          {t('openFile.ask.submit')}
        </Button>
      {/if}
    {/snippet}
  </Dialog>
{/if}

{#if refused}
  <Dialog
    open
    title={t('openFile.refused.title', { name: refused.name })}
    onclose={() => (refused = null)}
  >
    <div class="cp-col body">
      <p>{t(refused.reason)}</p>
      <p class="cp-cap">{t('openFile.refused.unchanged')}</p>
    </div>
    {#snippet actions()}
      <Button variant="primary" onclick={() => (refused = null)}>{t('common.close')}</Button>
    {/snippet}
  </Dialog>
{/if}

<RestoreDialog bind:open={restoring} file={backup} signedIn={$isAuthenticated} {hasCurrent} />

<style>
  .body {
    gap: 12px;
  }
  .path {
    word-break: break-all;
  }
</style>
