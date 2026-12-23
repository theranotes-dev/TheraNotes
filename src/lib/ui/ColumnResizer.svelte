<!--
  欄位邊緣的把手：拖曳調整寬度，點兩下恢復原本的寬度；用鍵盤時按左右鍵。
  放在要調整的欄位旁邊（同一列的下一個或上一個元素），寬度由 columnWidths.svelte.ts 記住：
    <nav style:--column-width={columnCss('sidebar')}>…</nav>
    <ColumnResizer column="sidebar" label={t('columns.sidebar')} />
  欄位與內容之間有間隔時放在欄位裡面，gap 是間隔的寬度，把手會在間隔中央。
-->
<script lang="ts">
  import { innerWidth } from 'svelte/reactivity/window';
  import { t } from '#lib/i18n/index.svelte.ts';
  import {
    clampWidth,
    COLUMNS,
    columnWidth,
    floorOf,
    saveColumnWidths,
    setColumnWidth,
    type ColumnName
  } from './columnWidths.svelte.ts';
  import { trackDrag } from './pointerDrag.ts';

  type Props = { column: ColumnName; label: string; gap?: number };
  let { column, label, gap }: Props = $props();

  /** 按一次左右鍵移動多少（px） */
  const STEP = 16;

  let handle = $state<HTMLElement>();
  let dragging = $state(false);
  let spec = $derived(COLUMNS[column]);
  let toward = $derived(spec.grows === 'right' ? 1 : -1);

  function target(): HTMLElement | null {
    if (!handle) return null;
    if (gap !== undefined) return handle.parentElement;
    const beside = toward === 1 ? handle.previousElementSibling : handle.nextElementSibling;
    return beside instanceof HTMLElement ? beside : null;
  }

  /** 目前畫面上的寬度。視窗較窄時可能比記住的小 */
  const shownWidth = () => target()?.getBoundingClientRect().width || columnWidth(column);
  /** 報讀的寬度；記住的寬度或視窗大小改變後，等畫面更新再量 */
  let reported = $state<number>();
  $effect(() => {
    void [columnWidth(column), innerWidth.current];
    reported = Math.round(shownWidth());
  });

  /** 目前視窗下最寬能到多少 */
  function widest(): number {
    const row = target()?.parentElement?.clientWidth;
    return row ? clampWidth(column, Math.max(floorOf(column), row - spec.rest)) : spec.max;
  }
  const resize = (width: number) => setColumnWidth(column, Math.min(width, widest()));

  function onPointerDown(event: PointerEvent) {
    if (event.button !== 0 || event.ctrlKey) return;
    const before = columnWidth(column);
    const from = shownWidth();
    const startX = event.clientX;
    const to = (x: number) => resize(from + (x - startX) * toward);
    trackDrag(event, event.currentTarget as HTMLElement, {
      distance: 2,
      start: () => {
        dragging = true;
        document.documentElement.classList.add('sizing-column');
      },
      move: to,
      end: () => {
        dragging = false;
        document.documentElement.classList.remove('sizing-column');
        // 按 Esc 取消時回到原本的寬度；放開時由 drop 寫入
        setColumnWidth(column, before);
      },
      drop: (x) => {
        to(x);
        saveColumnWidths();
      }
    });
  }

  function onKeydown(event: KeyboardEvent) {
    const width = {
      ArrowLeft: () => shownWidth() - STEP * toward,
      ArrowRight: () => shownWidth() + STEP * toward,
      Home: () => spec.min,
      End: () => spec.max
    }[event.key];
    if (!width || event.altKey || event.ctrlKey || event.metaKey) return;
    event.preventDefault();
    resize(width());
    saveColumnWidths();
  }

  function reset() {
    setColumnWidth(column, spec.usual);
    saveColumnWidths();
  }
</script>

{#if (innerWidth.current ?? Infinity) >= spec.from}
  <!-- 可以取得焦點的 separator 是調整寬度的控制項（WAI-ARIA window splitter） -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div
    bind:this={handle}
    class={['resizer', gap !== undefined && 'inside', dragging && 'dragging']}
    style:--gap={gap === undefined ? undefined : `${gap}px`}
    data-grows={spec.grows}
    role="separator"
    aria-orientation="vertical"
    aria-label={label}
    aria-valuemin={spec.min}
    aria-valuemax={spec.max}
    aria-valuenow={reported ?? columnWidth(column)}
    tabindex="0"
    title={t('columns.hint')}
    onpointerdown={onPointerDown}
    onkeydown={onKeydown}
    ondblclick={reset}
  ></div>
{/if}

<style>
  /* 不佔寬度，疊在兩欄的交界上 */
  .resizer {
    position: relative;
    z-index: 5;
    flex: none;
    width: 0;
    align-self: stretch;
    outline: none;
    touch-action: none;
  }
  /* 可以按住的範圍比看得見的線寬 */
  .resizer::before {
    content: '';
    position: absolute;
    top: 0;
    bottom: 0;
    left: -5px;
    width: 9px;
    cursor: col-resize;
  }
  .resizer::after {
    content: '';
    position: absolute;
    top: 0;
    bottom: 0;
    left: -2px;
    width: 3px;
    background: var(--brand);
    opacity: 0;
    transition: opacity 0.12s;
    pointer-events: none;
  }
  .resizer:hover::after {
    opacity: 0.5;
    transition-delay: 0.15s;
  }
  .resizer.dragging::after,
  .resizer:focus-visible::after {
    opacity: 1;
  }
  .inside {
    position: absolute;
    top: 0;
    bottom: 0;
  }
  .inside[data-grows='left'] {
    left: calc(var(--gap) / -2);
  }
  .inside[data-grows='right'] {
    right: calc(var(--gap) / -2);
  }
  :global(html.sizing-column),
  :global(html.sizing-column *) {
    cursor: col-resize !important;
    user-select: none !important;
  }
  @media (prefers-reduced-motion: reduce) {
    .resizer::after {
      transition: none;
    }
  }
</style>
