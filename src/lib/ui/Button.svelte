<!--
  按鈕（設計系統 tn-btn）。給 href 會變成連結，外觀相同。
  variant：default 一般、primary 主要動作（一個畫面最多一個）、ghost 次要、danger 只用於無法復原的動作。
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { HTMLButtonAttributes } from 'svelte/elements';

  type Props = HTMLButtonAttributes & {
    variant?: 'default' | 'primary' | 'ghost' | 'danger';
    size?: 'md' | 'lg';
    href?: string;
    children: Snippet;
  };

  let {
    variant = 'default',
    size = 'md',
    href,
    type = 'button',
    class: extraClass = '',
    children,
    ...rest
  }: Props = $props();

  let className = $derived(
    [
      'tn-btn',
      variant !== 'default' && `tn-btn-${variant}`,
      size === 'lg' && 'tn-btn-lg',
      extraClass
    ]
      .filter(Boolean)
      .join(' ')
  );
</script>

{#if href}
  <!-- href 由呼叫端用 resolve() 產生 -->
  <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
  <a class={className} {href}>{@render children()}</a>
{:else}
  <button class={className} {type} {...rest}>{@render children()}</button>
{/if}
