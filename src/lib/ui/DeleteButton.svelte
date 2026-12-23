<!--
  刪除按鈕（設計系統 tn-delete）：平常是圓形的垃圾桶，滑鼠移上去或鍵盤聚焦時展開顯示文字。
  quiet：平常不加底色，用在旁邊有其他文字按鈕、不該特別顯眼的地方。
  只用在無法復原的刪除；按下後應先跳出確認對話框。label 是給螢幕閱讀器的完整說明（刪除什麼）。
-->
<script lang="ts">
  import type { HTMLButtonAttributes } from 'svelte/elements';
  import { t } from '#lib/i18n/index.svelte.ts';

  type Props = Omit<HTMLButtonAttributes, 'aria-label'> & { label: string; quiet?: boolean };
  let { label, quiet = false, class: extraClass = '', ...rest }: Props = $props();
</script>

<button
  type="button"
  class={['tn-delete', quiet && 'quiet', extraClass]}
  data-label={t('common.delete')}
  aria-label={label}
  {...rest}
>
  <svg class="tn-bin-top" viewBox="0 0 39 7" aria-hidden="true">
    <path d="M0 3h39v4H0zM12 0h14v3H12z" />
  </svg>
  <svg class="tn-bin-bottom" viewBox="0 0 33 39" aria-hidden="true">
    <path
      fill-rule="evenodd"
      d="M2 0h29l-2.6 35.4A4 4 0 0 1 24.4 39H8.6a4 4 0 0 1-4-3.6zM11 9h3v21h-3zM19 9h3v21h-3z"
    />
  </svg>
</button>

<style>
  .quiet:not(:hover, :focus-visible) {
    background: transparent;
    box-shadow: none;
  }
  .quiet:not(:hover, :focus-visible) path {
    fill: var(--ink-muted);
  }
</style>
