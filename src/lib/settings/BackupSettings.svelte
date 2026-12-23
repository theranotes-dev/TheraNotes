<!--
  設定「備份與加密」（畫布 A19）：自動備份、備份與還原、資料庫密碼、舊版附件資料夾。
  改了就存，沒有「儲存」按鈕。「匯出為 .db」不在畫布上，沿用原有的功能。
-->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog';
  import { onMount } from 'svelte';
  import { errorText } from '#lib/errors.ts';
  import { formatBytes } from '#lib/i18n/format.ts';
  import { plural, t, type MessageKey } from '#lib/i18n/index.svelte.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import { showToast } from '#lib/ui/toast.svelte.ts';
  import '#lib/case/case.css';
  import { withoutClosing } from '#lib/shell/closeGuard.ts';
  import {
    BACKUP_FINISHED,
    BACKUP_FREQUENCIES,
    backupWhen,
    FOLDER_MISSING,
    KEEP_COUNT_RANGE,
    lastBackupAt,
    type BackupSettings,
    type BackupSummary
  } from './backup.ts';
  import BackupDialog from './BackupDialog.svelte';
  import BackupStatus from './BackupStatus.svelte';
  import LegacyCleanupDialog from './LegacyCleanupDialog.svelte';
  import PasswordSection from './PasswordSection.svelte';
  import RestoreDialog from './RestoreDialog.svelte';
  import SettingRow from './SettingRow.svelte';
  import SettingsPane from './SettingsPane.svelte';

  const uid = $props.id();

  let settings = $state.raw<BackupSettings | null>(null);
  /** 最後一次確定存好的設定，存不了時回到這裡 */
  let stored: BackupSettings | null = null;
  let failed = $state('');
  let loadFailed = $state('');

  let folder = $derived(settings ? settings.backup_dir || settings.default_folder : '');
  let usage = $state<BackupSummary | null>(null);

  // 份數先存使用者打的字，離開欄位或按 Enter 時才檢查並儲存
  let keepText = $state('');
  let keepCount = $derived.by(() => {
    const value = /^\d+$/.test(keepText.trim()) ? Number(keepText.trim()) : NaN;
    return value >= KEEP_COUNT_RANGE.min && value <= KEEP_COUNT_RANGE.max ? value : null;
  });

  let last = $derived(settings ? lastBackupAt(settings) : null);
  let failure = $derived(settings?.enabled ? settings.last_failure : null);

  let backingUp = $state(false);
  let restoring = $state(false);
  let clearing = $state(false);
  let exporting = $state(false);
  let exportFailed = $state('');
  type LegacyFolder = {
    path: string;
    count: number;
    /** 檔案還在，但沒有移入資料庫的附件數 */
    notMoved: number;
    syncDeletion: boolean;
  };
  let legacy = $state<LegacyFolder | null>(null);

  onMount(() => {
    void load();
    void loadLegacy();
    const update = () => void refresh();
    window.addEventListener(BACKUP_FINISHED, update);
    return () => window.removeEventListener(BACKUP_FINISHED, update);
  });

  async function load() {
    try {
      const loaded = await invoke<BackupSettings>('get_backup_settings');
      settings = stored = loaded;
      keepText = String(loaded.keep_count);
    } catch (error) {
      console.error('讀取備份設定失敗:', error);
      loadFailed = errorText(error);
      return;
    }
    await loadUsage();
  }

  // 每次查詢都編號，只採用最後一次的結果
  let lookup = 0;
  async function loadUsage() {
    const request = ++lookup;
    try {
      const found = await invoke<BackupSummary>('backup_summary', {
        backupDir: settings?.backup_dir ?? null
      });
      if (request === lookup) usage = found;
    } catch (error) {
      console.error('讀取備份資料夾失敗:', error);
      if (request === lookup) usage = null;
    }
  }

  async function loadLegacy() {
    try {
      legacy = await invoke<LegacyFolder>('legacy_attachment_folder');
    } catch (error) {
      console.error('讀取舊版附件資料夾失敗:', error);
    }
  }

  async function toggleSync(input: HTMLInputElement) {
    const enabled = input.checked;
    failed = '';
    try {
      await invoke('set_legacy_sync_deletion', { enabled });
      if (legacy) legacy.syncDeletion = enabled;
    } catch (error) {
      console.error('儲存舊版附件設定失敗:', error);
      failed = errorText(error);
      input.checked = legacy?.syncDeletion ?? false;
    }
  }

  // 連續調整時依序存入，最後的結果才會是畫面上的樣子
  let queue: Promise<unknown> = Promise.resolve();

  /** 先照新的設定顯示再存入；存不了就回到最後一次存好的設定 */
  function save(changes: Partial<BackupSettings>): Promise<boolean> {
    if (!settings) return Promise.resolve(false);
    const next = { ...settings, ...changes };
    settings = next;
    failed = '';
    const result = queue.then(async () => {
      try {
        const saved = await invoke<BackupSettings>('save_backup_settings', {
          settings: {
            enabled: next.enabled,
            backup_dir: next.backup_dir,
            frequency: next.frequency,
            keep_count: next.keep_count
          }
        });
        stored = saved;
        if (settings === next) settings = saved;
        return true;
      } catch (error) {
        console.error('儲存備份設定失敗:', error);
        failed = errorText(error);
        // 後面還有新的變更時不動畫面，由後面那次決定
        if (settings === next) {
          settings = stored;
          keepText = String(stored?.keep_count ?? '');
        }
        return false;
      }
    });
    queue = result;
    return result;
  }

  async function toggle(input: HTMLInputElement) {
    await save({ enabled: input.checked });
    if (settings) input.checked = settings.enabled;
  }

  async function chooseFolder() {
    try {
      const selected = await openDialog({
        directory: true,
        multiple: false,
        defaultPath: settings?.backup_dir || undefined
      });
      if (typeof selected !== 'string' || selected === folder) return;
      await useFolder(selected);
    } catch (error) {
      console.error('選擇備份資料夾失敗:', error);
    }
  }

  /** 換備份資料夾，null 是預設的位置 */
  async function useFolder(selected: string | null) {
    await save({ backup_dir: selected === settings?.default_folder ? null : selected });
    await loadUsage();
  }

  function commitKeepCount() {
    if (keepCount !== null && keepCount !== settings?.keep_count) {
      void save({ keep_count: keepCount });
    }
  }

  /** 備份完成後更新時間與份數，設定頁上還沒存的內容不受影響 */
  async function refresh() {
    await queue;
    if (!settings) return;
    try {
      settings = stored = await invoke<BackupSettings>('get_backup_settings');
    } catch (error) {
      console.error('讀取備份設定失敗:', error);
    }
    await loadUsage();
  }

  async function exportDatabase() {
    exportFailed = '';
    try {
      const destination = await saveDialog({
        defaultPath: 'TheraNotes_export.db',
        filters: [{ name: t('restoreDialog.filter'), extensions: ['db'] }]
      });
      if (!destination) return;
      exporting = true;
      await withoutClosing(() =>
        invoke<string>('export_database_as_db', { destPath: destination })
      );
      showToast(t('settings.backup.export.done'));
    } catch (error) {
      console.error('匯出失敗:', error);
      exportFailed = errorText(error);
    } finally {
      exporting = false;
    }
  }
