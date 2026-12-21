<!-- 單選卡片：整張卡片都可以點（畫布 A20、A21）。 -->
<script lang="ts" generics="T extends string">
  import type { Snippet } from 'svelte';

  type Props = {
    name: string;
    value: T;
    group: T;
    title: string;
    disabled?: boolean;
    onselect?: () => void;
    children?: Snippet;
  };

  let {
    name,
    value,
    group = $bindable(),
    title,
    disabled = false,
    onselect,
    children
  }: Props = $props();
</script>

<label class={['card', group === value && 'selected']}>
  <span class="tn-check">
    <input type="radio" {name} {value} bind:group {disabled} onclick={() => onselect?.()} />
  </span>
  <span class="text">
    <b>{title}</b>
    {#if children}<span class="auth-cap">{@render children()}</span>{/if}
  </span>
</label>

<style>
  .card {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    /* 選取時外框由 1px 變 2px，內距少 1px 讓內容不跳動 */
    padding: 14px 16px;
    border-radius: var(--radius-lg);
    border: 1px solid var(--line-strong);
    background: var(--surface);
    cursor: pointer;
  }
  .card.selected {
    padding: 13px 15px;
    border: 2px solid var(--brand-strong);
  }
  .tn-check {
    padding-top: 3px;
  }
  .tn-check input {
    border-radius: 50%;
  }
  .text {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
  }
  .text b {
    font-size: 15px;
  }
</style>
