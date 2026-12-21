<!--
  提示框（設計系統 tn-alert），留在畫面上直到使用者關閉。
  操作失敗時用 tone="danger"，標題說結果，內文說明下一步，actions 放可以接著做的按鈕（畫布 A44）。
  一般操作完成請改用 showToast()，不要用提示框。
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { t } from '#lib/i18n/index.svelte.ts';

  type Props = {
    tone?: 'info' | 'success' | 'warning' | 'danger';
    title: string;
    /** 有給才顯示關閉按鈕 */
    onclose?: () => void;
    children?: Snippet;
    actions?: Snippet;
  };

  let { tone = 'info', title, onclose, children, actions }: Props = $props();

  // 失敗與提醒用三角形，成功用勾，一般資訊用 i
  const iconPaths: Record<NonNullable<Props['tone']>, string> = {
    info: 'M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18M12 11v5M12 8h.01',
    success: 'M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18M8 12.5l2.5 2.5L16 9.5',
    warning: 'M12 4l9 16H3zM12 10v4M12 17h.01',
    danger: 'M12 4l9 16H3zM12 10v4M12 17h.01'
  };
</script>

<div
  class="tn-alert {tone === 'info' ? '' : `tn-alert-${tone}`}"
  role={tone === 'danger' || tone === 'warning' ? 'alert' : 'status'}
>
  <div class="content">
    <div class="heading">
      <svg class="icon" viewBox="0 0 24 24" aria-hidden="true">
        <path d={iconPaths[tone]} />
      </svg>
      <b>{title}</b>
    </div>
    {#if children || actions}
      <div class="body">
        {@render children?.()}
        {#if actions}<div class="actions">{@render actions()}</div>{/if}
      </div>
    {/if}
  </div>
  {#if onclose}
    <button type="button" class="tn-alert-close" aria-label={t('common.close')} onclick={onclose}>
      <svg class="icon" viewBox="0 0 24 24" aria-hidden="true">
        <path d="M6 6l12 12M18 6L6 18" />
      </svg>
    </button>
  {/if}
</div>

<style>
  .content {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .heading {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .heading b {
    line-height: 1.4;
  }
  .icon {
    width: 18px;
    height: 18px;
    margin: 0;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.75;
    stroke-linecap: round;
    stroke-linejoin: round;
    flex: none;
  }
  .body {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding-left: 28px;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 6px;
  }
</style>
