<!--
  個案頁的附件分頁（畫布 A12）：上面是加入附件的區域（拖曳、貼上、選擇檔案），下面是清單。
  附件不限數量，可以標示屬於個案資料或哪一次紀錄。開啟與預覽由 CasePage 的 AttachmentViewer 負責。
-->
<script lang="ts">
  import './case.css';
  import { invoke } from '@tauri-apps/api/core';
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import { open as pickFiles } from '@tauri-apps/plugin-dialog';
  import { onMount, untrack } from 'svelte';

  import { errorText } from '#lib/errors.ts';
  import { plural, t } from '#lib/i18n/index.svelte.ts';
  import { shortcutText } from '#lib/shortcuts.ts';
  import type { Session } from '#lib/types.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import DeleteButton from '#lib/ui/DeleteButton.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import { contextMenu, type MenuContent } from '#lib/ui/menu.svelte.ts';
  import { showToast } from '#lib/ui/toast.svelte.ts';
  import {
    attachmentErrorText,
    detailLine,
    findByReference,
    fromPath,
    ownerLabel,
    sessionOption,
    UPLOAD_EXTENSIONS,
    type Attachment,
    type NewFile
  } from './attachments.ts';
  import AttachmentThumbnail from './AttachmentThumbnail.svelte';
  import DeleteAttachmentDialog from './DeleteAttachmentDialog.svelte';
  import { listenForPaste } from './pasteFiles.ts';
  import { saveAttachment } from './saveAttachment.ts';
  import SaveAttachmentButton from './SaveAttachmentButton.svelte';
  import { uploadsOf } from './uploads.svelte.ts';

  type Props = {
    caseId: number;
    caseName: string;
    items: Attachment[];
    /** 由新到舊 */
    sessions: Session[];
    /** 個案的家庭圖欄位存的參照 */
    genogram: string | null;
    onopen: (item: Attachment) => void;
    onexternal: (item: Attachment) => void;
    /** 刪除附件或變更所屬的紀錄後，請外層重新讀取；加入檔案後由 uploads 通知 */
    onchanged: () => Promise<void> | void;
  };
  let { caseId, caseName, items, sessions, genogram, onopen, onexternal, onchanged }: Props =
    $props();

  // 分頁建立時就記下是哪一位個案：外層的 caseId 會跟著網址變，
  // 選擇檔案的視窗開著、或加入途中切換個案時，檔案仍要存到原本的個案
  const [ownCase, ownName] = untrack(() => [caseId, caseName] as const);
  const uploads = uploadsOf(ownCase);
  const progress = $derived(uploads.progress);
  const rejected = $derived(uploads.rejected);
  const add = (files: NewFile[]) => uploads.add(files, ownName);
  onMount(() => uploads.show());

  let hovering = $state(false);
  let failed = $state<{ title: string; reason: string } | null>(null);
  let deleting = $state.raw<Attachment | null>(null);

  const genogramItem = $derived(genogram ? findByReference(items, genogram) : null);

  async function choose() {
    try {
      const picked = await pickFiles({
        multiple: true,
        filters: [{ name: t('files.pickerFilter'), extensions: UPLOAD_EXTENSIONS }]
      });
      if (picked) void add([picked].flat().map(fromPath));
    } catch (error) {
      console.error('選擇檔案失敗:', error);
      failed = { title: t('files.pickFailed'), reason: errorText(error) };
    }
  }

  /** 開著對話框時，拖曳與貼上都不處理 */
  const blocked = () => document.querySelector('dialog[open]') !== null;

  onMount(() =>
    listenForPaste({
      accepts: (target) => !blocked() && !target?.closest('input, textarea, [contenteditable]'),
      onfiles: (files, event) => {
        event.preventDefault();
        void add(files);
      }
    })
  );

  // Windows 的 Tauri 會攔下網頁內建的拖放，改用 Tauri 自己的事件，三個平台都拿得到檔案路徑。
  // 附件分頁開著時，拖到視窗任何地方都可以放開。
  onMount(() => {
    let stop: (() => void) | undefined;
    let gone = false;
    void (async () => {
      try {
        const unlisten = await getCurrentWebview().onDragDropEvent(({ payload }) => {
          if (payload.type === 'enter') hovering = !blocked() && payload.paths.length > 0;
          else if (payload.type === 'leave') hovering = false;
          else if (payload.type === 'drop') {
            hovering = false;
            if (!blocked()) void add(payload.paths.map(fromPath));
          }
        });
        if (gone) unlisten();
        else stop = unlisten;
      } catch (error) {
        console.error('無法接收拖曳的檔案:', error);
      }
    })();
    return () => {
      gone = true;
      stop?.();
    };
  });

  async function assign(item: Attachment, value: string) {
    failed = null;
    try {
      await invoke('set_attachment_session', {
        id: item.id,
        sessionId: value === '' ? null : Number(value)
      });
    } catch (error) {
      console.error('變更附件所屬的紀錄失敗:', error);
      failed = { title: t('files.owner.failed'), reason: attachmentErrorText(error) };
    }
    await onchanged();
  }

  /** 右鍵選單（畫布 A109）。檔案已不在時（size 是 null）只能刪除 */
  function fileMenu(item: Attachment): MenuContent {
    const missing = item.size === null;
    return {
      heading: item.fileName,
      items: [
        { label: t('files.menu.open'), disabled: missing, run: () => onopen(item) },
        { label: t('files.menu.external'), disabled: missing, run: () => onexternal(item) },
        {
          label: t('files.menu.save'),
          disabled: missing,
          run: async () => {
            const reason = await saveAttachment(item);
            failed = reason ? { title: t('files.save.failed'), reason } : null;
          }
        },
        'separator',
        { label: t('files.menu.delete'), danger: true, run: () => (deleting = item) }
      ]
    };
  }
