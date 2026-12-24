<!--
  Ctrl F 搜尋的內容（畫布 A26）：個案、紀錄內容（含心理師札記與紀錄標籤）、行程、功能。
  焦點一直留在輸入框，上下鍵選擇、Enter 開啟；以 # 開頭時只找標籤。
  沒有符合的結果時不預先選取任何一項，免得按 Enter 開了不相干的功能。
-->
<script lang="ts">
  import '#lib/case/case.css';
  import { onMount, untrack } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { page } from '$app/state';
  import { listEvents } from '#lib/calendar/calendarData.ts';
  import { findEvents } from '#lib/calendar/findEvents.ts';
  import type { CalendarEvent } from '#lib/calendar/week.ts';
  import { readWhen } from '#lib/calendar/whenQuery.ts';
  import { tagsOf } from '#lib/case/caseView.ts';
  import { valueText } from '#lib/case/values.ts';
  import { formatYmd } from '#lib/i18n/format.ts';
  import { t, type MessageKey } from '#lib/i18n/index.svelte.ts';
  import {
    goToAbout,
    goToCalendar,
    goToCases,
    goToSettings,
    goToToday,
    openCase,
    requestExport,
    SETTINGS_SECTIONS,
    showEvent,
    showRecord,
    startNewCase
  } from '#lib/navigation.ts';
  import { shortcutText } from '#lib/shortcuts.ts';
  import { toYmd } from '#lib/today/schedule.ts';
  import type { Case } from '#lib/types.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import { parseHashTags } from '#lib/utils/tagUtils.ts';
  import { isInputMethodKey } from '#lib/ui/composing.ts';
  import { findClients, highlight, type RecordHit, type RecordResults } from './search.svelte.ts';

  type Props = {
    query: string;
    /** 選了一項，關閉視窗 */
    onclose: () => void;
  };
  let { query = $bindable(''), onclose }: Props = $props();

  /** 停止輸入多久後才搜尋紀錄 */
  const PAUSE_MS = 150;
  /** 個案最多列出幾位 */
  const CLIENT_LIMIT = 20;
  /** 行程最多列出幾個 */
  const EVENT_LIMIT = 20;

  type Command = { id: string; label: string; keys?: string; run: () => unknown };

  const commands: Command[] = [
    {
      id: 'new-case',
      label: t('cases.new'),
      keys: shortcutText('newCase'),
      run: () => startNewCase()
    },
    // 匯出要先有個案，開著個案頁時才列出
    ...(page.route.id === '/cases/[id=integer]'
      ? [{ id: 'export', label: t('case.export'), run: () => requestExport() }]
      : []),
    { id: 'today', label: t('nav.today'), keys: shortcutText('today'), run: () => goToToday() },
    { id: 'cases', label: t('nav.cases'), keys: shortcutText('cases'), run: () => goToCases() },
    {
      id: 'calendar',
      label: t('nav.calendar'),
      keys: shortcutText('calendar'),
      run: () => goToCalendar()
    },
    { id: 'backup', label: t('nav.backup'), run: () => goToSettings('backup') },
    ...SETTINGS_SECTIONS.filter((section) => section !== 'backup').map((section) => ({
      id: `settings-${section}`,
      label: t('search.settings', { section: t(`settings.section.${section}` as MessageKey) }),
      run: () => goToSettings(section)
    })),
    { id: 'about', label: t('nav.about'), run: () => goToAbout() }
  ];
  /** 不論輸入什麼都列出的功能（與畫布相同） */
  const ALWAYS = ['new-case', 'export'];

  let cases = $state.raw<Case[]>([]);
  let events = $state.raw<CalendarEvent[]>([]);
  let records = $state.raw<RecordResults>({ total: 0, hits: [] });
  /** 紀錄的結果對應的文字；與目前輸入的不同時表示還在搜尋 */
  let searchedFor = $state('');
  let casesFailed = $state(false);
  let recordsFailed = $state(false);
  let eventsFailed = $state(false);
  let failed = $derived(casesFailed || recordsFailed || eventsFailed);
  /** 用來搜尋的文字：注音、拼音選字完成前先維持原本的 */
  let settled = $state(untrack(() => query));
  let picked = $state<string | null>(null);
  let listbox = $state<HTMLElement>();
  const uid = $props.id();

  // 中文輸入法打出來的 # 可能是全形
  let term = $derived(settled.trim().replace(/^[#＃]+/, '#'));
  let meaningful = $derived(term.replace(/^#+/, '').trim() !== '');
  /** 搜尋文字裡的日期與時間 */
  let wantedTime = $derived(term.startsWith('#') ? null : readWhen(term));
  let waiting = $derived(meaningful && searchedFor !== term && !recordsFailed);
  let clients = $derived(findClients(cases, term));
  let shownClients = $derived(clients.slice(0, CLIENT_LIMIT));
  let hits = $derived(meaningful ? records.hits : []);
  let total = $derived(meaningful ? records.total : 0);
  let foundEvents = $derived(meaningful ? findEvents(events, term, toYmd(new Date())) : []);
  let shownEvents = $derived(foundEvents.slice(0, EVENT_LIMIT));
  let matching = $derived(
    term.startsWith('#')
      ? []
      : commands.filter((command) => command.label.toLowerCase().includes(term.toLowerCase()))
  );
  let shownCommands = $derived(
    commands.filter((command) => matching.includes(command) || ALWAYS.includes(command.id))
  );

  type Option = { key: string; run: () => unknown };
  let options = $derived<Option[]>([
    ...shownClients.map((item) => ({ key: `case-${item.id}`, run: () => openCase(item.id) })),
    ...hits.map((hit) => ({
      key: `record-${hit.id}`,
      run: () => showRecord(hit.caseId, hit.id)
    })),
    ...shownEvents.map(({ event, occurrence }) => ({
      key: `event-${event.id}`,
      run: () =>
        showEvent({ date: occurrence.date, key: `event-${event.id}-${occurrence.original}` })
    })),
    ...shownCommands.map((command) => ({ key: `command-${command.id}`, run: command.run }))
  ]);
  /** 目前選取的一項：使用者選過的，否則是第一個真正符合的結果 */
  let active = $derived.by(() => {
    if (picked && options.some((option) => option.key === picked)) return picked;
    if (!meaningful) return null;
    if (shownClients.length > 0) return options[0].key;
    // 還在搜尋時，畫面上的紀錄是前一次的結果，按 Enter 不可開啟
    if (waiting) return null;
    if (hits.length > 0 || shownEvents.length > 0) return options[0].key;
    return matching.length > 0 ? `command-${matching[0].id}` : null;
  });
  let nothing = $derived(clients.length === 0 && hits.length === 0 && foundEvents.length === 0);
  /** 給螢幕閱讀器的結果說明：焦點留在輸入框，清單的變化不會自己念出來 */
  let spoken = $derived.by(() => {
    // 失敗的說明是 role="alert"，本身就會念出來
    if (failed || !meaningful) return '';
    if (waiting) return nothing ? t('search.searching') : '';
    if (nothing) return t('search.none');
    return [
      clients.length > 0 && t('search.clients', { count: clients.length }),
      hits.length > 0 && t('search.records', { count: total }),
      foundEvents.length > 0 && t('search.events', { count: foundEvents.length })
    ]
      .filter(Boolean)
      .join(' ');
  });
  const optionId = (key: string) => `search-${uid}-${key}`;

  onMount(async () => {
    try {
      cases = await invoke<Case[]>('list_cases');
    } catch (error) {
      console.error('讀取個案失敗:', error);
      casesFailed = true;
    }
  });
  onMount(async () => {
    try {
      events = await listEvents('0000-01-01', '9999-12-31');
    } catch (error) {
      console.error('讀取行程失敗:', error);
      eventsFailed = true;
    }
  });

  $effect(() => {
    const wanted = term;
    const when = wantedTime;
    if (!meaningful) return;
    let outdated = false;
    const timer = setTimeout(async () => {
      try {
        const found = await invoke<RecordResults>('search_records', { query: wanted, when });
        if (outdated) return;
        records = found;
        searchedFor = wanted;
        recordsFailed = false;
      } catch (error) {
        if (outdated) return;
        console.error('搜尋紀錄失敗:', error);
        records = { total: 0, hits: [] };
        recordsFailed = true;
      }
    }, PAUSE_MS);
    return () => {
      outdated = true;
      clearTimeout(timer);
    };
  });

  function settle(text: string) {
    settled = text;
    picked = null;
    listbox?.scrollTo?.({ top: 0 });
  }

  function choose(key: string) {
    const option = options.find((own) => own.key === key);
    if (!option) return;
    onclose();
    void option.run();
  }

  function move(step: 1 | -1) {
    if (options.length === 0) return;
    const index = options.findIndex((option) => option.key === active);
    const next = index === -1 ? (step === 1 ? 0 : options.length - 1) : index + step;
    picked = options[(next + options.length) % options.length].key;
    document.getElementById(optionId(picked))?.scrollIntoView?.({ block: 'nearest' });
  }

  function onKeydown(event: KeyboardEvent) {
    // 正在選字（注音、拼音）時，上下鍵與 Enter 屬於輸入法
    if (isInputMethodKey(event)) return;
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      move(event.key === 'ArrowDown' ? 1 : -1);
    } else if (event.key === 'Enter') {
      event.preventDefault();
      if (active) choose(active);
    }
  }

  /** 紀錄裡要標示的文字：因為日期或時間符合而找到時，不含日期與時間 */
  const wordsOf = (hit: RecordHit) => (hit.byDate || hit.byTime ? (wantedTime?.text ?? '') : term);

  /** 個案的標籤，符合的排在前面 */
  function clientTags(item: Case): string[] {
    const needle = term.replace(/^#+/, '').toLowerCase();
    const has = (tag: string) => (tag.toLowerCase().includes(needle) ? 0 : 1);
    return tagsOf(item).sort((a, b) => has(a) - has(b));
  }
</script>

{#snippet marked(text: string, wanted = term)}
  {#each highlight(text, wanted) as part, index (index)}{#if part.hit}<mark>
        {part.text}
      </mark>{:else}{part.text}{/if}{/each}
{/snippet}

{#snippet when(text: string, hit: boolean)}
  {#if hit}<mark>{text}</mark>{:else}{text}{/if}
{/snippet}

{#snippet tagLine(tags: string[])}
  <span class="cp-cap line">
    {t('record.tags')}{#each tags as tag (tag)}<span class="tag">
        #{@render marked(tag)}
      </span>{/each}
  </span>
{/snippet}

<div class="cp-col panel">
  <label class="tn-search field">
    <svg class="cp-i" viewBox="0 0 24 24" aria-hidden="true">
      <circle cx="11" cy="11" r="7" /><path d="M20 20l-4-4" />
    </svg>
    <input
      type="text"
      role="combobox"
      aria-label={t('search.placeholder')}
      aria-expanded="true"
      aria-controls="search-{uid}-list"
      aria-activedescendant={active ? optionId(active) : undefined}
      aria-autocomplete="list"
      placeholder={t('search.placeholder')}
      autocomplete="off"
      spellcheck="false"
      bind:value={query}
      oninput={(event) => {
        if (!(event as unknown as InputEvent).isComposing) settle(event.currentTarget.value);
      }}
      oncompositionend={(event) => settle(event.currentTarget.value)}
      onkeydown={onKeydown}
    />
    <span class="tn-kbd">Esc</span>
  </label>

  {#if failed}
    <Alert tone="danger" title={t('search.failed')}>{t('search.failed.next')}</Alert>
  {/if}

  <div
    class="cp-col results"
    role="listbox"
    tabindex="-1"
    aria-busy={waiting}
    id="search-{uid}-list"
    aria-label={t('search.results')}
    bind:this={listbox}
  >
    {#if clients.length > 0}
      <div role="group" aria-labelledby="search-{uid}-clients">
        <div class="cp-over over" id="search-{uid}-clients">
          {t('search.clients', { count: clients.length })}
        </div>
        {#each shownClients as item (item.id)}
          {@const key = `case-${item.id}`}
          {@const tags = clientTags(item)}
          <button
            type="button"
            class="cp-row option"
            role="option"
            tabindex="-1"
            id={optionId(key)}
            aria-selected={active === key}
            onmousedown={(event) => event.preventDefault()}
            onclick={() => choose(key)}
          >
            <span class="cp-col text">
              <span>
                <b>{@render marked(item.name)}</b>
                <span class="cp-mono code">{@render marked(item.client_id)}</span>
              </span>
              {#if tags.length > 0}{@render tagLine(tags)}{/if}
            </span>
            <span class="tn-tag" class:tn-tag-success={item.case_status === '晤談中'}>
              {valueText('case_status', item.case_status)}
            </span>
          </button>
        {/each}
        {#if clients.length > shownClients.length}
          <p class="cp-cap more" role="presentation">
            {t('search.moreClients', { count: shownClients.length })}
          </p>
        {/if}
      </div>
    {/if}

    {#if hits.length > 0}
      <div role="group" aria-labelledby="search-{uid}-records">
        <div class="cp-over over" id="search-{uid}-records">
          {t('search.records', { count: total })}
        </div>
        {#each hits as hit (hit.id)}
          {@const key = `record-${hit.id}`}
          {@const title = hit.title.trim() || t('case.records.untitled')}
          <button
            type="button"
            class="cp-row option"
            role="option"
            tabindex="-1"
            id={optionId(key)}
            aria-selected={active === key}
            onmousedown={(event) => event.preventDefault()}
            onclick={() => choose(key)}
          >
            <span class="cp-col text">
              <span class="cp-row heading">
                <span>
                  {#if hit.part === 'name'}{@render marked(
                      hit.caseName,
                      wordsOf(hit)
                    )}{:else}{hit.caseName}{/if}{t(
                    'common.separator'
                  )}{#if hit.part === 'title'}{@render marked(
                      title,
                      wordsOf(hit)
                    )}{:else}{title}{/if}
                </span>
                {#if hit.part === 'private'}
                  <span class="tn-tag">{t('record.psychologist')}</span>
                {/if}
              </span>
              {#if hit.part === 'tags'}
                {@render tagLine(
                  parseHashTags(hit.snippet.before + hit.snippet.hit + hit.snippet.after)
                )}
              {:else if hit.snippet.hit && hit.part !== 'title'}
                <span class="cp-cap line">
                  {hit.snippet.before}<mark>{hit.snippet.hit}</mark>{hit.snippet.after}
                </span>
              {/if}
            </span>
            <span class="cp-mono">
              {@render when(formatYmd(hit.date), hit.byDate)}
              {#if hit.byTime && hit.time}{@render when(hit.time.slice(0, 5), true)}{/if}
            </span>
          </button>
        {/each}
        {#if total > hits.length}
          <p class="cp-cap more" role="presentation">
            {t('search.moreRecords', { count: hits.length })}
          </p>
        {/if}
      </div>
    {/if}

    {#if shownEvents.length > 0}
      <div role="group" aria-labelledby="search-{uid}-events">
        <div class="cp-over over" id="search-{uid}-events">
          {t('search.events', { count: foundEvents.length })}
        </div>
        {#each shownEvents as { event, occurrence, note, text, byDate, byTime } (event.id)}
          <button
            type="button"
            class="cp-row option"
            role="option"
            tabindex="-1"
            id={optionId(`event-${event.id}`)}
            aria-selected={active === `event-${event.id}`}
            onmousedown={(event) => event.preventDefault()}
            onclick={() => choose(`event-${event.id}`)}
          >
            <span class="cp-col text">
              <span class="cp-row heading">
                <span>{@render marked(event.title, text)}</span>
                {#if event.repeat_rule !== 'none'}
                  <span class="tn-tag">{t(`event.repeat.${event.repeat_rule}`)}</span>
                {/if}
              </span>
              {#if note}
                <span class="cp-cap line">{note.before}<mark>{note.hit}</mark>{note.after}</span>
              {/if}
            </span>
            <span class="cp-mono">
              {@render when(formatYmd(occurrence.date), byDate)}
              {@render when(
                `${occurrence.start.slice(0, 5)}–${occurrence.end.slice(0, 5)}`,
                byTime
              )}
            </span>
          </button>
        {/each}
        {#if foundEvents.length > shownEvents.length}
          <p class="cp-cap more" role="presentation">
            {t('search.moreEvents', { count: shownEvents.length })}
          </p>
        {/if}
      </div>
    {/if}

    {#if waiting && hits.length === 0}
      <div class="notice" aria-hidden="true">
        <Loader size="sm" label={t('search.searching')} />
      </div>
    {:else if meaningful && nothing && !failed}
      <p class="cp-cap more" aria-hidden="true">{t('search.none')}</p>
    {/if}

    {#if shownCommands.length > 0}
      <div role="group" aria-labelledby="search-{uid}-commands">
        <div class="cp-over over" id="search-{uid}-commands">{t('search.commands')}</div>
        {#each shownCommands as command (command.id)}
          {@const key = `command-${command.id}`}
          <button
            type="button"
            class="cp-row option"
            role="option"
            tabindex="-1"
            id={optionId(key)}
            aria-selected={active === key}
            onmousedown={(event) => event.preventDefault()}
            onclick={() => choose(key)}
          >
            <span class="text">{command.label}</span>
            {#if command.keys}<span class="tn-kbd">{command.keys}</span>{/if}
          </button>
        {/each}
      </div>
    {/if}
  </div>

  <p class="spoken" role="status">{spoken}</p>

  <div class="cp-row cp-cap foot">
    <span>
      <span class="tn-kbd">↑</span> <span class="tn-kbd">↓</span>
      <span class="does">{t('search.select')}</span>
    </span>
    <span>
      <span class="tn-kbd">Enter</span>
      <span class="does">{t('search.open')}</span>
    </span>
  </div>
</div>

<style>
  .panel {
    padding: 12px;
    gap: 6px;
    max-height: calc(100vh - 112px);
    box-sizing: border-box;
  }
  .field {
    width: 100%;
    height: 44px;
    box-sizing: border-box;
    flex: none;
  }
  .results {
    overflow-y: auto;
    min-height: 0;
    gap: 6px;
    outline: none;
  }
  .results > [role='group'] {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  /* 只給螢幕閱讀器 */
  .spoken {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: 0;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .over {
    padding: 10px 12px 2px;
  }
  .option {
    width: 100%;
    padding: 9px 12px;
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    font: inherit;
    font-size: 14px;
    color: inherit;
    text-align: left;
    cursor: pointer;
  }
  .option:hover {
    background: var(--surface-hover);
  }
  .option[aria-selected='true'] {
    background: var(--brand-soft);
  }
  .text {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .option > :global(.cp-mono) {
    flex: none;
  }
  .code {
    margin-left: 8px;
  }
  .heading {
    gap: 8px;
    flex-wrap: wrap;
  }
  .line {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tag {
    margin-left: 13px;
  }
  mark {
    background: var(--warning-soft);
    color: inherit;
    border-radius: 3px;
    padding: 0 1px;
  }
  .more {
    padding: 6px 12px;
  }
  .notice {
    padding: 10px 12px;
  }
  .foot {
    gap: 14px;
    padding: 10px 12px 2px;
    border-top: 1px solid var(--line);
    margin-top: 6px;
    flex: none;
    flex-wrap: wrap;
  }
  .does {
    margin-left: 8px;
  }
</style>
