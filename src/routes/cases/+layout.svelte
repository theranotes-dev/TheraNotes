<!--
  個案工作區（畫布 A1）：左邊是個案清單，右邊是選取的個案。
  新增個案、撰寫紀錄是整頁的畫面，這時清單收起來（仍保留搜尋與篩選的狀態）。
  開著個案時清單可以收合；視窗很窄時自動收合，展開時蓋在內容上方（panes.svelte.ts）。
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { innerWidth } from 'svelte/reactivity/window';
  import { page } from '$app/state';
  import ClientList from '#lib/case/ClientList.svelte';
  import { t } from '#lib/i18n/index.svelte.ts';
  import { startNewCase } from '#lib/navigation.ts';
  import { closeOver, isDocked, isOver } from '#lib/shell/panes.svelte.ts';
  import Button from '#lib/ui/Button.svelte';
  import ColumnResizer from '#lib/ui/ColumnResizer.svelte';
  import { columnCss, COLUMNS, columnWidth } from '#lib/ui/columnWidths.svelte.ts';

  let { children }: { children: Snippet } = $props();

  let routeId = $derived(page.route.id);
  let onIndex = $derived(routeId === '/cases');
  let onCase = $derived(routeId === '/cases/[id=integer]');
  let activeId = $derived(onCase ? Number(page.params.id) : null);
  // 還沒讀到個案前是 null
  let total = $state<number | null>(null);

  let docked = $derived(isDocked('clientList'));
  let over = $derived(onCase && isOver('clientList'));
  let shown = $derived(onIndex || (onCase && (docked || over)));
  let column = $derived<'clientList' | 'clientListNarrow'>(
    (innerWidth.current ?? Infinity) >= COLUMNS.clientList.from ? 'clientList' : 'clientListNarrow'
  );

  /** 蓋在內容上方時，按目前這位個案不會換頁，也要收回 */
  function onPicked(event: MouseEvent) {
    if (over && event.target instanceof Element && event.target.closest('a')) closeOver();
  }
</script>

<!-- 個案頁與表單自己有 <main>，只有清單頁由這裡提供 -->
<div class={['workspace', onIndex && 'index']} role={onIndex ? 'main' : undefined}>
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div
    class={['list', over && 'over']}
    data-pane="clientList"
    hidden={!shown}
    style:--column-width={over ? `${columnWidth(column)}px` : columnCss(column)}
    onclick={onPicked}
  >
    <ClientList {activeId} collapsible={onCase} onloaded={(count) => (total = count)} />
  </div>
  {#if shown && !over}
    <ColumnResizer {column} label={t('columns.clientList')} />
  {/if}
  <div class="main">
    {#if onIndex}
      {#if total === 0}
        <div class="blank">
          <span class="blank-icon">
            <svg
              viewBox="0 0 24 24"
              width="26"
              height="26"
              fill="none"
              stroke="currentColor"
              stroke-width="1.75"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <circle cx="9" cy="8" r="3.5" />
              <path
                d="M2.5 20a6.5 6.5 0 0 1 13 0M16 4.6a3.5 3.5 0 0 1 0 6.8M18 14a6.5 6.5 0 0 1 3.5 6"
              />
            </svg>
          </span>
          <h2>{t('clientList.empty.title')}</h2>
          <p>{t('clientList.empty.text')}</p>
          <div class="blank-action">
            <Button variant="primary" onclick={() => void startNewCase()}>{t('cases.new')}</Button>
          </div>
        </div>
      {:else if total !== null}
        <p class="pick">{t('clientList.pick')}</p>
      {/if}
    {:else}
      {@render children()}
    {/if}
  </div>
</div>

<style>
  .workspace {
    position: relative;
    display: flex;
    height: 100%;
  }
  .list {
    width: var(--column-width);
    box-sizing: border-box;
    flex: none;
    height: 100%;
    border-right: 1px solid var(--line);
  }
  .list[hidden] {
    display: none;
  }
  .list.over {
    position: absolute;
    top: 0;
    left: 0;
    z-index: 20;
    max-width: calc(100% - 48px);
    background: var(--bg);
    box-shadow: var(--shadow-lg);
  }
  .main {
    flex: 1;
    min-width: 0;
    height: 100%;
    overflow-y: auto;
  }
  .blank,
  .pick {
    margin: 0;
    min-height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 32px;
    text-align: center;
  }
  .blank h2 {
    margin: 0;
    font: var(--text-h3);
  }
  .blank p,
  .pick {
    margin: 0;
    max-width: 420px;
    font-size: 14px;
    line-height: 1.6;
    color: var(--ink-muted);
  }
  .blank-icon {
    width: 56px;
    height: 56px;
    border-radius: 50%;
    background: var(--bg-subtle);
    display: grid;
    place-content: center;
    color: var(--ink-muted);
  }
  .blank-action {
    margin-top: 8px;
  }
  /* 視窗很窄、還沒選擇個案時，清單佔滿整頁（panes.svelte.ts 的 761） */
  @media (max-width: 760px) {
    .workspace.index .list {
      width: 100%;
      border-right: 0;
    }
    .workspace.index .main {
      display: none;
    }
  }
</style>
