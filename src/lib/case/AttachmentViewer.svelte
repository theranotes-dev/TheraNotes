<!--
  開啟附件：圖片與 PDF 顯示預覽（畫布 A49），其他類型先說明將以外部程式開啟（畫布 A50）。
  把要開啟的附件放進 item 就會顯示，關閉後 item 變回 null。
-->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';

  import { t } from '#lib/i18n/index.svelte.ts';
  import type { Session } from '#lib/types.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import AttachmentPreview from './AttachmentPreview.svelte';
  import { attachmentErrorText, canPreview, kindOf, type Attachment } from './attachments.ts';

  type Props = {
    item: Attachment | null;
    caseName: string;
    sessions: Session[];
    /** 選了「不再提醒」後沒有對話框可以顯示錯誤，交給外層的畫面 */
    onfailed: (text: string) => void;
  };
  let { item = $bindable(), caseName, sessions, onfailed }: Props = $props();

  /** 記在這台電腦：以外部程式開啟前不再提醒 */
  const SKIP_KEY = 'theranotes.attachments.skipOpenNotice';

  // 預覽失敗後選擇以外部程式開啟的那一份
  let forced = $state.raw<Attachment | null>(null);
  let skip = $state(false);
  let busy = $state(false);
  let failed = $state('');

  const external = $derived(item !== null && (!canPreview(item) || forced === item));

  function skipsNotice(): boolean {
    try {
      return localStorage.getItem(SKIP_KEY) === '1';
    } catch {
      return false;
    }
  }

  function close() {
    item = null;
    forced = null;
    skip = false;
    failed = '';
  }

  /** 不預覽，直接以外部程式開啟（右鍵選單） */
  export function openExternal(target: Attachment) {
    forced = target;
    item = target;
  }

  async function openExternally(target: Attachment, silent: boolean) {
    busy = true;
    failed = '';
    try {
      await invoke('open_attachment', { reference: target.reference });
      if (skip) {
        try {
          localStorage.setItem(SKIP_KEY, '1');
        } catch {
          // 記不住時下次再提醒
        }
      }
      close();
    } catch (error) {
      console.error('開啟附件失敗:', error);
      const text = attachmentErrorText(error);
      if (silent) {
        close();
        onfailed(text);
      } else {
        failed = text;
      }
    } finally {
      busy = false;
    }
  }

  // 已選「不再提醒」時直接開啟
  let noticeOpen = $state(false);
  $effect(() => {
    const target = item;
    if (!external || !target) {
      noticeOpen = false;
      return;
    }
    if (skipsNotice()) void openExternally(target, true);
    else noticeOpen = true;
  });
</script>

{#if item && !external}
  <AttachmentPreview
    {item}
    {caseName}
    {sessions}
    onclose={close}
    onexternal={() => (forced = item)}
  />
{/if}

<Dialog
  open={noticeOpen}
  title={item ? t('files.external.title', { name: item.fileName }) : ''}
  dismissible={!busy}
  onclose={close}
>
  {#if item}
    <p>{t(`files.external.reason.${kindOf(item.fileName)}`)}</p>
    <div class="tn-alert info">
      <svg class="icon" viewBox="0 0 24 24" aria-hidden="true">
        <circle cx="12" cy="12" r="9" /><path d="M12 11v5M12 8h.01" />
      </svg>
      <div>{t('files.external.note')}</div>
    </div>
    {#if failed}
      <Alert tone="danger" title={t('case.files.failed')}>{failed}</Alert>
    {/if}
    <label class="tn-check check">
      <input type="checkbox" bind:checked={skip} />{t('files.external.skip')}
    </label>
  {/if}
  {#snippet actions()}
    <Button onclick={close} disabled={busy}>{t('common.cancel')}</Button>
    <Button
      variant="primary"
      disabled={busy}
      onclick={() => item && void openExternally(item, false)}
    >
      {t('files.external.open')}
    </Button>
  {/snippet}
</Dialog>

<style>
  .icon {
    width: 18px;
    height: 18px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.75;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .check {
    align-self: flex-start;
    font-size: 14px;
  }
</style>
