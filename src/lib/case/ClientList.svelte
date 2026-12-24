<!--
  個案清單（畫布 A1 中間那一欄）：搜尋、依狀態篩選、排序，每位個案顯示下次晤談與待補紀錄。
  欄位較窄時（A160、A161）狀態改用選單，個案代號移到第二行。
  篩選與排序的計算在 clientList.ts；下次晤談與待補紀錄沿用今日頁的排程推算。
-->
<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { resolve } from '$app/paths';
  import { errorText } from '#lib/errors.ts';
  import { plural, t } from '#lib/i18n/index.svelte.ts';
  import { formatMonth, formatWeekday, formatList, toDate } from '#lib/i18n/format.ts';
  import { openCase, startNewCase } from '#lib/navigation.ts';
  import { draggableCase, isDraggedFrom } from '#lib/shell/caseDrag.svelte.ts';
  import PaneToggle from '#lib/shell/PaneToggle.svelte';
  import { openSearch } from '#lib/shell/search.svelte.ts';
  import { loadSchedulePreferences, schedulePreferences } from '#lib/preferences.svelte.ts';
  import {
    buildToday,
    isActiveCase,
    nextOccurrenceFor,
    todayRange,
    toYmd,
    type Occurrence,
    type TodayData
  } from '#lib/today/schedule.ts';
  import { shortcutText } from '#lib/shortcuts.ts';
  import type { Appointment, Case } from '#lib/types.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import {
    DEFAULT_STATUSES,
    filterClients,
    frequentTags,
    isSortBy,
    nextWhen,
    SORT_OPTIONS,
    sortClients,
    statusCounts,
    type SortBy
  } from './clientList.ts';
  import { contextMenu, isMenuOpen, toggleMenu, type MenuContent } from '#lib/ui/menu.svelte.ts';
  import { isInputMethodKey } from '#lib/ui/composing.ts';
  import { caseMenu } from './caseActions.svelte.ts';
  import { valueText } from './values.ts';
  import './case.css';

  type Props = {
    /** 目前開啟的個案 */
    activeId?: number | null;
    /** 開著個案時清單可以收合；還沒選擇個案時一律顯示，沒有收合的按鈕 */
    collapsible?: boolean;
    /** 讀到個案後告知共有幾位（外層用來決定右側顯示什麼） */
    onloaded?: (total: number) => void;
  };

  let { activeId = null, collapsible = false, onloaded }: Props = $props();

  /** 清單實際的寬度，拖曳調整或視窗縮小時會變 */
  let width = $state(0);
  let compact = $derived(width > 0 && width <= 300);

  const SORT_KEY = 'theranotes.clientList.sort';

  let now = $state(new Date());
  let cases = $state<Case[] | null>(null);
  let appointments = $state<Appointment[]>([]);
  let data = $state<TodayData | null>(null);
  let failed = $state('');

  let query = $state('');
  let statuses = $state<string[]>([...DEFAULT_STATUSES]);
  let sortBy = $state<SortBy>(readSort());
  let searchInput = $state<HTMLInputElement | null>(null);
  let itemsEl = $state<HTMLElement | null>(null);

  function readSort(): SortBy {
    try {
      const saved = localStorage.getItem(SORT_KEY);
      return isSortBy(saved) ? saved : 'nextSession';
    } catch {
      return 'nextSession';
    }
  }

  function changeSort(value: string) {
    if (!isSortBy(value)) return;
    sortBy = value;
    try {
      localStorage.setItem(SORT_KEY, value);
    } catch {
      // 存不了就只在這次使用期間有效
    }
  }

  let searching = $derived(query.trim() !== '');
  // 搜尋框（或下方的常用標籤）有焦點時，列出常用標籤供點選
  let searchFocused = $state(false);
  let tags = $derived(searchFocused ? frequentTags(cases ?? [], query) : []);
  let counts = $derived(statusCounts(cases ?? []));
  // 欄位較窄時，狀態收進一個按鈕：「晤談中 18」「晤談中、即將開案 20」
  let statusButton = $state<HTMLButtonElement | null>(null);
  let chosen = $derived(counts.filter(({ status }) => statuses.includes(status)));
  let statusText = $derived(
    t('clientList.status', {
      status: chosen.length
        ? formatList(chosen.map(({ status }) => valueText('case_status', status)))
        : t('clientList.allStatuses'),
      count: (chosen.length ? chosen : counts).reduce((sum, { count }) => sum + count, 0)
    })
  );
  const statusChoices = (): MenuContent => ({
    heading: t('clientList.statusGroup'),
    width: 200,
    items: counts.map(({ status, count }) => ({
      label: t('clientList.status', { status: valueText('case_status', status), count }),
      checked: statuses.includes(status),
      run: () => toggleStatus(status)
    }))
  });

  // 每位個案接下來最近的一場晤談
  let next = $derived.by(() => {
    const map = new Map<number, Occurrence | null>();
    for (const item of cases ?? []) {
      map.set(
        item.id,
        isActiveCase(item)
          ? nextOccurrenceFor(item, appointments, now, schedulePreferences.sessionMinutes)
          : null
      );
    }
    return map;
  });

  // 有待補紀錄的個案
  let pendingIds = $derived.by(() => {
    if (!cases || !data) return new Set<number>();
    const model = buildToday({
      cases,
      appointments,
      data,
      now,
      pendingDays: schedulePreferences.pendingDays,
      sessionMinutes: schedulePreferences.sessionMinutes
    });
    return new Set(model.pending.map((item) => item.caseId));
  });

  let shown = $derived(sortClients(filterClients(cases ?? [], query, statuses), sortBy, next));

  // 由搜尋、側欄或今日頁開啟的個案，狀態可能不在目前的篩選裡：切換到那個狀態，並捲動到看得見的位置。
  // 每次開啟只做一次，之後使用者改選其他狀態、或變更這位個案的狀態，都不再切換
  let revealed: number | null = null;
  $effect(() => {
    const item = cases?.find((own) => own.id === activeId);
    if (!item || item.id === revealed) return;
    revealed = item.id;
    untrack(() => {
      if (!searching && statuses.length > 0 && !statuses.includes(item.case_status)) {
        statuses = [item.case_status];
      }
    });
    void tick().then(() =>
      itemsEl?.querySelector('[aria-current]')?.scrollIntoView?.({ block: 'nearest' })
    );
  });

  async function load() {
    try {
      const preferences = await loadSchedulePreferences();
      const range = todayRange(new Date(), preferences.pendingDays);
      const [caseList, appointmentList, todayData] = await Promise.all([
        invoke<Case[]>('list_cases'),
        invoke<Appointment[]>('list_appointments_by_date_range', {
          startDate: range.from,
          endDate: range.to
        }),
        invoke<TodayData>('today_data', range)
      ]);
      cases = caseList;
      appointments = appointmentList;
      data = todayData;
      now = new Date();
      failed = '';
      onloaded?.(caseList.length);
    } catch (error) {
      console.error('讀取個案清單失敗:', error);
      failed = errorText(error);
    }
  }

  onMount(() => {
    void load();
    // 每分鐘更新時間，讓「下次晤談」與待補紀錄跟著走；換日時重新讀取
    const timer = setInterval(() => {
      const current = new Date();
      if (toYmd(current) !== toYmd(now)) void load();
      else now = current;
    }, 60_000);
    const reload = () => void load();
    const focusSearch = () => {
      searchInput?.focus();
      searchInput?.select();
    };
    const events = ['cases-changed', 'case-deleted', 'focus'];
    for (const name of events) window.addEventListener(name, reload);
    window.addEventListener('app-search', focusSearch);
    return () => {
      clearInterval(timer);
      for (const name of events) window.removeEventListener(name, reload);
      window.removeEventListener('app-search', focusSearch);
    };
  });

  function toggleStatus(status: string) {
    // 搜尋時清單不看狀態；這時按狀態表示要回到依狀態瀏覽
    if (searching) {
      query = '';
      statuses = [status];
      return;
    }
    statuses = statuses.includes(status)
      ? statuses.filter((own) => own !== status)
      : [...statuses, status];
  }

  function onFinderFocusOut(event: FocusEvent) {
    // 焦點移到常用標籤時仍算在搜尋框裡
    const next = event.relatedTarget as Node | null;
    if (!next || !(event.currentTarget as HTMLElement).contains(next)) searchFocused = false;
  }

  function pickTag(tag: string) {
    query = `#${tag}`;
    searchInput?.focus();
  }

  function onSearchKeydown(event: KeyboardEvent) {
    // 正在選字（注音、拼音）時按的 Enter 屬於輸入法
    if (isInputMethodKey(event)) return;
    if (event.key === 'Enter' && shown.length > 0) {
      event.preventDefault();
      void openCase(shown[0].id);
    } else if (event.key === 'Escape' && query) {
      event.preventDefault();
      query = '';
    }
  }

  function whenText(item: Case): string {
    if (!isActiveCase(item)) return '';
    const when = nextWhen(next.get(item.id), now);
    if (!when) return item.is_flexible_time ? t('case.line.flexible') : '';
    const { date, time } = when;
    if (when.kind === 'today') return t('today.when.today', { time });
    if (when.kind === 'thisWeek') {
      return t('today.when.weekday', { weekday: formatWeekday(date), time });
    }
    if (when.kind === 'nextWeek') {
      return t('clientList.when.nextWeek', { weekday: formatWeekday(date), time });
    }
    const day = toDate(date);
    return day ? t('today.when.date', { month: formatMonth(day), day: day.getDate(), time }) : time;
  }
  let rows = $derived(shown.map((item) => ({ item, when: whenText(item) })));