</script>

<div class="cp-col set-page">
  {#if failed}
    <Alert tone="danger" title={t('settings.failed')} onclose={() => (failed = '')}>
      {failed}
    </Alert>
  {/if}

  {#if loadFailed}
    <Alert tone="danger" title={t('settings.form.loadFailed')}>{loadFailed}</Alert>
  {:else if settings}
    <SettingsPane title={t('settings.backup.auto')}>
      <label class="tn-check tn-switch set-row switch">
        <span>{t('settings.backup.enabled')}</span>
        <input
          type="checkbox"
          checked={settings.enabled}
          onchange={(event) => toggle(event.currentTarget)}
        />
      </label>
      {#if settings.enabled}
        <SettingRow label={t('settings.backup.frequency')} labelId="frequency-{uid}">
          <div class="cp-seg" role="group" aria-labelledby="frequency-{uid}">
            {#each BACKUP_FREQUENCIES as option (option)}
              <button
                type="button"
                aria-pressed={settings.frequency === option}
                onclick={() => save({ frequency: option })}
              >
                {t(`settings.backup.frequency.${option}` as MessageKey)}
              </button>
            {/each}
          </div>
        </SettingRow>
        <div class="cp-col set-row folder">
          <span class="name" id="folder-{uid}">{t('settings.backup.folder')}</span>
          <div class="cp-row">
            <span class="cp-mono path">{folder}</span>
            {#if settings.backup_dir}
              <Button variant="ghost" onclick={() => useFolder(null)}>
                {t('settings.backup.folder.reset')}
              </Button>
            {/if}
            <Button onclick={chooseFolder} aria-describedby="folder-{uid}">
              {t('common.browse')}
            </Button>
          </div>
          <span class="cp-cap">
            {usage && !usage.folderExists
              ? t('settings.backup.folder.missing')
              : settings.backup_dir
                ? t('settings.backup.folder.help')
                : t('settings.backup.folder.default')}
          </span>
        </div>
        <SettingRow
          label={t('settings.backup.keep')}
          hint={keepCount === null
            ? t('scheduleSettings.range', KEEP_COUNT_RANGE)
            : t('settings.backup.keep.help')}
          labelFor="keep-count-{uid}"
        >
          <input
            class="tn-input number"
            id="keep-count-{uid}"
            inputmode="numeric"
            autocomplete="off"
            aria-invalid={keepCount === null ? 'true' : undefined}
            bind:value={keepText}
            onchange={commitKeepCount}
          />
          <span class="unit">{t('settings.unit.copies')}</span>
        </SettingRow>
      {/if}
    </SettingsPane>

    <SettingsPane title={t('settings.backup.title')}>
      {#if failure}
        <Alert title={t('settings.backup.failure', { when: backupWhen(new Date(failure.at)) })}>
          {#if failure.detail === FOLDER_MISSING}
            <span>{t('settings.backup.folder.missing')}</span>
          {:else}
            <span>{t('settings.backup.failure.help')}</span>
            <span class="cp-cap">{errorText(failure.detail)}</span>
          {/if}
        </Alert>
      {/if}
      <div class="cp-row wrap set-row">
        <div class="cp-col text">
          <span class="line"><BackupStatus {last} stale={failure !== null} /></span>
          {#if usage?.folderExists}
            <span class="cp-cap">
              {usage.count === 0
                ? t('settings.backup.usage.empty')
                : plural('settings.backup.usage', usage.count, {
                    size: formatBytes(usage.totalBytes)
                  })}
            </span>
          {/if}
          {#if usage?.earlier}
            <span class="cp-cap earlier">
              {plural('settings.backup.earlier', usage.earlier.count, {
                path: usage.earlier.folder
              })}
            </span>
          {/if}
        </div>
        <Button onclick={() => (restoring = true)}>{t('settings.backup.restore')}</Button>
        <Button variant="primary" onclick={() => (backingUp = true)}>
          {t('settings.backup.now')}
        </Button>
      </div>
      <div class="cp-row wrap set-row">
        <div class="cp-col text">
          <span class="line">{t('settings.backup.export')}</span>
          <span class="cp-cap">{t('settings.backup.export.help')}</span>
        </div>
        {#if exporting}
          <Loader inline size="sm" label={t('settings.backup.export.progress')} />
        {:else}
          <Button onclick={exportDatabase}>{t('settings.backup.export.button')}</Button>
        {/if}
      </div>
      {#if exportFailed}
        <Alert
          tone="danger"
          title={t('settings.backup.export.failed')}
          onclose={() => (exportFailed = '')}
        >
          {exportFailed}
        </Alert>
      {/if}
    </SettingsPane>
  {/if}

  <PasswordSection />

  {#if legacy && legacy.count > 0}
    <SettingsPane title={t('settings.backup.legacy')}>
      <div class="cp-row wrap set-row">
        <div class="cp-col text">
          <span class="cp-mono path">{legacy.path}</span>
          <!-- 還有檔案沒移入時，資料夾裡的那幾個檔案仍是唯一的一份，不說整個資料夾都不再需要 -->
          <span class="cp-cap">
            {legacy.notMoved > 0
              ? plural('legacyCleanup.notMoved', legacy.notMoved)
              : plural('settings.backup.legacy.help', legacy.count)}
          </span>
        </div>
        <Button onclick={() => (clearing = true)}>{t('settings.backup.legacy.clear')}</Button>
      </div>
      <label class="tn-check tn-switch set-row switch">
        <span class="cp-col">
          <span>{t('settings.backup.legacy.sync')}</span>
          <span class="cp-cap" id="sync-{uid}">{t('settings.backup.legacy.sync.help')}</span>
        </span>
        <input
          type="checkbox"
          checked={legacy.syncDeletion}
          aria-label={t('settings.backup.legacy.sync')}
          aria-describedby="sync-{uid}"
          onchange={(event) => void toggleSync(event.currentTarget)}
        />
      </label>
    </SettingsPane>
  {/if}
</div>

<BackupDialog
  bind:open={backingUp}
  {folder}
  defaultFolder={settings?.default_folder ?? ''}
  {last}
  ondone={refresh}
/>
<RestoreDialog bind:open={restoring} />
{#if legacy}
  <LegacyCleanupDialog
    bind:open={clearing}
    path={legacy.path}
    count={legacy.count}
    failed={legacy.notMoved}
    ondone={loadLegacy}
  />
{/if}

<style>
  .set-page {
    gap: 16px;
  }
  .set-page :global(.tn-alert) {
    max-width: none;
  }
  .switch {
    justify-content: space-between;
  }
  .folder {
    gap: 6px;
  }
  .name {
    font-size: 14px;
    font-weight: 500;
  }
  .path {
    flex: 1;
    min-width: 0;
    color: var(--ink);
    word-break: break-all;
  }
  .earlier {
    word-break: break-word;
  }
  .number {
    width: 64px;
    height: 32px;
    text-align: center;
    font-family: var(--font-mono);
  }
  .wrap {
    flex-wrap: wrap;
  }
  .text {
    flex: 1 1 260px;
  }
  .line {
    font-size: 14px;
  }
</style>
