<!--
  操作導覽（畫布 A56 至 A64）：歡迎視窗、六個步驟、完成視窗。
  用瀏覽器內建的 <dialog> 蓋住整個視窗，背景不能操作，標示的項目只供查看；←、→ 切換步驟，Esc 略過。
  步驟的內容在 steps.ts，位置的計算在 layout.ts。
-->
<script lang="ts">
  import '#lib/case/case.css';
  import { onDestroy, untrack } from 'svelte';
  import { page } from '$app/state';
  import { t } from '#lib/i18n/index.svelte.ts';
  import { goToToday, startNewCase } from '#lib/navigation.ts';
  import { shortcutText } from '#lib/shortcuts.ts';
  import Button from '#lib/ui/Button.svelte';
  import { placeCard, roundedPath, spotOf, type Box, type CardPosition } from './layout.ts';
  import { TOUR_STEPS } from './steps.ts';
  import { endTour, tour } from './tour.svelte.ts';

  /** 等目標出現的時間上限；讀取失敗或太慢時照樣往下走，只是少了標示 */
  const WAIT_MS = 2000;
  const WELCOME = -1;
  const DONE = TOUR_STEPS.length;

  /** 要去的步驟；畫面上的是 shown，等該頁讀取完、找得到要標示的項目才換過去 */
  let index = $state(WELCOME);
  let shown = $state<number | null>(null);
  let askedAt = 0;

  let dialog = $state<HTMLDialogElement>();
  let card = $state<HTMLElement>();
  let view = $state.raw({ width: 0, height: 0 });
  let spots = $state.raw<{ box: Box; radius: number }[]>([]);
  let position = $state.raw<CardPosition | null>(null);

  let step = $derived(shown === null ? undefined : TOUR_STEPS[shown]);
  const uid = $props.id();

  /** 內文裡的快捷鍵要畫成按鍵的樣子，所以從 {keys} 的位置切開 */
  let body = $derived.by(() => {
    if (!step) return [];
    return t(step.body, { keys: '\n' }).split('\n');
  });

  let announcement = $derived.by(() => {
    if (shown === DONE) return `${t('tour.done.title')} ${t('tour.done.body')}`;
    if (!step) return '';
    const keys = step.keys ? shortcutText(step.keys) : '';
    return `${t(step.title)} ${t(step.body, { keys })}`;
  });

  function goTo(next: number) {
    index = next;
    askedAt = performance.now();
    const target = TOUR_STEPS[next];
    if (target && page.route.id !== target.route) void target.open();
    // 完成視窗的背景是今日頁
    if (next === DONE && page.route.id !== '/') void goToToday();
  }

  function next() {
    // 下一步的頁面還沒出現時，連按不會跳過一個步驟
    if (shown === index && index < DONE) goTo(index + 1);
  }
  function previous() {
    if (index > 0) goTo(index - 1);
  }

  /** 略過：看到一半時回到今日頁；還沒開始時留在原本的頁面 */
  function skip() {
    const started = index >= 0;
    endTour();
    if (started) void goToToday();
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.ctrlKey || event.altKey || event.metaKey || event.shiftKey) return;
    if (event.key === 'ArrowRight') next();
    else if (event.key === 'ArrowLeft') previous();
    else return;
    event.preventDefault();
  }

  function unmark() {
    for (const element of document.querySelectorAll('[data-tour-shown]')) {
      element.removeAttribute('data-tour-shown');
    }
  }

  const elementsOf = (names: string[]) =>
    names.flatMap((name) => [...document.querySelectorAll(`[data-tour="${name}"]`)]);

  /** 換到要去的步驟；它的頁面還沒準備好時先維持原狀 */
  function arrive() {
    const target = TOUR_STEPS[index];
    if (target) {
      const ready =
        page.route.id === target.route && target.spots.every((s) => elementsOf(s.names).length > 0);
      if (!ready && performance.now() - askedAt < WAIT_MS) return;
    }
    shown = index;
    unmark();
    for (const { names } of target?.spots ?? []) {
      const elements = elementsOf(names);
      // 由後往前捲：側欄較長時每一項都要看得到，放不下時以第一項為準
      for (const element of [...elements].reverse()) element.scrollIntoView?.({ block: 'nearest' });
      // 讓項目在導覽時換個樣子，例如「新增個案」展開文字
      for (const element of elements) element.setAttribute('data-tour-shown', '');
    }
  }

  /** 量出標示的範圍與卡片的位置 */
  function measure() {
    if (!dialog) return;
    // 對話框蓋滿整個視窗，以它為準換算，介面以 CSS 縮放時（舊版 macOS）才不會偏掉
    const base = dialog.getBoundingClientRect();
    const scale = base.width / dialog.offsetWidth || 1;
    const size = { width: dialog.offsetWidth, height: dialog.offsetHeight };
    const found = (step?.spots ?? []).flatMap(({ names, pad, radius }) => {
      const boxes = elementsOf(names).map((element) => {
        const box = element.getBoundingClientRect();
        return {
          left: (box.left - base.left) / scale,
          top: (box.top - base.top) / scale,
          width: box.width / scale,
          height: box.height / scale
        };
      });
      const box = spotOf(boxes, pad, size);
      return box ? [{ box, radius }] : [];
    });
    const placed =
      step && card
        ? placeCard(
            // 主要的範圍不在畫面上時，不指向側欄，改放在中央
            found.length === step.spots.length ? found[found.length - 1].box : null,
            { width: card.offsetWidth, height: card.offsetHeight },
            size,
            step.place,
            step.indent
          )
        : null;
    // 有變動才更新畫面
    if (JSON.stringify([size, found, placed]) === JSON.stringify([view, spots, position])) return;
    view = size;
    spots = found;
    position = placed;
  }

  function keepFocus() {
    const focused = document.activeElement;
    if (!dialog || !card || (focused !== dialog && dialog.contains(focused))) return;
    // 換步驟時原本的按鈕可能不見（例如第一步沒有「上一步」），焦點要留在卡片裡
    card.querySelector<HTMLElement>('.tn-btn-primary')?.focus({ preventScroll: true });
  }

  $effect(() => {
    if (!tour.open || !dialog) return;
    const element = dialog;
    untrack(() => {
      shown = null;
      goTo(tour.welcome ? WELCOME : 0);
      if (!element.open) {
        if (typeof element.showModal === 'function') element.showModal();
        else element.setAttribute('open', '');
      }
    });
    // 頁面讀取完、視窗改變大小、按鈕展開時位置都會變，開著時每個畫面都重新量
    let frame = requestAnimationFrame(function follow() {
      if (shown !== index) arrive();
      // 換頁途中原本的項目已經不在，卡片先留在原位
      if (shown === index) measure();
      keepFocus();
      frame = requestAnimationFrame(follow);
    });
    return () => {
      cancelAnimationFrame(frame);
      unmark();
      if (!element.open) return;
      if (typeof element.close === 'function') element.close();
      else element.removeAttribute('open');
    };
  });

  // 登出（例如改開另一個資料庫）時收起，不算看過
  onDestroy(() => (tour.open = false));

  let veil = $derived(
    `M0 0h${view.width}v${view.height}H0z` +
      spots.map(({ box, radius }) => roundedPath(box, radius)).join('')
  );
