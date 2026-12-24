<!--
  修改固定時段的小視窗（畫布 A153）：星期、開始時間、頻率、隔週時輪到哪一週，以及晤談時間不固定。
  幾項要一起改才有意義，所以按「儲存」才存入；改過之後點選別處不會關閉。
  改過而直接離開頁面或關閉程式時照樣存入，與其他欄位相同。
-->
<script lang="ts">
  import './case.css';
  import { invoke } from '@tauri-apps/api/core';
  import { onDestroy, onMount } from 'svelte';
  import { trackUnwritten } from '#lib/drafts.ts';
  import { formatList, formatWeekday, formatWeekdayBrief, formatYmd } from '#lib/i18n/format.ts';
  import { t } from '#lib/i18n/index.svelte.ts';
  import { loadSchedulePreferences, schedulePreferences } from '#lib/preferences.svelte.ts';
  import { weekdaysInOrder } from '#lib/today/schedule.ts';
  import type { Case } from '#lib/types.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import TimeField from '#lib/ui/TimeField.svelte';
  import { showProblem } from '#lib/ui/toast.svelte.ts';
  import { isInputMethodKey } from '#lib/ui/composing.ts';
  import { saveErrorText, type CaseChanges } from './caseEdit.svelte.ts';
  import {
    conflictName,
    fromCase,
    nextSlotDates,
    nextTurn,
    scheduleChanges,
    slotConflicts
  } from './caseForm.ts';

  type Props = {
    item: Case;
    /** 小視窗貼著這個元素 */
    anchor: HTMLElement;
    flexible: boolean;
    /** caseId：開啟時的那位個案。離開時才存入的話，item 可能已經換成別人 */
    onsave: (caseId: number, changes: CaseChanges) => Promise<void>;
    /** refocus：焦點要不要回到原本的欄位（點選別處關閉時不要） */
    oncancel: (refocus: boolean) => void;
  };
  let { item, anchor, flexible, onsave, oncancel }: Props = $props();

  const uid = $props.id();
  const today = new Date();
  const WIDTH = 400;
  const GAP = 6;

  // svelte-ignore state_referenced_locally
  const caseId = item.id;
  // svelte-ignore state_referenced_locally
  let form = $state(fromCase(item));
  // svelte-ignore state_referenced_locally
  const before = JSON.stringify(scheduleChanges(fromCase(item), today));
  let others = $state.raw<Case[]>([]);
  let panel = $state<HTMLDivElement>();
  let position = $state({ top: 0, left: 0 });
  let error = $state('');
  let failed = $state('');
  let saving = $state(false);
  /** 已經儲存或取消，離開時不必再存 */
  let settled = false;
  let destroyed = false;

  // 2024-01-01 是星期一
  const weekdays = weekdaysInOrder().map((day) => ({
    day,
    short: formatWeekdayBrief(new Date(2024, 0, day)),
    long: formatWeekday(new Date(2024, 0, day), 'long')
  }));
  let time = $derived((form.text.recurr_start_time ?? '').slice(0, 5));
  let slot = $derived(
    `${weekdays.find((entry) => entry.day === form.recurr_day_of_week)?.long ?? ''} ${time}`.trim()
  );
  let conflicts = $derived(slotConflicts(form, others, schedulePreferences.sessionMinutes, caseId));
  const changed = () => JSON.stringify(scheduleChanges(form, today)) !== before;

  function place() {
    if (!panel) return;
    const box = anchor.getBoundingClientRect();
    const height = panel.offsetHeight;
    const width = panel.offsetWidth;
    let top = box.bottom + GAP;
    if (top + height > window.innerHeight - 8) {
      top = Math.max(8, Math.min(box.top - height - GAP, window.innerHeight - height - 8));
      // 上方也放不下時，貼著視窗下緣
      if (box.top - height - GAP < 8) top = Math.max(8, window.innerHeight - height - 8);
    }
    position = { top, left: Math.max(8, Math.min(box.left, window.innerWidth - width - 8)) };
  }

  // 內容多一列（隔週、時段重疊）時高度會變
  $effect(() => {
    void [form.recurr_interval_weeks, form.recurr_day_of_week, conflicts.length, error, failed];
    place();
  });

  onMount(() => {
    void loadSchedulePreferences().catch(() => null);
    invoke<Case[]>('list_cases')
      .then((list) => (others = list))
      .catch((reason) => console.error('讀取其他個案的時段失敗:', reason));
    (
      panel?.querySelector<HTMLElement>('[aria-pressed="true"]') ?? panel?.querySelector('button')
    )?.focus();

    const outside = (event: PointerEvent) => {
      const target = event.target;
      if (!(target instanceof Node) || panel?.contains(target) || anchor.contains(target)) return;
      if (!changed()) cancel(false);
    };
    document.addEventListener('pointerdown', outside, true);
    document.addEventListener('scroll', place, true);
    window.addEventListener('resize', place);
    return () => {
      document.removeEventListener('pointerdown', outside, true);
      document.removeEventListener('scroll', place, true);
      window.removeEventListener('resize', place);
    };
  });

  /** 再按一次目前的星期就是取消固定時段，開始時間也清空 */
  function chooseDay(day: number) {
    error = '';
    if (form.recurr_day_of_week === day) {
      form.recurr_day_of_week = null;
      form.text.recurr_start_time = '';
    } else form.recurr_day_of_week = day;
  }

  function cancel(refocus: boolean) {
    settled = true;
    oncancel(refocus);
  }

  /** 再點一次原本的欄位：與點選別處相同，改過之後不關閉 */
  export function dismiss() {
    if (!changed()) cancel(true);
  }

  /** 只填了星期或只填了時間時的說明 */
  function missing(): string {
    if (form.is_flexible_time || Boolean(form.recurr_day_of_week) === Boolean(time)) return '';
    return t(time ? 'case.schedule.dayMissing' : 'case.schedule.timeMissing');
  }

  async function save() {
    if (saving) return;
    failed = '';
    error = missing();
    if (error) {
      if (time) panel?.querySelector('button')?.focus();
      else document.getElementById(`${uid}-time`)?.focus();
      return;
    }
    if (!changed()) {
      cancel(true);
      return;
    }
    await store();
  }

  let storing: Promise<boolean> | null = null;
  function store(): Promise<boolean> {
    storing ??= write().finally(() => (storing = null));
    return storing;
  }

  async function write(): Promise<boolean> {
    saving = true;
    settled = true;
    try {
      await onsave(caseId, scheduleChanges(form, today));
      return true;
    } catch (reason) {
      console.error('儲存固定時段失敗:', reason);
      settled = false;
      failed = saveErrorText(reason);
      if (destroyed) showProblem(failedTitle(), failed);
      return false;
    } finally {
      saving = false;
    }
  }

  const failedTitle = () => t('case.fieldFailed', { label: t('caseField.schedule') });

  // 關閉程式前也要存入；只填了一半而不能存的不擋下關閉
  onMount(() =>
    trackUnwritten({
      flush: async () => storing ?? (settled || !changed() || Boolean(missing()) || store())
    })
  );

  onDestroy(() => {
    destroyed = true;
    if (settled || !changed()) return;
    const reason = missing();
    if (reason) showProblem(failedTitle(), reason);
    else void store();
  });

  /** 在輸入框（或 Mac 的時間欄位）按 Enter 才是儲存；在按鈕上是按下按鈕 */
  const isTimeOrText = (target: EventTarget | null) =>
    target instanceof HTMLInputElement ||
    (target instanceof Element && target.getAttribute('role') === 'spinbutton');

  function onkeydown(event: KeyboardEvent) {
    if (isInputMethodKey(event)) return;
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      cancel(true);
    } else if (event.key === 'Enter' && isTimeOrText(event.target)) {
      event.preventDefault();
      void save();
    }
  }
