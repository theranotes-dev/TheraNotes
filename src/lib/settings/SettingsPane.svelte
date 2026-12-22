<!--
  設定頁的一個區塊（畫布 A15 的 pane）：標題加上幾列設定，列與列之間有分隔線。
-->
<script lang="ts">
  import type { Snippet } from 'svelte';

  type Props = { title: string; children: Snippet };
  let { title, children }: Props = $props();
  const uid = $props.id();
</script>

<section class="cp-pane set-pane" aria-labelledby="set-pane-{uid}">
  <h2 id="set-pane-{uid}">{title}</h2>
  {@render children()}
</section>

<style>
  .set-pane {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 18px 22px;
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
