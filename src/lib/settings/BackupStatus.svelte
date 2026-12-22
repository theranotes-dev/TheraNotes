<!--
  上次備份的時間，前面有狀態圓點（畫布 A19、A28）。之後的自動備份沒有完成時（stale）圓點改為灰色。
-->
<script lang="ts">
  import { t } from '#lib/i18n/index.svelte.ts';
  import { backupWhen } from './backup.ts';

  let { last, stale = false }: { last: Date | null; stale?: boolean } = $props();
</script>

<span class="status">
  <span class={['dot', (!last || stale) && 'never']} aria-hidden="true"></span>
  {last ? t('backup.last', { when: backupWhen(last) }) : t('today.backup.never')}
</span>

<style>
  .status {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--success);
    flex: none;
  }
  .dot.never {
    background: var(--line-strong);
  }
</style>
