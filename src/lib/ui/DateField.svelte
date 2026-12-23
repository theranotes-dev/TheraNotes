<!--
  日期欄位：依設定頁的日期格式顯示與輸入（2026-12-19、2026/12/19 或 115/12/19），
  右邊的按鈕開啟月曆挑日期。取代系統內建的日期欄位，格式才能跟著設定走。
  value 一律是 YYYY-MM-DD，沒填是空字串。打字時能辨識就立即更新 value；
  離開欄位時若無法辨識，欄位標成無效並說明寫法，value 維持上一個有效的日期。
  表單儲存前用 dateGrid.ts 的 firstInvalidDate() 擋下這種欄位。
  月曆的鍵盤操作：方向鍵移動、PageUp／PageDown 換月、Home／End 到週首週末、Enter 選定、Esc 關閉。
-->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { t } from '#lib/i18n/index.svelte.ts';
  import { dateDisplay } from '#lib/i18n/dateFormat.svelte.ts';
  import {
    datePattern,
    formatDate,
    formatMonth,
    formatWeekday,
    formatYmd,
    parseDateText,
    toDate
  } from '#lib/i18n/format.ts';
  import { monthGrid, moveDay, shiftMonth, weekdayOrder, ymd, type WeekStart } from './dateGrid.ts';

  type Props = {
    label: string;
    value?: string;
    hint?: string;
    /** 表單自己的錯誤（例如必填）；打了無法辨識的日期時先顯示那個說明 */
    error?: string;
    id?: string;
    class?: string;
    disabled?: boolean;
    /** 每週從週一（1）或週日（0）開始；沒給時照設定 */
    weekStart?: WeekStart;
    /** 嵌在文字裡的小尺寸，不顯示名稱（個案頁直接修改） */
    compact?: boolean;
    onchange?: (value: string) => void;
    /** 由月曆選定了日期 */
    onpick?: () => void;
  };

  let {
    label,
    value = $bindable(''),
    hint,
    error,
    id,
    class: extraClass = '',
    disabled = false,
    weekStart,
    compact = false,
    onchange,
    onpick
  }: Props = $props();

  const uid = $props.id();
  let firstDay = $derived(weekStart ?? dateDisplay.weekStart);
  let inputId = $derived(id ?? `date-${uid}`);
  let messageId = $derived(`${inputId}-message`);
  let pickerId = $derived(`${inputId}-picker`);

  let text = $state(untrack(() => (value ? formatYmd(value) : '')));
  let invalid = $state(false);
  let message = $derived(
    invalid ? t('dateField.invalid', { example: formatYmd(new Date()) }) : error || hint
  );

  // 外部改了 value（例如帶入草稿）或換了日期格式時，重新顯示；自己打字造成的變動不動
  let committed = untrack(() => value);
  let shownStyle = untrack(() => dateDisplay.format);
  $effect(() => {
    const current = value;
    const style = dateDisplay.format;
    if (current === committed && style === shownStyle) return;
    const external = current !== committed;
    committed = current;
    shownStyle = style;
    untrack(() => {
      // 只換了格式，而欄位裡是無法辨識的字：留著讓使用者修改
      if (!external && invalid) return;
      text = current ? formatYmd(current, style) : '';
      invalid = false;
    });
  });

  function commit(next: string) {
    if (next === value) return;
    committed = next;
    value = next;
    onchange?.(next);
  }

  function oninput() {
    const trimmed = text.trim();
    if (!trimmed) {
      invalid = false;
      commit('');
      return;
    }
    const parsed = parseDateText(trimmed);
    if (parsed) {
      invalid = false;
      commit(parsed);
    }
  }

  /** 離開欄位時檢查：能辨識就改成設定的寫法，不能就說明 */
  function onblur() {
    const trimmed = text.trim();
    if (!trimmed) {
      invalid = false;
      commit('');
      return;
    }
    const parsed = parseDateText(trimmed);
    invalid = parsed === null;
    if (parsed) {
      commit(parsed);
      text = formatYmd(parsed);
    }
  }

  // --- 月曆 ---

  let open = $state(false);
  let field = $state<HTMLDivElement>();
  let button = $state<HTMLButtonElement>();
  let picker = $state<HTMLDivElement>();
  let position = $state({ top: 0, left: 0 });
  let view = $state({ year: 2026, month: 0 });
  let focused = $state('');

  const WIDTH = 288;
  const GAP = 4;

  let days = $derived(
    monthGrid(view.year, view.month, firstDay).map((date) => ({ date, key: ymd(date) }))
  );
  let weekdays = $derived(
    weekdayOrder(firstDay).map((day) => {
      // 2026-01-04 是週日
      const sample = new Date(2026, 0, 4 + day);
      return { short: formatWeekday(sample, 'narrow'), long: formatWeekday(sample, 'long') };
    })
  );
  let monthName = $derived(formatMonth(new Date(view.year, view.month, 1), 'long'));
  let title = $derived(
    dateDisplay.format === 'roc' && view.year > 1911
      ? t('dateField.monthRoc', { year: view.year - 1911, month: monthName })
      : t('dateField.month', { year: view.year, month: monthName })
  );
  let today = $derived(ymd(new Date()));

  function place() {
    if (!field || !picker) return;
    const box =
      field.querySelector('.box')?.getBoundingClientRect() ?? field.getBoundingClientRect();
    const height = picker.offsetHeight;
    let top = box.bottom + GAP;
    if (top + height > window.innerHeight - 8) top = Math.max(8, box.top - height - GAP);
    const left = Math.max(8, Math.min(box.left, window.innerWidth - WIDTH - 8));
    position = { top, left };
  }

  async function focusDay(day: string) {
    focused = day;
    await tick();
    picker?.querySelector<HTMLButtonElement>(`[data-day="${day}"]`)?.focus();
  }

  async function openPicker() {
    const base = toDate(value) ?? new Date();
    view = { year: base.getFullYear(), month: base.getMonth() };
    focused = ymd(base);
    open = true;
    await tick();
    place();
    await focusDay(focused);
  }

  function close(returnFocus: boolean) {
    open = false;
    if (returnFocus) button?.focus();
  }

  function choose(day: Date) {
    const next = ymd(day);
    invalid = false;
    commit(next);
    text = formatYmd(next);
    close(true);
    onpick?.();
  }

  function changeMonth(delta: number) {
    view = shiftMonth(view.year, view.month, delta);
    const current = toDate(focused) ?? new Date(view.year, view.month, 1);
    const last = new Date(view.year, view.month + 1, 0).getDate();
    focused = ymd(new Date(view.year, view.month, Math.min(current.getDate(), last)));
  }

  function ongridkey(event: KeyboardEvent) {
    const current = toDate(focused);
    if (!current) return;
    const next = moveDay(current, event.key, firstDay);
    if (!next) return;
    event.preventDefault();
    view = { year: next.getFullYear(), month: next.getMonth() };
    void focusDay(ymd(next));
  }

  function onpickerkey(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      // 不讓外層的對話框或全域快捷鍵也收到 Esc
      event.preventDefault();
      event.stopPropagation();
      close(true);
    }
  }

  $effect(() => {
    if (!open) return;
    const outside = (event: Event) => {
      const target = event.target as Node | null;
      if (target && (picker?.contains(target) || button?.contains(target))) return;
      close(false);
    };
    const reposition = () => place();
    const shut = () => close(false);
    document.addEventListener('pointerdown', outside, true);
    document.addEventListener('scroll', reposition, true);
    window.addEventListener('resize', shut);
    return () => {
      document.removeEventListener('pointerdown', outside, true);
      document.removeEventListener('scroll', reposition, true);
      window.removeEventListener('resize', shut);
    };
  });
