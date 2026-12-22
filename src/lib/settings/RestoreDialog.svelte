<!--
  還原資料庫（畫布 A29）：選備份檔後先顯示備份時間與內容，還原前目前的資料會先備份。
  設定頁與登入畫面共用；登入前沒有金鑰，看不到備份的內容。
-->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { open as openDialog } from '@tauri-apps/plugin-dialog';
  import { errorText } from '#lib/errors.ts';
  import { formatDateTime } from '#lib/i18n/format.ts';
  import { holdScreen } from '#lib/auth/authFlow.svelte.ts';
  import { plural, t, type MessageKey } from '#lib/i18n/index.svelte.ts';
  import Notice from '#lib/auth/Notice.svelte';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import PathField from '#lib/ui/PathField.svelte';
  import { withoutClosing } from '#lib/shell/closeGuard.ts';
  import '#lib/case/case.css';
  import { backupsFolder, type BackupSettings, type BackupSummary } from './backup.ts';

  type BackupInfo = {
    createdAt: string | null;
    cases: number | null;
    sessions: number | null;
    /** 備份來自另一個資料庫 */
    otherDatabase?: boolean;
    /** 原本的資料夾不在，還原後改放在這裡 */
    newLocation?: string | null;
  };
  type RestoreFailure = { code: string; detail: string; signedOut: boolean };

  type Props = {
    open?: boolean;
    signedIn?: boolean;
    /** 目前有沒有資料庫。找不到資料庫時沒有「目前的資料」可以先備份 */
    hasCurrent?: boolean;
    /** 已經指定的備份檔（從檔案總管或 Finder 開啟備份時），一開啟就先查看內容 */
    file?: string;
  };

  let {
    open = $bindable(false),
    signedIn = true,
    hasCurrent = true,
    file: given = ''
  }: Props = $props();

  const FILE_ERRORS = [
    'BACKUP_NOT_FOUND',
    'NOT_A_BACKUP',
    'BACKUP_IS_CURRENT',
    'DATABASE_FOLDER_MISSING'
  ];

  let file = $state('');
  let info = $state<BackupInfo | null>(null);
  let checking = $state(false);
  let error = $state('');
  let failure = $state<RestoreFailure | null>(null);
  let busy = $state(false);
  /** 還原完成，但先前的資料沒有放進備份資料夾時，說明放在哪裡 */
  let keptAt = $state('');
  const uid = $props.id();

  // 還原後的說明只出現這一次，看完重新登入之前不處理其他檔案
  $effect(() => (keptAt || failure?.signedOut ? holdScreen() : undefined));

  let readable = $derived(info !== null && info.cases !== null && info.sessions !== null);

  let wasOpen = false;
  $effect(() => {
    if (open && !wasOpen) {
      file = given;
      error = '';
      info = null;
      failure = null;
      busy = checking = false;
      lookup++;
      if (given) void inspect();
    }
    wasOpen = open;
  });

  function fileError(code: string): string {
    return FILE_ERRORS.includes(code)
      ? t(`restoreDialog.error.${code}` as MessageKey)
      : errorText(code);
  }

  // 每次查看都編號，只採用最後一次的結果
  let lookup = 0;
  async function inspect(): Promise<boolean> {
    const path = file.trim();
    const request = ++lookup;
    info = null;
    failure = null;
    error = '';
    if (!path) return false;
    checking = true;
    try {
      const found = await invoke<BackupInfo>('inspect_backup', { path });
      if (request === lookup) info = found;
    } catch (inspectError) {
      if (request === lookup) error = fileError(String(inspectError));
    } finally {
      if (request === lookup) checking = false;
    }
    return request === lookup && info !== null;
  }

  /** 檔案視窗先打開備份所在的資料夾 */
  async function startFolder(): Promise<string | undefined> {
    try {
      const settings = await invoke<BackupSettings>('get_backup_settings');
      const folder = settings.backup_dir ?? (await invoke<string>('get_current_db_dir'));
      const summary = await invoke<BackupSummary>('backup_summary', { backupDir: folder });
      if (summary.count > 0) return backupsFolder(folder);
      return summary.folderExists ? folder : undefined;
    } catch (folderError) {
      console.error('讀取備份資料夾失敗:', folderError);
      return undefined;
    }
  }

  async function browse() {
    try {
      const selected = await openDialog({
        multiple: false,
        directory: false,
        defaultPath: file.trim() || (await startFolder()),
        filters: [{ name: t('restoreDialog.filter'), extensions: ['tndb', 'db'] }]
      });
      if (typeof selected === 'string') {
        file = selected;
        await inspect();
      }
    } catch (browseError) {
      console.error('選擇備份檔失敗:', browseError);
    }
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    if (!file.trim()) {
      error = t('restoreDialog.empty');
      return;
    }
    // 還沒看過內容（例如輸入路徑後直接按 Enter）就先看一次，讓使用者確認後再還原
    if (!info) {
      if (!checking) await inspect();
      return;
    }
    failure = null;
    busy = true;
    try {
      const moved = await withoutClosing(() =>
        invoke<string | null>('restore_database', { backupPath: file.trim() })
      );
      if (moved) {
        keptAt = moved;
        busy = false;
        return;
      }
    } catch (restoreError) {
      console.error('還原失敗:', restoreError);
      failure = isFailure(restoreError)
        ? restoreError
        : { code: 'RESTORE_FAILED', detail: String(restoreError), signedOut: false };
      busy = false;
      return;
    }
    // 連線已經關閉，回到登入畫面
    window.location.reload();
  }

  function isFailure(value: unknown): value is RestoreFailure {
    return typeof value === 'object' && value !== null && 'code' in value;
  }
