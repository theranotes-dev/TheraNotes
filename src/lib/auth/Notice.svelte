<!-- 面板內的一句提醒（設計系統 tn-alert，沒有標題的用法，畫布 A22、A25、A32、A48）。 -->
<script lang="ts">
  import type { Snippet } from 'svelte';

  let { tone = 'info', children }: { tone?: 'info' | 'warning'; children: Snippet } = $props();
</script>

<div class={['tn-alert', tone === 'warning' && 'tn-alert-warning']}>
  <svg viewBox="0 0 24 24" aria-hidden="true">
    {#if tone === 'warning'}
      <path d="M12 4l9 16H3zM12 10v4M12 17h.01" />
    {:else}
      <circle cx="12" cy="12" r="9" />
      <path d="M12 11v5M12 8h.01" />
    {/if}
  </svg>
  <div>{@render children()}</div>
</div>

<style>
  .tn-alert {
    max-width: none;
  }
  /* 內容可能有很長的檔案路徑 */
  .tn-alert > div {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  svg {
    width: 18px;
    height: 18px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.75;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
