<!--
  設定頁的一個區塊（畫布 A15 的 pane）：標題（可附一句說明與右邊的按鈕）加上幾列設定，列與列之間有分隔線。
-->
<script lang="ts">
  import type { Snippet } from 'svelte';

  type Props = { title: string; hint?: string; actions?: Snippet; children: Snippet };
  let { title, hint, actions, children }: Props = $props();
  const uid = $props.id();
</script>

<section class="cp-pane set-pane" aria-labelledby="set-pane-{uid}">
  {#if hint || actions}
    <div class="head">
      <div class="titles">
        <h2 id="set-pane-{uid}">{title}</h2>
        {#if hint}<span class="cp-cap">{hint}</span>{/if}
      </div>
      {#if actions}<div class="actions">{@render actions()}</div>{/if}
    </div>
  {:else}
    <h2 id="set-pane-{uid}">{title}</h2>
  {/if}
  {@render children()}
</section>

<style>
  .set-pane {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 18px 22px;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 8px 16px;
  }
  .titles {
    flex: 1 1 260px;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .actions {
    display: flex;
    gap: 4px;
  }
  h2 {
    margin: 0;
    font: var(--text-h3);
    font-size: 16px;
  }
  /* 區塊裡相鄰的兩列之間畫分隔線（列都帶有 set-row） */
  .set-pane > :global(.set-row + .set-row) {
    border-top: 1px solid var(--line);
    padding-top: 14px;
  }
</style>