</script>

<!-- 標籤不包住說明文字，否則說明會被念成欄位名稱的一部分 -->
<div
  bind:this={field}
  class={['tn-field', (invalid || error) && 'tn-field-error', compact && 'compact', extraClass]}
>
  {#if !compact}<label class="label" for={inputId}>{label}</label>{/if}
  <div class="box">
    <input
      class="tn-input"
      id={inputId}
      type="text"
      inputmode="numeric"
      autocomplete="off"
      placeholder={datePattern()}
      data-date-field=""
      {disabled}
      bind:value={text}
      {oninput}
      onchange={onblur}
      aria-label={compact ? label : undefined}
      aria-invalid={invalid || error ? 'true' : undefined}
      aria-describedby={message ? messageId : undefined}
    />
    <button
      bind:this={button}
      type="button"
      class="open"
      aria-label={t('dateField.open', { label })}
      aria-haspopup="dialog"
      aria-expanded={open ? 'true' : 'false'}
      aria-controls={open ? pickerId : undefined}
      {disabled}
      onclick={() => (open ? close(true) : void openPicker())}
    >
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <rect x="3.5" y="5" width="17" height="15" rx="2" />
        <path d="M3.5 10h17M8 3v4M16 3v4" />
      </svg>
    </button>
  </div>
  {#if message}
    <span class="tn-hint" id={messageId} role={invalid || error ? 'alert' : undefined}>
      {message}
    </span>
  {/if}
</div>

{#if open}
  <div
    bind:this={picker}
    id={pickerId}
    class="picker"
    role="dialog"
    tabindex="-1"
    aria-label={label}
    style:top="{position.top}px"
    style:left="{position.left}px"
    style:width="{WIDTH}px"
    onkeydown={onpickerkey}
  >
    <div class="head">
      <button
        type="button"
        class="nav"
        aria-label={t('dateField.prevMonth')}
        onclick={() => changeMonth(-1)}
      >
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m15 6-6 6 6 6" /></svg>
      </button>
      <b aria-live="polite">{title}</b>
      <button
        type="button"
        class="nav"
        aria-label={t('dateField.nextMonth')}
        onclick={() => changeMonth(1)}
      >
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m9 6 6 6-6 6" /></svg>
      </button>
    </div>
    <div class="days" role="group" aria-label={title}>
      {#each weekdays as weekday (weekday.long)}
        <abbr class="weekday" title={weekday.long}>{weekday.short}</abbr>
      {/each}
      {#each days as { date: day, key } (key)}
        <button
          type="button"
          class={['day', day.getMonth() !== view.month && 'other', key === today && 'now']}
          data-day={key}
          tabindex={key === focused ? 0 : -1}
          aria-label={formatDate(day, 'long')}
          aria-pressed={key === value ? 'true' : 'false'}
          aria-current={key === today ? 'date' : undefined}
          onclick={() => choose(day)}
          onkeydown={ongridkey}
        >
          {day.getDate()}
        </button>
      {/each}
    </div>
    <div class="foot">
      <button type="button" class="tn-btn tn-btn-ghost today" onclick={() => choose(new Date())}>
        {t('dateField.today')}
      </button>
    </div>
  </div>
{/if}

<style>
  /* 與 TextField 相同：設計系統 .tn-field > span 的字級 */
  .label {
    font-size: 14px;
    font-weight: 500;
  }
  .tn-field > .tn-hint {
    font-size: 13px;
    font-weight: 400;
  }
  .box {
    position: relative;
    display: flex;
  }
  .box .tn-input {
    flex: 1;
    min-width: 0;
    width: 100%;
    padding-right: 40px;
    font-variant-numeric: tabular-nums;
  }
  /* 與個案頁的輸入框相同（CaseValue 的 .ed） */
  .compact {
    width: calc(100% + 8px);
    margin: -3px 0 -3px -8px;
    gap: 7px;
  }
  .compact .tn-input {
    height: 29px;
    padding: 0 34px 0 7px;
    font-size: 14px;
    border-radius: 8px;
  }
  .compact .tn-input,
  .compact .tn-input:focus {
    outline: none;
    border-color: var(--brand);
    box-shadow: 0 0 0 3px var(--brand-soft);
  }
  .compact.tn-field-error .tn-input {
    border-color: var(--danger);
    box-shadow: 0 0 0 3px var(--danger-soft);
  }
  .compact .open {
    right: 3px;
    width: 24px;
    height: 24px;
    margin-top: -12px;
  }
  .open {
    position: absolute;
    top: 50%;
    right: 6px;
    width: 30px;
    height: 30px;
    margin-top: -15px;
    display: grid;
    place-items: center;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--ink-muted);
    cursor: pointer;
  }
  .open:hover:not(:disabled) {
    background: var(--surface-hover);
    color: var(--ink);
  }
  .open:focus-visible,
  .nav:focus-visible,
  .day:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: 1px;
  }
  .open:disabled {
    cursor: default;
    opacity: 0.5;
  }
  svg {
    width: 18px;
    height: 18px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .picker {
    position: fixed;
    z-index: 1000;
    box-sizing: border-box;
    padding: 12px;
    border: 1px solid var(--line);
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: var(--shadow-lg);
    color: var(--ink);
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 8px;
    font-size: 15px;
  }
  .nav {
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--ink-muted);
    cursor: pointer;
  }
  .nav:hover {
    background: var(--surface-hover);
    color: var(--ink);
  }
  .days {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 2px;
  }
  .weekday {
    display: grid;
    place-items: center;
    height: 28px;
    font-size: 12px;
    color: var(--ink-muted);
    text-decoration: none;
  }
  .day {
    height: 34px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--ink);
    font: inherit;
    font-size: 14px;
    font-variant-numeric: tabular-nums;
    cursor: pointer;
  }
  .day:hover {
    background: var(--surface-hover);
  }
  .day.other {
    color: var(--ink-muted);
  }
  .day.now {
    box-shadow: inset 0 0 0 1px var(--brand);
  }
  .day[aria-pressed='true'] {
    background: var(--brand-strong);
    color: var(--on-brand);
    opacity: 1;
  }
  .foot {
    display: flex;
    justify-content: flex-end;
    margin-top: 8px;
  }
  .today {
    height: 32px;
    padding: 0 12px;
  }
</style>
