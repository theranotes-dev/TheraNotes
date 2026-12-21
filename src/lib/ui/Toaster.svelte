<!-- 顯示 showToast() 的操作訊息。整個程式只放一個，在 AppShell 裡。 -->
<script lang="ts">
  import { toasts, dismissAllToasts, runToastAction } from './toast.svelte.ts';

  let region = $state<HTMLElement>();

  // 點擊畫面其他地方時收起訊息（畫布 A44）
  function handlePointerDown(event: PointerEvent) {
    if (toasts.length === 0) return;
    if (region && event.target instanceof Node && region.contains(event.target)) return;
    dismissAllToasts();
  }
</script>

<svelte:window onpointerdown={handlePointerDown} />

<div class="toaster" bind:this={region} role="status" aria-live="polite">
  {#each toasts as toast (toast.id)}
    <div class="tn-toast tn-toast-in">
      <span class="tn-ok" aria-hidden="true">✓</span>{toast.message}
      {#if toast.action}
        <button
          type="button"
          class="tn-btn tn-btn-ghost action"
          onclick={() => runToastAction(toast)}
        >
          {toast.action.label}
        </button>
      {/if}
    </div>
  {/each}
</div>

<style>
  .toaster {
    position: fixed;
    right: 24px;
    bottom: 24px;
    z-index: 60;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 8px;
    pointer-events: none;
  }
  .tn-toast {
    pointer-events: auto;
  }
  /* 畫布 A44：深色訊息上的文字按鈕沿用訊息的文字色並加底線 */
  .action {
    height: 24px;
    padding: 0 6px;
    color: inherit;
    text-decoration: underline;
  }
  .action:hover {
    color: inherit;
    background: rgba(253, 251, 247, 0.12);
  }
</style>