</script>

<div class="cp-col drop" class:hovering>
  {#if progress}
    <Loader
      label={progress.total > 1
        ? t('files.adding.many', {
            current: Math.min(progress.done + 1, progress.total),
            total: progress.total
          })
        : t('files.adding')}
    />
  {:else}
    <span class="up">
      <svg class="cp-i" viewBox="0 0 24 24" aria-hidden="true">
        <path d="M12 16V5M7.5 9.5 12 5l4.5 4.5M5 19.5h14" />
      </svg>
    </span>
    <b>{t('files.drop', { keys: shortcutText('paste') })}</b>
    <span class="cp-cap">{t('files.drop.hint')}</span>
    <Button class="choose" onclick={() => void choose()}>{t('files.choose')}</Button>
  {/if}
</div>

{#if rejected.length > 0}
  <Alert
    tone="danger"
    title={plural('files.rejected', rejected.length)}
    onclose={() => (uploads.rejected = [])}
  >
    <ul class="reasons">
      {#each rejected as entry, index (index)}
        <li>{t('files.rejected.item', entry)}</li>
      {/each}
    </ul>
  </Alert>
{/if}
{#if failed}
  <Alert tone="danger" title={failed.title} onclose={() => (failed = null)}>{failed.reason}</Alert>
{/if}

{#if items.length > 0}
  <section class="cp-pane cp-col">
    <div class="cp-row list-head">
      <h2 class="cp-lbl">
        {t('case.tab.count', { label: t('case.tab.files'), count: items.length })}
      </h2>
      <span class="cp-sp"></span>
      <span class="cp-cap">{t('files.order')}</span>
    </div>
    {#each items as item (item.reference)}
      <!-- 選單裡的功能在這一列都另有按鈕 -->
      <div class="cp-row file" role="group" oncontextmenu={contextMenu(() => fileMenu(item))}>
        <button
          type="button"
          class="cp-row cp-sp opener"
          disabled={item.size === null}
          onclick={() => onopen(item)}
        >
          <AttachmentThumbnail {item} />
          <span class="cp-col cp-sp">
            <b>{item.fileName}</b>
            <span class="cp-cap">{detailLine(item)}</span>
          </span>
        </button>
        {#if item.id !== null && sessions.length > 0}
          <!-- 外觀是標籤，上面疊著看不見的下拉選單：標籤只顯示標題，選單另外列出日期 -->
          <span class="tn-tag owner">
            {ownerLabel(item, sessions)}
            <svg class="cp-i arrow" viewBox="0 0 24 24" aria-hidden="true">
              <path d="M7 10l5 5 5-5" />
            </svg>
            <select
              aria-label={t('files.owner.label', { name: item.fileName })}
              value={item.sessionId === null ? '' : String(item.sessionId)}
              onchange={(event) => void assign(item, event.currentTarget.value)}
            >
              <option value="">{t('files.owner.case')}</option>
              {#each sessions as session (session.id)}
                <option value={String(session.id)}>{sessionOption(session)}</option>
              {/each}
            </select>
          </span>
        {:else}
          <span class="tn-tag">{ownerLabel(item, sessions)}</span>
        {/if}
        <SaveAttachmentButton
          {item}
          onfailed={(text) =>
            (failed = text ? { title: t('files.save.failed'), reason: text } : null)}
        />
        <DeleteButton
          label={t('files.delete.label', { name: item.fileName })}
          onclick={() => (deleting = item)}
        />
      </div>
    {/each}
  </section>
{/if}

<DeleteAttachmentDialog
  bind:item={deleting}
  caseId={ownCase}
  {caseName}
  {sessions}
  genogram={deleting !== null && deleting === genogramItem}
  ondeleted={() => {
    showToast(t('files.deleted'));
    void onchanged();
  }}
/>

<style>
  .drop {
    align-items: center;
    gap: 6px;
    padding: 28px;
    border: 1.5px dashed var(--line-strong);
    border-radius: var(--radius-lg);
    background: var(--surface);
    text-align: center;
  }
  .hovering {
    border-color: var(--brand);
    background: var(--brand-soft);
  }
  .up {
    color: var(--ink-muted);
  }
  .drop b,
  .file b {
    font-size: 14px;
  }
  .drop :global(.choose) {
    margin-top: 6px;
  }
  .reasons {
    margin: 0;
    padding: 0;
    list-style: none;
    overflow-wrap: anywhere;
  }
  .list-head,
  .file {
    padding: 12px 16px;
  }
  .file {
    border-top: 1px solid var(--line);
  }
  .opener {
    padding: 0;
    border: 0;
    border-radius: var(--radius-md);
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .opener:disabled {
    cursor: default;
  }
  .opener:not(:disabled):hover b {
    color: var(--brand-strong);
    text-decoration: underline;
  }
  .opener:focus-visible {
    outline: 2px solid var(--brand);
    outline-offset: 2px;
  }
  .opener b {
    overflow-wrap: anywhere;
  }
  .owner {
    position: relative;
    max-width: 200px;
  }
  .owner select {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    opacity: 0;
    cursor: pointer;
  }
  .owner:hover {
    background: var(--surface-hover);
  }
  .owner:has(select:focus-visible) {
    outline: 2px solid var(--brand);
    outline-offset: 2px;
  }
  .arrow {
    width: 14px;
    height: 14px;
  }
</style>