</script>

<dialog
  bind:this={dialog}
  class="tour"
  aria-labelledby="tour-title-{uid}"
  aria-modal="true"
  oncancel={(event) => {
    event.preventDefault();
    skip();
  }}
  onclose={() => {
    if (tour.open) skip();
  }}
  {onkeydown}
>
  <!-- 焦點留在「下一步」，換步驟時由螢幕閱讀器念出新的內容。這一段要一直都在，內容變動才會念 -->
  <p class="tn-sr-only" aria-live="polite">{announcement}</p>
  {#if tour.open && shown !== null}
    <svg class="veil" viewBox="0 0 {view.width} {view.height}" aria-hidden="true">
      <path class="shade" d={veil} fill-rule="evenodd" />
      {#each spots as { box, radius }, i (i)}
        <path class="ring" d={roundedPath(box, radius)} />
      {/each}
    </svg>

    {#if step}
      <div
        class={['tn-dialog card', !position && 'placing']}
        style:left="{position?.left ?? 0}px"
        style:top="{position?.top ?? 0}px"
        bind:this={card}
      >
        {#if position?.arrow}
          <span
            class="arrow"
            aria-hidden="true"
            style:left={position.arrow.edge === 'left'
              ? '-7px'
              : position.arrow.edge === 'right'
                ? 'auto'
                : `${position.arrow.at}px`}
            style:right={position.arrow.edge === 'right' ? '-7px' : 'auto'}
            style:top={position.arrow.edge === 'top'
              ? '-7px'
              : position.arrow.edge === 'bottom'
                ? 'auto'
                : `${position.arrow.at}px`}
            style:bottom={position.arrow.edge === 'bottom' ? '-7px' : 'auto'}
          ></span>
        {/if}
        <div class="cp-row heading">
          <h3 id="tour-title-{uid}">{t(step.title)}</h3>
          <span class="cp-sp"></span>
          <span class="cp-cap">
            {t('tour.progress', { step: (shown ?? 0) + 1, total: TOUR_STEPS.length })}
          </span>
        </div>
        <p>
          {body[0]}{#if step.keys}<kbd class="tn-kbd">
              {shortcutText(step.keys)}
            </kbd>{body[1]}{/if}
        </p>
        <div class="cp-row buttons">
          <Button variant="ghost" class="tour-leave" onclick={skip}>{t('tour.leave')}</Button>
          <span class="cp-sp"></span>
          {#if shown > 0}<Button onclick={previous}>{t('tour.previous')}</Button>{/if}
          <Button variant="primary" onclick={next}>{t('tour.next')}</Button>
        </div>
      </div>
    {:else}
      <div class="tn-dialog card middle" bind:this={card}>
        <img src="/logo.png" width="56" height="56" alt="" />
        {#if shown === WELCOME}
          <h3 id="tour-title-{uid}">
            {tour.upgraded ? t('tour.upgraded.title') : t('tour.welcome.title')}
          </h3>
          <p>{tour.upgraded ? t('tour.upgraded.body') : t('tour.welcome.body')}</p>
          <div class="cp-row choices">
            <Button onclick={skip}>{t('tour.skip')}</Button>
            <Button variant="primary" onclick={next}>{t('settings.general.tour.start')}</Button>
          </div>
          <p class="cp-row cp-cap keys">
            <kbd class="tn-kbd">←</kbd><kbd class="tn-kbd">→</kbd>{t('tour.keys.switch')}
            <kbd class="tn-kbd esc">Esc</kbd>{t('tour.skip')}
          </p>
        {:else}
          <h3 id="tour-title-{uid}">{t('tour.done.title')}</h3>
          <p>{t('tour.done.body')}</p>
          <div class="cp-row choices">
            <Button onclick={endTour}>{t('common.done')}</Button>
            <Button
              variant="primary"
              onclick={() => {
                endTour();
                void startNewCase();
              }}
            >
              {t('cases.new')}
            </Button>
          </div>
        {/if}
      </div>
    {/if}
  {/if}
</dialog>

<style>
  .tour {
    position: fixed;
    inset: 0;
    width: 100%;
    height: 100%;
    max-width: none;
    max-height: none;
    margin: 0;
    padding: 0;
    border: 0;
    overflow: hidden;
    background: transparent;
    color: var(--ink);
  }
  /* 不支援 <dialog> 的舊 WebView 沒有隱藏的預設樣式 */
  .tour:not([open]) {
    display: none;
  }
  .tour::backdrop {
    background: transparent;
  }
  .veil {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .shade {
    /* 與對話框的背景相同：品牌墨色 45% */
    fill: rgba(46, 39, 35, 0.45);
  }
  .ring {
    fill: none;
    stroke: var(--brand);
    stroke-width: 2;
  }
  .card {
    position: absolute;
    box-sizing: border-box;
    width: 360px;
    max-width: calc(100% - 32px);
    padding: 20px;
  }
  /* 量出位置前先不顯示，但仍可取得焦點 */
  .placing {
    opacity: 0;
  }
  .arrow {
    position: absolute;
    width: 14px;
    height: 14px;
    background: var(--surface);
    transform: rotate(45deg);
  }
  .heading {
    align-items: baseline;
  }
  .heading h3 {
    margin: 0;
    font-weight: 700;
  }
  .card p {
    margin-top: 8px;
    font-size: 14px;
    line-height: 1.7;
  }
  .buttons {
    gap: 8px;
    margin-top: 16px;
  }
  /* 「新增個案」平時只有加號，介紹到它時展開文字，與滑鼠移過去時相同 */
  :global(.tn-expand[data-tour-shown]) {
    padding-right: var(--space-4);
  }
  :global(.tn-expand[data-tour-shown] .tn-expand-label) {
    max-width: 160px;
    opacity: 1;
    margin-left: var(--space-2);
  }
  /* 文字與上面的內文對齊 */
  .buttons :global(.tour-leave) {
    margin-left: -16px;
  }
  .middle {
    top: 50%;
    left: 50%;
    width: 400px;
    padding: 32px;
    text-align: center;
    transform: translate(-50%, -50%);
  }
  .middle img {
    display: block;
    margin: 0 auto 16px;
  }
  .middle h3 {
    font: var(--text-h2);
  }
  .middle p {
    margin-top: 0;
    font-size: inherit;
    line-height: inherit;
  }
  .choices {
    justify-content: center;
    margin-top: 24px;
  }
  .middle .keys {
    gap: 6px;
    justify-content: center;
    margin-top: 16px;
    font-size: 13px;
  }
  .esc {
    margin-left: 8px;
  }
</style>
