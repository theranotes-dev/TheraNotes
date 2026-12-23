<!--
  對話框（設計系統 tn-dialog），用瀏覽器內建的 <dialog>：開啟時背景無法操作，按 Esc 關閉，焦點留在對話框內。
  - 刪除這類無法復原的確認用 role="alertdialog"，點背景不會關閉，必須按按鈕。
  - actions 放按鈕列，取消在左、主要動作在右（設計系統的順序）。
  用法：
    <Dialog bind:open title="刪除「第 4 次晤談」的紀錄？" role="alertdialog">
      <p>刪除後無法復原。</p>
      {#snippet actions()}
        <Button onclick={() => (open = false)}>取消</Button>
        <Button variant="danger" onclick={remove}>刪除紀錄</Button>
      {/snippet}
    </Dialog>
-->
<script lang="ts">
  import { onDestroy, type Snippet } from 'svelte';

  type Props = {
    open?: boolean;
    title?: string;
    /** 沒有標題時（例如進行中的畫面）給螢幕閱讀器的名稱 */
    label?: string;
    role?: 'dialog' | 'alertdialog';
    /** 寬度（px），畫布的對話框多為 440 */
    width?: number;
    /** 不要對話框的內距與標題，內容自己安排版面（例如附件預覽）；名稱用 label 給 */
    bare?: boolean;
    /** 靠上而不置中：內容高度會隨輸入改變時（搜尋），視窗才不會上下跳動 */
    top?: boolean;
    /** 點對話框外的背景是否關閉；alertdialog 預設不關閉 */
    closeOnBackdrop?: boolean;
    /** false 時按 Esc 或點背景都不會關閉（進行中、或必須先完成的步驟） */
    dismissible?: boolean;
    onclose?: () => void;
    children?: Snippet;
    actions?: Snippet;
  };

  let {
    open = $bindable(false),
    title,
    label,
    role = 'dialog',
    width = 440,
    bare = false,
    top = false,
    closeOnBackdrop,
    dismissible = true,
    onclose,
    children,
    actions
  }: Props = $props();

  let dialog = $state<HTMLDialogElement>();
  const uid = $props.id();
  const titleId = `dialog-title-${uid}`;

  let backdropCloses = $derived(dismissible && (closeOnBackdrop ?? role === 'dialog'));

  // 開啟前的焦點。一般由瀏覽器在關閉時還原；外層直接移除開著的對話框（{#if} 變成 false）時
  // 瀏覽器不會還原，要自己放回去，用鍵盤操作的人才不必從頭開始
  let opener: Element | null = null;
  onDestroy(() => {
    if (open && opener instanceof HTMLElement && opener.isConnected) {
      opener.focus({ preventScroll: true });
    }
  });

  $effect(() => {
    if (!dialog) return;
    if (open && !dialog.open) {
      opener = document.activeElement;
      // 舊的 WebView 或測試環境沒有 showModal 時，至少把對話框顯示出來
      if (typeof dialog.showModal === 'function') dialog.showModal();
      else dialog.setAttribute('open', '');
      // 焦點會落在第一個可以操作的項目；它在最下面時（只有「關閉」），視窗會捲到底而看不到標題。
      // 瀏覽器到畫面更新時才捲動，所以下一個畫面再捲回來
      const opened = dialog;
      requestAnimationFrame(() => (opened.scrollTop = 0));
    } else if (!open && dialog.open) {
      if (typeof dialog.close === 'function') dialog.close();
      else dialog.removeAttribute('open');
    }
  });

  // 使用者關閉對話框（按 Esc 或點背景）時通知外層；外層自己把 open 改成 false 時不通知
  function requestClose() {
    if (!open) return;
    open = false;
    onclose?.();
  }

  // 按 Esc 時瀏覽器會自己關掉 <dialog> 並觸發 close 事件，這裡把狀態同步回來
  function handleClose() {
    // close 事件晚一步才到。外層關閉後立刻又開啟時，這是上一次關閉的事件，不可把新開的關掉
    if (dialog?.open) return;
    if (!dismissible && open) {
      // 不能關閉的對話框被瀏覽器關掉時（例如連按兩次 Esc），重新開啟
      if (dialog && typeof dialog.showModal === 'function') dialog.showModal();
      return;
    }
    requestClose();
  }
  // 用注音這類輸入法組字時按 Esc 是取消組字，不是關閉對話框。Mac 的 WebKit 兩件事都會做，要擋下後者。
  // 有些輸入法先結束組字才送出按鍵，所以剛結束的那一下也算。
  // 在整個視窗上聽：焦點不在對話框裡時按的 Esc 也要重新判斷，否則會一直關不掉
  let composedAt = -Infinity;
  let escapeIsForInput = false;
  function handleKeydown(event: KeyboardEvent) {
    escapeIsForInput =
      event.key === 'Escape' &&
      (event.isComposing || event.keyCode === 229 || event.timeStamp - composedAt < 50);
  }
  function handleCancel(event: Event) {
    if (!dismissible || escapeIsForInput) event.preventDefault();
  }

  function handleClick(event: MouseEvent) {
    // 點到 <dialog> 本身（而不是裡面的內容）就是點到背景
    if (backdropCloses && event.target === dialog) requestClose();
  }
</script>

<svelte:window
  onkeydowncapture={handleKeydown}
  oncompositionend={(event) => (composedAt = event.timeStamp)}
/>

<dialog
  bind:this={dialog}
  class={bare ? 'bare' : 'tn-dialog'}
  class:top
  {role}
  aria-labelledby={title ? titleId : undefined}
  aria-label={title ? undefined : label}
  aria-modal="true"
  style:width="{width}px"
  onclose={handleClose}
  oncancel={handleCancel}
  onclick={handleClick}
>
  {#if title}<h3 id={titleId}>{title}</h3>{/if}
  {#if bare}
    {@render children?.()}
  {:else}
    <div class="body">{@render children?.()}</div>
  {/if}
  {#if actions}
    <div class="tn-dialog-actions">{@render actions()}</div>
  {/if}
</dialog>

<style>
  dialog {
    border: 0;
    color: var(--ink);
    max-width: calc(100vw - 32px);
    max-height: calc(100vh - 32px);
    overflow: auto;
    box-sizing: border-box;
  }
  .bare {
    padding: 0;
    overflow: hidden;
    border: 1px solid var(--line);
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: var(--shadow-md);
  }
  .top {
    margin-top: 56px;
    border: 0;
    border-radius: var(--radius-xl);
    box-shadow: var(--shadow-lg);
  }
  dialog::backdrop {
    /* 與畫布 A13、A46 的背景相同：品牌墨色 45% */
    background: rgba(46, 39, 35, 0.45);
  }
  h3 {
    margin: 0 0 12px;
    font-weight: 700;
  }
  .body {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .tn-dialog-actions {
    margin-top: 16px;
  }
  /* 進行中沒有按鈕時不留空白 */
  .tn-dialog-actions:empty {
    display: none;
  }
</style>
