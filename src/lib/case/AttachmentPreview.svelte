<!--
  附件預覽（畫布 A49）：圖片與 PDF 直接於程式內顯示，內容只放在記憶體。
  100% 是剛好放進視窗的大小；縮小、放大以此為基準，按中間的數字回到 100%。
-->
<script lang="ts">
  import './case.css';
  import { tick } from 'svelte';
  import { t } from '#lib/i18n/index.svelte.ts';
  import { closePdf, openPdf, PdfPasswordError, type PdfDocument } from '#lib/pdf/pdf.ts';
  import PdfPages from '#lib/pdf/PdfPages.svelte';
  import type { Session } from '#lib/types.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import {
    attachmentErrorText,
    imageUrl,
    kindOf,
    ownerLine,
    readAttachment,
    type Attachment
  } from './attachments.ts';
  import SaveAttachmentButton from './SaveAttachmentButton.svelte';

  type Props = {
    item: Attachment;
    caseName: string;
    sessions: Session[];
    onclose: () => void;
    /** 無法預覽時改以外部程式開啟 */
    onexternal: () => void;
  };
  let { item, caseName, sessions, onclose, onexternal }: Props = $props();

  const ZOOMS = [0.5, 0.75, 1, 1.25, 1.5, 2, 3, 4];
  /** 內容與灰色區域邊緣的距離（px） */
  const MARGIN = 24;

  let zoom = $state(1);
  let image = $state<{ url: string; width: number; height: number } | null>(null);
  let pdf = $state.raw<PdfDocument | null>(null);
  let failed = $state('');
  let saveFailed = $state('');
  let area = $state({ width: 0, height: 0 });
  let areaElement = $state<HTMLElement>();
  /** 剛開啟時由程式把焦點放到內容上，這時不畫焦點框 */
  let justOpened = $state(true);

  const loading = $derived(!image && !pdf && !failed);
  /** 可以放內容的大小 */
  const room = $derived({
    width: Math.max(80, area.width - MARGIN * 2),
    height: Math.max(80, area.height - MARGIN * 2)
  });
  const imageWidth = $derived(
    image
      ? image.width * Math.min(1, room.width / image.width, room.height / image.height) * zoom
      : 0
  );

  $effect(() => {
    const target = item;
    let gone = false;
    let url = '';
    let opened: PdfDocument | null = null;
    void (async () => {
      try {
        const bytes = await readAttachment(target);
        if (gone) return;
        if (kindOf(target.fileName) === 'pdf') {
          opened = await openPdf(bytes);
          if (gone) void closePdf(opened);
          else pdf = opened;
          return;
        }
        url = imageUrl(target, bytes);
        const loaded = new Image();
        loaded.src = url;
        await loaded.decode();
        if (!gone) image = { url, width: loaded.naturalWidth, height: loaded.naturalHeight };
      } catch (error) {
        if (!gone) showFailure(error);
      }
    })();
    return () => {
      gone = true;
      if (url) URL.revokeObjectURL(url);
      if (opened) void closePdf(opened);
    };
  });

  // 開啟後焦點放在內容，方向鍵可以直接捲動；對話框的預設會停在「另存檔案」並把它展開
  $effect(() => areaElement?.focus({ preventScroll: true }));

  function showFailure(error: unknown) {
    console.error('預覽附件失敗:', error);
    image = null;
    pdf = null;
    if (error instanceof PdfPasswordError) failed = t('files.preview.password');
    // 後端的錯誤是代碼或文字；其他的是圖片或 PDF 本身讀不出來
    else if (typeof error === 'string') failed = attachmentErrorText(error);
    else failed = t('files.preview.unreadable');
  }

  /** 改變大小，原本在畫面中央的內容留在中央；PDF 是往下讀的，上下以畫面頂端為準 */
  async function zoomTo(value: number) {
    const view = areaElement;
    if (!view || value === zoom) return;
    const down = pdf ? 0 : 0.5;
    const x = (view.scrollLeft + view.clientWidth / 2) / view.scrollWidth;
    const y = (view.scrollTop + view.clientHeight * down) / view.scrollHeight;
    zoom = value;
    await tick();
    view.scrollLeft = x * view.scrollWidth - view.clientWidth / 2;
    view.scrollTop = y * view.scrollHeight - view.clientHeight * down;
  }

  function step(direction: 1 | -1) {
    const next = ZOOMS.indexOf(zoom) + direction;
    void zoomTo(ZOOMS[Math.min(ZOOMS.length - 1, Math.max(0, next))]);
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    if (event.key === '+' || event.key === '=') step(1);
    else if (event.key === '-') step(-1);
    else if (event.key === '0') void zoomTo(1);
    else return;
    event.preventDefault();
  }