</script>

<div
  bind:this={panel}
  class="cp-col panel"
  role="dialog"
  tabindex="-1"
  aria-label={t('case.schedule.title')}
  style:width="{WIDTH}px"
  style:top="{position.top}px"
  style:left="{position.left}px"
  {onkeydown}
>
  <div class="cp-col field">
    <span class="label" id="{uid}-day">{t('caseForm.recurr_day')}</span>
    <div class="cp-seg" role="group" aria-labelledby="{uid}-day">
      {#each weekdays as entry (entry.day)}
        <button
          type="button"
          aria-pressed={form.recurr_day_of_week === entry.day}
          aria-label={entry.long}
          onclick={() => chooseDay(entry.day)}
        >
          {entry.short}
        </button>
      {/each}
    </div>
  </div>

  <div class="cp-row pair">
    <TimeField
      class="time"
      id="{uid}-time"
      label={t('caseForm.recurr_time')}
      bind:value={form.text.recurr_start_time}
      onedit={() => (error = '')}
      invalid={!!error}
      describedby={error ? `${uid}-error` : undefined}
    />
    <div class="cp-col field">
      <span class="label" id="{uid}-repeat">{t('caseForm.repeat')}</span>
      <div class="cp-seg" role="group" aria-labelledby="{uid}-repeat">
        {#each [1, 2] as weeks (weeks)}
          <button
            type="button"
            aria-pressed={form.recurr_interval_weeks === weeks}
            onclick={() => (form.recurr_interval_weeks = weeks)}
          >
            {t(weeks === 1 ? 'caseForm.repeat.weekly' : 'caseForm.repeat.fortnightly')}
          </button>
        {/each}
      </div>
    </div>
  </div>
  {#if error}<span class="error" id="{uid}-error" role="alert">{error}</span>{/if}

  {#if form.recurr_interval_weeks === 2 && form.recurr_day_of_week}
    <div class="cp-col field">
      <span class="label" id="{uid}-turn">{t('caseForm.nextTurn')}</span>
      <div class="cp-seg" role="group" aria-labelledby="{uid}-turn">
        {#each nextSlotDates(form.recurr_day_of_week, today) as date (date)}
          <button
            type="button"
            aria-pressed={nextTurn(form, today) === date}
            onclick={() => (form.recurr_anchor_date = date)}
          >
            {formatYmd(date)}
          </button>
        {/each}
      </div>
    </div>
  {/if}

  {#if flexible || form.is_flexible_time}
    <label class="tn-check">
      <input type="checkbox" bind:checked={form.is_flexible_time} />
      {t('caseForm.flexible')}
    </label>
  {/if}

  {#if conflicts.length > 0}
    <div class="tn-alert tn-alert-warning conflict" role="status">
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <path d="M12 9v4" /><path d="M12 17h.01" />
        <path d="M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z" />
      </svg>
      <div>
        {t('caseForm.conflict.edit', { slot, names: formatList(conflicts.map(conflictName)) })}
      </div>
    </div>
  {/if}
  {#if failed}
    <Alert tone="danger" title={failedTitle()}>
      {failed}
    </Alert>
  {/if}

  <div class="cp-row actions">
    <Button onclick={() => cancel(true)}>{t('common.cancel')}</Button>
    <Button variant="primary" disabled={saving} onclick={() => void save()}>
      {t('common.save')}
    </Button>
  </div>
</div>

<style>
  .panel {
    position: fixed;
    z-index: 1000;
    box-sizing: border-box;
    max-width: calc(100vw - 16px);
    max-height: calc(100vh - 16px);
    overflow-y: auto;
    padding: 18px 20px;
    gap: 14px;
    border: 1px solid var(--line);
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: var(--shadow-lg);
    color: var(--ink);
    white-space: normal;
  }
  .panel:focus {
    outline: none;
  }
  .field {
    gap: 6px;
  }
  .pair {
    align-items: flex-start;
    flex-wrap: wrap;
    gap: 16px;
  }
  .label {
    font: var(--text-label);
  }
  /* Windows 的時間欄位會加上「上午／下午」，太窄時看不到分鐘 */
  .pair :global(.time) {
    width: 150px;
  }
  .error {
    margin-top: -8px;
    font-size: 13px;
    color: var(--danger);
  }
  .conflict {
    max-width: none;
  }
  .tn-check {
    font-size: 14px;
    align-self: flex-start;
  }
  .actions {
    justify-content: flex-end;
    gap: 8px;
  }
</style>
