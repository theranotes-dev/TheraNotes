<!--
  設定的一列：左邊是名稱與說明，右邊是控制項。
  控制項本身沒有標籤時，用 labelFor 指向它的 id，名稱就會成為它的標籤。
-->
<script lang="ts">
  import type { Snippet } from 'svelte';

  type Props = {
    label: string;
    hint?: string;
    /** 控制項的 id；有給時名稱是 label 元素 */
    labelFor?: string;
    /** 名稱的 id，給按鈕組用 aria-labelledby 指回來 */
    labelId?: string;
    children: Snippet;
  };
  let { label, hint, labelFor, labelId, children }: Props = $props();
</script>

<div class="set-row">
  <div class="text">
    {#if labelFor}
      <label class="name" for={labelFor} id={labelId}>{label}</label>
    {:else}
      <span class="name" id={labelId}>{label}</span>
    {/if}
    {#if hint}<span class="cp-cap">{hint}</span>{/if}
  </div>
  <div class="control">{@render children()}</div>
</div>

<style>
  .set-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
  }
  .text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1 1 240px;
    min-width: 0;
  }
  .name {
    font-size: 14px;
    font-weight: 500;
  }
  .control {
    display: flex;
    align-items: center;
    gap: 8px;
  }
</style>