</script>

<svelte:window {onkeydown} />

<Dialog open bare width={840} label={item.fileName} {onclose}>
  <div class="cp-col preview">
    <div class="cp-row head">
      <div class="cp-col cp-sp">
        <b class="name" title={item.fileName}>{item.fileName}</b>
        <span class="cp-cap">{ownerLine(caseName, item, sessions)}</span>
      </div>
      <div class="cp-seg zoom" role="group" aria-label={t('files.preview.zoom')}>
        <button
          type="button"
          aria-pressed="false"
          disabled={!image && !pdf}
          onclick={() => step(-1)}
        >
          {t('files.preview.zoomOut')}
        </button>
        <button
          type="button"
          aria-pressed={zoom === 1}
          aria-label={t('files.preview.zoomReset', { percent: Math.round(zoom * 100) })}
          disabled={!image && !pdf}
          onclick={() => void zoomTo(1)}
        >
          {Math.round(zoom * 100)}%
        </button>
        <button
          type="button"
          aria-pressed="false"
          disabled={!image && !pdf}
          onclick={() => step(1)}
        >
          {t('files.preview.zoomIn')}
        </button>
      </div>
      <SaveAttachmentButton {item} onfailed={(text) => (saveFailed = text)} />
      <Button onclick={onclose}>{t('common.close')}</Button>
    </div>
    {#if saveFailed}
      <div class="notice">
        <Alert tone="danger" title={t('files.save.failed')} onclose={() => (saveFailed = '')}>
          {saveFailed}
        </Alert>
      </div>
    {/if}
    <!-- 內容放大後以方向鍵捲動，所以灰色區域本身可以取得焦點 -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div
      class="area"
      class:center={!image && !pdf}
      class:quiet={justOpened}
      data-scroller
      role="region"
      aria-label={t('files.preview.content')}
      tabindex="0"
      onblur={() => (justOpened = false)}
      bind:this={areaElement}
      bind:clientWidth={area.width}
      bind:clientHeight={area.height}
    >
      {#if loading}
        <Loader label={t('files.preview.loading')} />
      {:else if failed}
        <Alert title={t('files.preview.failed')}>
          {failed}
          {#snippet actions()}
            <Button onclick={onexternal}>{t('files.preview.external')}</Button>
          {/snippet}
        </Alert>
      {:else if image}
        <img src={image.url} alt={item.fileName} style:width="{imageWidth}px" />
      {:else if pdf}
        <PdfPages document={pdf} width={room.width * zoom} onfailed={showFailure} />
      {/if}
    </div>
    <div class="cp-cap foot">{t('files.preview.note')}</div>
  </div>
</Dialog>

<style>
  /* 畫布是 960x720 的視窗放 840x620；較高的視窗跟著加高，上下仍各留 50 */
  .preview {
    height: calc(100vh - 100px);
    min-height: 320px;
  }
  .head {
    flex: none;
    padding: 12px 16px 12px 20px;
    border-bottom: 1px solid var(--line);
  }
  .name {
    overflow: hidden;
    font-size: 15px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .zoom {
    align-self: center;
    flex: none;
    flex-wrap: nowrap;
  }
  .zoom button:disabled {
    cursor: default;
    opacity: 0.45;
  }
  .notice {
    flex: none;
    padding: 12px 20px;
    border-bottom: 1px solid var(--line);
  }
  .area {
    display: flex;
    flex: 1;
    min-height: 0;
    overflow: auto;
    /* 先留好捲軸的位置，捲軸出現時 PDF 不必重畫 */
    scrollbar-gutter: stable;
    padding: 24px;
    background: var(--bg-subtle);
    box-sizing: border-box;
  }
  .area:focus-visible {
    outline: 2px solid var(--brand);
    outline-offset: -2px;
  }
  .area.quiet {
    outline: none;
  }
  .center {
    align-items: center;
    justify-content: center;
  }
  /* 比灰色區域小時置中，放大到超出時從左上角開始捲動 */
  img {
    display: block;
    flex: none;
    /* Tailwind 的預設會把圖片限制在容器寬度內，放大就沒有作用 */
    max-width: none;
    height: auto;
    margin: auto;
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
    background: var(--surface);
    box-sizing: border-box;
  }
  .foot {
    flex: none;
    padding: 8px 20px;
    border-top: 1px solid var(--line);
  }
</style>