</script>

<section
  class={['cp-col list', compact && 'compact']}
  bind:clientWidth={width}
  aria-label={t('clientList.label')}
  data-tour={cases || failed ? 'client-list' : undefined}
>
  <div class="cp-row head">
    <h1 class="cp-t2">{t('nav.cases')}</h1>
    <span class="cp-sp"></span>
    <button
      type="button"
      class="tn-expand"
      data-tour="new-case"
      aria-label={t('cases.new')}
      title={t('cases.new')}
      onclick={() => void startNewCase()}
    >
      <svg
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="2.25"
        stroke-linecap="round"
        aria-hidden="true"
      >
        <path d="M12 5v14M5 12h14" />
      </svg>
      <span class="tn-expand-label">{t('cases.new')}</span>
    </button>
    {#if collapsible}<PaneToggle pane="clientList" expanded />{/if}
  </div>

  <div class="cp-col finder" onfocusin={() => (searchFocused = true)} onfocusout={onFinderFocusOut}>
    <label class="tn-search search">
      <svg class="cp-i" viewBox="0 0 24 24" aria-hidden="true">
        <circle cx="11" cy="11" r="7" /><path d="M20 20l-4-4" />
      </svg>
      <input
        id="case-search"
        type="search"
        bind:this={searchInput}
        bind:value={query}
        onkeydown={onSearchKeydown}
        placeholder={t(compact ? 'clientList.search.label' : 'clientList.search.placeholder')}
        aria-label={t('clientList.search.label')}
        autocomplete="off"
        spellcheck="false"
      />
      {#if !compact}<span class="tn-kbd">{shortcutText('findClient')}</span>{/if}
    </label>
    {#if tags.length > 0}
      <div class="cp-row tag-row" role="group" aria-label={t('clientList.tags')}>
        {#each tags as tag (tag)}
          <!-- 按下時不搶走搜尋框的焦點，否則常用標籤會在點到之前就收起 -->
          <button
            type="button"
            class="tag"
            onmousedown={(event) => event.preventDefault()}
            onclick={() => pickTag(tag)}
          >
            #{tag}
          </button>
        {/each}
      </div>
    {/if}
  </div>

  {#if !compact}
    <div class="cp-row chips" role="group" aria-label={t('clientList.statusGroup')}>
      {#each counts as { status, count } (status)}
        <button
          type="button"
          class="chip"
          aria-pressed={!searching && statuses.includes(status)}
          onclick={() => toggleStatus(status)}
        >
          {t('clientList.status', { status: valueText('case_status', status), count })}
        </button>
      {/each}
    </div>
  {/if}

  <div class="cp-row cp-cap meta">
    {#if searching}
      <span>{t('clientList.searchAll')}</span>
    {:else}
      {#if compact && counts.length > 0}
        <button
          type="button"
          class="chip pick-status"
          bind:this={statusButton}
          aria-haspopup="menu"
          aria-expanded={isMenuOpen(statusButton) ? 'true' : 'false'}
          title={t('clientList.statusGroup')}
          onclick={(event) => toggleMenu(event.currentTarget, statusChoices())}
        >
          <span>{statusText}</span>
          <svg class="cp-i" viewBox="0 0 24 24" aria-hidden="true"><path d="M6 9l6 6 6-6" /></svg>
        </button>
      {/if}
      <select
        class="sort"
        aria-label={t('clientList.sort.label')}
        value={sortBy}
        onchange={(event) => changeSort(event.currentTarget.value)}
      >
        {#each SORT_OPTIONS as option (option)}
          <option value={option}>
            {t(compact ? `clientList.sort.${option}.short` : `clientList.sort.${option}`)}
          </option>
        {/each}
      </select>
    {/if}
    {#if searching || !compact}<span>{plural('clientList.count', shown.length)}</span>{/if}
  </div>

  <div class="cp-col items" bind:this={itemsEl}>
    {#if failed}
      <Alert tone="danger" title={t('clientList.loadFailed')}>
        {failed}
        {#snippet actions()}
          <Button onclick={() => void load()}>{t('case.retry')}</Button>
        {/snippet}
      </Alert>
    {:else if cases === null}
      <div class="waiting"><Loader size="sm" label={t('clientList.loading')} /></div>
    {:else if shown.length === 0}
      <p class="cp-cap none">
        {#if cases.length === 0}
          {t('clientList.empty.title')}
        {:else if searching}
          {t('clientList.none')}
        {:else}
          {t('clientList.noneInStatus')}
        {/if}
      </p>
      {#if searching}
        <!-- 這裡只找個案；紀錄內容與紀錄標籤在 Ctrl F 的搜尋 -->
        <div class="elsewhere">
          <Button onclick={() => openSearch(query)}>{t('clientList.searchRecords')}</Button>
        </div>
      {/if}
    {:else}
      {#each rows as { item, when } (item.id)}
        <a
          class="item"
          class:dragged={isDraggedFrom({ kind: 'list' }, item.id)}
          href={resolve('/cases/[id=integer]', { id: item.id })}
          aria-current={item.id === activeId ? 'true' : undefined}
          oncontextmenu={contextMenu(() => caseMenu(item))}
          {@attach draggableCase(item, { kind: 'list' })}
        >
          <span class="cp-row line">
            <b>{item.name}</b>
            {#if !compact}<span class="cp-mono">{item.client_id}</span>{/if}
            <span class="cp-sp"></span>
            {#if when}<span class="cp-cap when">{when}</span>{/if}
          </span>
          <span class="cp-row tags">
            {#if compact}<span class="cp-mono code">{item.client_id}</span>{/if}
            <span class="tn-tag" class:tn-tag-success={item.case_status === '晤談中'}>
              {valueText('case_status', item.case_status)}
            </span>
            {#if pendingIds.has(item.id)}
              <span class="tn-tag tn-tag-warning">{t('today.pending.title')}</span>
            {/if}
            {#if item.risk_level === '中' || item.risk_level === '高'}
              <span
                class="tn-tag"
                class:tn-tag-warning={item.risk_level === '中'}
                class:tn-tag-danger={item.risk_level === '高'}
              >
                {t('today.risk', { level: valueText('risk_level', item.risk_level) })}
              </span>
            {/if}
          </span>
        </a>
      {/each}
    {/if}
  </div>
</section>

<style>
  .list {
    height: 100%;
    padding: 20px 12px 12px;
    gap: 12px;
  }
  .head {
    padding: 0 8px;
  }
  .finder {
    gap: 8px;
  }
  .search {
    width: auto;
    margin: 0 4px;
  }
  .tag-row {
    flex-wrap: wrap;
    gap: 6px;
    padding: 0 4px;
  }
  .tag {
    font: inherit;
    font-size: 13px;
    line-height: 24px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--radius-pill);
    background: var(--bg-subtle);
    color: var(--ink);
    cursor: pointer;
  }
  .tag:hover,
  .tag:focus-visible {
    background: var(--surface-hover);
    color: var(--brand-strong);
  }
  .chips {
    flex-wrap: wrap;
    gap: 6px;
    padding: 0 4px;
  }
  .chip {
    font: inherit;
    font-size: 13px;
    font-weight: 500;
    line-height: 26px;
    padding: 0 12px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--line-strong);
    background: var(--surface);
    color: var(--ink);
    cursor: pointer;
    white-space: nowrap;
  }
  .chip[aria-pressed='true'] {
    background: var(--ink);
    border-color: var(--ink);
    color: var(--bg);
  }
  .meta {
    padding: 0 8px;
    justify-content: space-between;
  }
  .compact .meta {
    gap: 12px;
    padding: 0 4px;
  }
  .pick-status {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    /* 先讓出排序的寬度，選了好幾種狀態時才截短 */
    flex: none;
    max-width: 62%;
  }
  .pick-status span {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pick-status svg {
    flex: none;
    width: 14px;
    height: 14px;
  }
  .compact .sort {
    flex: 0 1 auto;
    min-width: 0;
    text-align: right;
    text-overflow: ellipsis;
  }
  .code {
    font-size: 12px;
    overflow-wrap: anywhere;
  }
  .sort {
    appearance: none;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    padding: 0;
    font: inherit;
    color: inherit;
    cursor: pointer;
  }
  .sort:hover {
    color: var(--ink);
    text-decoration: underline;
  }
  .items {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    gap: 2px;
  }
  /* 清單會捲動，框線畫在外側時左右會被裁掉 */
  .item:focus-visible {
    outline-offset: -2px;
  }
  .item.dragged {
    opacity: 0.45;
  }
  .item {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 10px 12px;
    border-radius: var(--radius-md);
    color: inherit;
    text-decoration: none;
  }
  .item:hover {
    background: var(--surface-hover);
  }
  .item[aria-current='true'] {
    background: var(--brand-soft);
  }
  .item b {
    font-weight: 700;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .item .cp-mono {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .line {
    gap: 8px;
  }
  .when {
    flex: none;
  }
  .tags {
    gap: 6px;
    flex-wrap: wrap;
  }
  .elsewhere {
    padding: 0 12px;
  }
  .none {
    padding: 16px 12px;
  }
  .waiting {
    display: grid;
    place-content: center;
    min-height: 160px;
  }
</style>
