<!--
  變更資料庫位置（畫布 A42）：選新的資料夾，預設把目前的資料庫複製過去，完成後重新啟動程式。
  新資料夾已經有資料庫時改用那個資料庫（沿用 1.x 的做法），先在視窗上說明。
-->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { open as openDialog } from '@tauri-apps/plugin-dialog';
  import { relaunch } from '@tauri-apps/plugin-process';
  import { t } from '#lib/i18n/index.svelte.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import '#lib/case/case.css';

  type Props = {
    open?: boolean;
    /** 目前資料庫檔案的完整路徑 */
    currentPath: string;
  };

  let { open = $bindable(false), currentPath }: Props = $props();

  let folder = $state('');
  let copy = $state(true);
  let existing = $state<string | null>(null);
  let error = $state('');
  let failed = $state('');
  let busy = $state(false);
  const uid = $props.id();

  $effect(() => {
    if (!open) return;
    folder = '';
    copy = true;
    existing = null;
    error = '';
    failed = '';
    busy = false;
  });

  /** 去掉結尾的斜線，Windows 與 macOS、Linux 的分隔符號都算 */
  function trimSeparators(path: string): string {
    return path.trim().replace(/[\\/]+$/, '');
  }

  /** 檔案所在的資料夾 */
  function parentOf(path: string): string {
    const index = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'));
    return index > 0 ? path.slice(0, index) : path;
  }

  let currentFolder = $derived(parentOf(currentPath));

  // 每次查詢都編號，只採用最後一次的結果
  let lookup = 0;
  async function checkFolder() {
    const target = trimSeparators(folder);
    const request = ++lookup;
    if (!target) {
      existing = null;
      return;
    }
    try {
      const found = await invoke<string | null>('database_in_folder', { dir: target });
      if (request === lookup) existing = found;
    } catch (lookupError) {
      console.error('查看資料夾失敗:', lookupError);
      if (request === lookup) existing = null;
    }
  }

  async function browse() {
    try {
      const selected = await openDialog({
        directory: true,
        multiple: false,
        defaultPath: currentFolder || undefined
      });
      if (typeof selected === 'string') {
        folder = selected;
        error = '';
        await checkFolder();
      }
    } catch (browseError) {
      console.error('選擇資料夾失敗:', browseError);
    }
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    const target = trimSeparators(folder);
    if (!target) {
      error = t('moveDb.error.empty');
      return;
    }
    if (target === trimSeparators(currentFolder)) {
      error = t('moveDb.error.same');
      return;
    }
    error = '';
    failed = '';
    busy = true;
    try {
      await checkFolder();
      await invoke('set_custom_db_dir', { newDir: target, moveExisting: copy && !existing });
    } catch (moveError) {
      console.error('變更資料庫位置失敗:', moveError);
      failed = String(moveError);
      busy = false;
      return;
    }
    // 連線已經關閉，重新啟動後從登入畫面開始
    try {
      await relaunch();
    } catch (restartError) {
      console.error('重新啟動失敗，改為重新載入畫面:', restartError);
      window.location.reload();
    }
  }
</script>

<Dialog bind:open title={t('moveDb.title')} dismissible={!busy}>
  {#if busy}
    <Loader label={t('moveDb.moving')} />
  {:else}
    <form id="move-db-{uid}" class="cp-col form" onsubmit={submit} novalidate>
      <div class="cp-col current">
        <span class="cp-cap">{t('moveDb.current')}</span>
        <span class="cp-mono path">{currentPath}</span>
      </div>
      <div class={['tn-field', 'field', error && 'tn-field-error']}>
        <label class="label" for="move-db-folder-{uid}">{t('moveDb.folder')}</label>
        <span class="cp-row picker">
          <input
            class="tn-input folder"
            id="move-db-folder-{uid}"
            autocomplete="off"
            spellcheck="false"
            aria-invalid={error ? 'true' : undefined}
            aria-describedby={error ? `move-db-error-${uid}` : undefined}
            bind:value={folder}
            onchange={checkFolder}
          />
          <Button onclick={browse}>{t('moveDb.browse')}</Button>
        </span>
        {#if error}<span class="tn-hint" id="move-db-error-{uid}">{error}</span>{/if}
      </div>
      {#if existing}
        <span class="cp-cap">{t('moveDb.existing')}</span>
      {:else}
        <label class="tn-check copy">
          <input type="checkbox" bind:checked={copy} />
          {t('moveDb.copy')}
        </label>
        {#if copy}<span class="cp-cap">{t('moveDb.copy.help')}</span>{/if}
      {/if}
      <div class="tn-alert note">
        <svg class="icon" viewBox="0 0 24 24" aria-hidden="true">
          <path d="M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18M12 11v5M12 8h.01" />
        </svg>
        <span>{t('moveDb.restart')}</span>
      </div>
      {#if failed}
        <Alert tone="danger" title={t('moveDb.failed')}>{failed}</Alert>
      {/if}
    </form>
  {/if}
  {#snippet actions()}
    <Button onclick={() => (open = false)} disabled={busy}>{t('common.cancel')}</Button>
    <Button variant="primary" type="submit" form="move-db-{uid}" disabled={busy}>
      {t('moveDb.submit')}
    </Button>
  {/snippet}
</Dialog>

<style>
  .form {
    gap: 12px;
  }
  .current {
    gap: 2px;
  }
  .path {
    color: var(--ink);
    word-break: break-all;
  }
  .field {
    width: auto;
  }
  .label {
    font-size: 14px;
    font-weight: 500;
  }
  .picker {
    gap: 8px;
  }
  .folder {
    flex: 1;
    min-width: 0;
    font-family: var(--font-mono);
    font-size: 13px;
  }
  .copy {
    font-size: 14px;
  }
  .note {
    align-items: center;
    font-size: 14px;
  }
  .icon {
    flex: none;
    width: 18px;
    height: 18px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.75;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
