<!--
  個案表單裡存放檔案的欄位（家庭圖）。選取或貼上的檔案先留著，儲存表單時才加入附件。
  移除只是不再當成這個欄位的內容，檔案仍留在附件頁，要刪除在附件頁刪除。
-->
<script lang="ts">
  import './case.css';
  import { open as pickFiles } from '@tauri-apps/plugin-dialog';
  import { onMount } from 'svelte';

  import { errorText } from '#lib/errors.ts';
  import { t } from '#lib/i18n/index.svelte.ts';
  import { shortcutText } from '#lib/shortcuts.ts';
  import { fromPath, isStored, UPLOAD_EXTENSIONS, type NewFile } from './attachments.ts';
  import { fileName } from './caseView.ts';
  import { listenForPaste } from './pasteFiles.ts';

  type Props = {
    id: string;
    label: string;
    /** 目前的參照；空字串表示沒有 */
    value: string;
    /** 等待儲存時加入的檔案 */
    pending: NewFile | null;
  };
  let { id, label, value = $bindable(), pending = $bindable() }: Props = $props();

  // 這次開啟表單後移除過原本的檔案
  let removed = $state<'' | 'stored' | 'legacy'>('');
  let failed = $state('');

  function use(file: NewFile | undefined) {
    if (!file) return;
    failed = '';
    const extension = /\.([^.]+)$/.exec(file.name)?.[1].toLowerCase() ?? '';
    if (UPLOAD_EXTENSIONS.includes(extension)) pending = file;
    else failed = t('files.error.type');
  }

  async function choose() {
    try {
      const picked = await pickFiles({
        multiple: false,
        filters: [{ name: t('files.pickerFilter'), extensions: UPLOAD_EXTENSIONS }]
      });
      if (picked) use(fromPath([picked].flat()[0]));
    } catch (error) {
      console.error('選擇檔案失敗:', error);
      failed = errorText(error);
    }
  }

  // 表單裡只有這一個檔案欄位，所以在表單任何地方貼上檔案都放到這裡；
  // 正在文字欄位輸入、而且剪貼簿裡有文字時，仍照一般的貼上處理
  const inTextField = (target: EventTarget | null) =>
    target instanceof Element && target.closest('input, textarea') !== null;

  onMount(() =>
    listenForPaste({
      accepts: () => document.querySelector('dialog[open]') === null,
      onfiles: ([file], event) => {
        if (inTextField(event.target) && event.clipboardData?.getData('text/plain')) return;
        event.preventDefault();
        use(file);
      }
    })
  );

  function clear() {
    failed = '';
    if (pending) {
      pending = null;
      return;
    }
    removed = isStored(value) ? 'stored' : 'legacy';
    value = '';
  }

  const shown = $derived(pending?.name ?? (value ? fileName(value) : ''));
  const note = $derived(
    failed ||
      (pending
        ? t('files.field.pending')
        : value
          ? ''
          : removed
            ? t(removed === 'stored' ? 'files.field.removed' : 'files.field.removedLegacy')
            : t('files.field.hint', { keys: shortcutText('paste') }))
  );
</script>

<div class="cp-col field" role="group" aria-labelledby="{id}-label">
  <span class="label" id="{id}-label">{label}</span>
  <div class="cp-row">
    {#if shown}
      <span class="cp-row current">
        <svg class="cp-i" viewBox="0 0 24 24" aria-hidden="true">
          <path d="M7 3.5h7l4 4v13H7zM14 3.5v4h4" />
        </svg>
        <span class="name">{shown}</span>
      </span>
      <button type="button" class="tn-btn" {id} onclick={() => void choose()}>
        {t('files.field.replace')}
      </button>
      <button type="button" class="tn-btn" onclick={clear}>{t('files.field.remove')}</button>
    {:else}
      <button type="button" class="tn-btn" {id} onclick={() => void choose()}>
        {t('files.field.choose')}
      </button>
    {/if}
  </div>
  {#if note}
    <span class="cp-cap" class:failed={Boolean(failed)} role={failed ? 'alert' : undefined}>
      {note}
    </span>
  {/if}
</div>

<style>
  .field {
    gap: 6px;
  }
  .label {
    font: var(--text-label);
  }
  .field .cp-row {
    flex-wrap: wrap;
  }
  .current {
    gap: 8px;
    font-size: 14px;
  }
  .current .cp-i {
    color: var(--ink-muted);
  }
  .name {
    overflow-wrap: anywhere;
  }
  .failed {
    color: var(--danger);
  }
</style>
