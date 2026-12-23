<!-- 顯示 showToast() 的操作訊息與 showProblem() 的失敗訊息。整個程式只放一個，在 AppShell 裡。 -->
<script lang="ts">
  import Alert from './Alert.svelte';
  import {
    toasts,
    problems,
    dismissAllToasts,
    dismissProblem,
    runToastAction
  } from './toast.svelte.ts';

  /** raised：右下角有贊助提示的按鈕，或個案表單的「儲存」時，訊息往上移，兩者不重疊 */
  let { raised = false }: { raised?: boolean } = $props();

  let region = $state<HTMLElement>();

  // 點擊畫面其他地方時收起訊息（畫布 A44）
  function handlePointerDown(event: PointerEvent) {
    if (toasts.length === 0) return;
    if (region && event.target instanceof Node && region.contains(event.target)) return;
    dismissAllToasts();
  }
</script>

<svelte:window onpointerdown={handlePointerDown} />

<div class="toaster" class:raised>
  {#each problems as problem (problem.id)}
    <div class="problem">
      <Alert tone="danger" title={problem.title} onclose={() => dismissProblem(problem.key)}>
        {problem.body}
      </Alert>
    </div>
  {/each}
  <div class="toasts" bind:this={region} role="status" aria-live="polite">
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
</div>

<style>
  .toaster {
    position: fixed;
    right: 24px;
    bottom: 24px;
    z-index: 60;
    pointer-events: none;
  }
  .toaster.raised {
    bottom: 88px;
  }
  .toaster,
  .toasts {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 8px;
  }
  .tn-toast,
  .problem {
    pointer-events: auto;
  }
  .problem {
    width: min(420px, calc(100vw - 48px));
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: var(--shadow-md);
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