</script>

<Dialog
  bind:open
  title={busy ? undefined : keptAt ? t('restoreDialog.done') : t('restoreDialog.title')}
  label={t('restoreDialog.progress')}
  dismissible={!busy && !failure?.signedOut && !keptAt}
  closeOnBackdrop={false}
>
  {#if busy}
    <Loader class="centered" label={t('restoreDialog.progress')} />
  {:else if keptAt}
    <p>{t('restoreDialog.done.elsewhere')}</p>
    <p class="cp-mono kept">{keptAt}</p>
  {:else}
    <form id="restore-{uid}" class="cp-col form" onsubmit={submit} novalidate>
      {#if given}<p>{t('restoreDialog.opened')}</p>{/if}
      <PathField
        label={t('restoreDialog.file')}
        bind:value={file}
        {error}
        focusOnMount
        onbrowse={browse}
        onchange={inspect}
      />
      {#if checking}
        <Loader inline size="sm" label={t('restoreDialog.checking')} />
      {:else if info}
        <dl class="info">
          <div>
            <dt class="cp-cap">{t('restoreDialog.created')}</dt>
            <dd>{info.createdAt ? formatDateTime(info.createdAt) : ''}</dd>
          </div>
          <div>
            <dt class="cp-cap">{t('restoreDialog.contents')}</dt>
            <dd>
              {#if info.cases !== null && info.sessions !== null}
                {t('restoreDialog.contents.value', {
                  cases: plural('restoreDialog.cases', info.cases),
                  records: plural('restoreDialog.records', info.sessions)
                })}
              {:else if signedIn}
                {t('restoreDialog.contents.unknown')}
              {:else}
                {t('restoreDialog.contents.signedOut')}
              {/if}
            </dd>
          </div>
        </dl>
      {/if}
      <Notice>
        {info?.newLocation
          ? t('restoreDialog.notice.newLocation', { path: info.newLocation })
          : info?.otherDatabase
            ? t('restoreDialog.notice.otherDatabase')
            : hasCurrent
              ? t('restoreDialog.notice')
              : t('restoreDialog.notice.noCurrent')}
      </Notice>
      <span class="cp-cap">
        {info && !readable ? t('restoreDialog.signIn.oldPassword') : t('restoreDialog.signIn')}
      </span>
      {#if failure}
        <Alert tone="danger" title={t('restoreDialog.failed')}>
          <span>{t('restoreDialog.failed.unchanged')}</span>
          <span>
            {fileError(failure.code === 'RESTORE_FAILED' ? failure.detail : failure.code)}
          </span>
        </Alert>
      {/if}
    </form>
  {/if}
  {#snippet actions()}
    {#if keptAt || failure?.signedOut}
      <!-- 換掉原本的表單後，焦點要移到唯一的按鈕上 -->
      <Button
        variant="primary"
        onclick={() => window.location.reload()}
        {@attach (node: HTMLElement) => node.focus()}
      >
        {t('restoreDialog.signInAgain')}
      </Button>
    {:else if !busy}
      <Button onclick={() => (open = false)}>{t('common.cancel')}</Button>
      <Button variant="primary" type="submit" form="restore-{uid}" disabled={checking}>
        {t('restoreDialog.submit')}
      </Button>
    {/if}
  {/snippet}
</Dialog>

<style>
  .form {
    gap: 12px;
  }
  .info {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin: 0;
    padding: 10px 14px;
    border-radius: var(--radius-md);
    background: var(--bg-subtle);
    font-size: 13px;
  }
  .kept {
    word-break: break-all;
  }
  .info div {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .info dd {
    margin: 0;
    text-align: right;
  }
  :global(.tn-loader.centered) {
    align-self: center;
    margin: 4px 0;
  }
</style>
