<!--
  本週改期（畫布 A38）。時間不固定的個案用同一個視窗「排定本週時間」。
  只決定這一週的星期、開始時間與這一場的長度；寫入由呼叫端（行事曆頁）負責。
-->
<script lang="ts">
  import { t } from '#lib/i18n/index.svelte.ts';
  import { formatList, formatWeekday, formatWeekdayBrief } from '#lib/i18n/format.ts';
  import {
    hasFixedSlot,
    minutesOfDay,
    normalizeTime,
    weekdaysInOrder
  } from '#lib/today/schedule.ts';
  import type { Case } from '#lib/types.ts';
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import '#lib/case/case.css';
  import {
    dateOfWeekday,
    DURATION_MAX,
    DURATION_MIN,
    overlapping,
    weekdayOf,
    type Placed,
    type Slot
  } from './week.ts';

  type Props = {
    open?: boolean;
    item: Case | null;
    /** 這一場目前在這一週的時間；還沒排定時是 null */
    current: (Slot & { duration: number }) | null;
    /** 這一週七天的日期（從設定的每週起始日開始） */
    dates: string[];
    /** 這一週的行程，用來提醒時間重疊 */
    days: Placed[][];
    /** 設定裡的晤談預設長度 */
    defaultMinutes: number;
    onsave: (slot: Slot & { duration: number }) => Promise<boolean>;
  };

  let {
    open = $bindable(false),
    item,
    current,
    dates,
    days,
    defaultMinutes,
    onsave
  }: Props = $props();

  // 2024-01-01 是星期一，用來取得一到日的寫法；按鈕依每週起始日排列
  let weekdays = $derived(
    weekdaysInOrder().map((day) => ({
      day,
      short: formatWeekdayBrief(new Date(2024, 0, day)),
      long: formatWeekday(new Date(2024, 0, day), 'long')
    }))
  );

  let weekday = $state(1);
  let time = $state('');
  let duration = $state('');
  let errors = $state<{ time?: string; duration?: string; other?: string }>({});
  let saving = $state(false);
  const uid = $props.id();

  let fixed = $derived(item ? hasFixedSlot(item) : false);

  // 每次打開時帶入目前的時間
  $effect(() => {
    if (!open || !item) return;
    const slotDay = item.recurr_day_of_week ?? 1;
    weekday = current ? weekdayOf(current.date) : slotDay;
    time = current?.time ?? (fixed ? normalizeTime(item.recurr_start_time ?? '') : '09:00');
    duration = String(current?.duration ?? defaultMinutes);
    errors = {};
    saving = false;
  });

  function slotText(date: string, value: string) {
    return t('calendar.slot', { weekday: formatWeekday(date), time: value });
  }

  let originalText = $derived.by(() => {
    if (!item) return '';
    if (!fixed) return t('reschedule.flexibleType');
    const date = dateOfWeekday(dates, item.recurr_day_of_week ?? 1);
    return t('reschedule.original', {
      slot: slotText(date, normalizeTime(item.recurr_start_time ?? ''))
    });
  });

  let minutes = $derived(Number(duration));
  let overlapText = $derived.by(() => {
    if (!item || minutesOfDay(time) === null || !Number.isFinite(minutes) || minutes <= 0) {
      return '';
    }
    const date = dateOfWeekday(dates, weekday);
    const hits = overlapping(days, { date, time, duration: minutes }, item.id);
    if (hits.length === 0) return '';
    const names = hits.map((hit) => (hit.type === 'event' ? hit.event.title : hit.name));
    return t('reschedule.overlap', {
      slot: slotText(date, normalizeTime(time)),
      names: formatList([...new Set(names)])
    });
  });

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!item || saving) return;
    const next: typeof errors = {};
    if (minutesOfDay(time) === null) next.time = t('reschedule.error.time');
    if (!Number.isInteger(minutes) || minutes < DURATION_MIN || minutes > DURATION_MAX) {
      next.duration = t('reschedule.error.duration', { min: DURATION_MIN, max: DURATION_MAX });
    }
    errors = next;
    if (next.time || next.duration) return;
    saving = true;
    const saved = await onsave({
      date: dateOfWeekday(dates, weekday),
      time: normalizeTime(time),
      duration: minutes
    });
    saving = false;
    if (saved) open = false;
    else errors = { other: t('calendar.failed.inDialog') };
  }
</script>

<Dialog bind:open title={fixed ? t('reschedule.title') : t('reschedule.titleFlexible')}>
  {#if item}
    <form id="reschedule-{uid}" class="cp-col form" onsubmit={submit} novalidate>
      <p class="cp-row who">
        <span>{item.name}</span>
        <span class="cp-mono">{item.client_id}</span>
        <span aria-hidden="true">·</span>
        <span>{originalText}</span>
      </p>
      <div class="cp-col field">
        <span class="label" id="weekday-{uid}">{t('reschedule.weekday')}</span>
        <div class="cp-seg" role="group" aria-labelledby="weekday-{uid}">
          {#each weekdays as entry (entry.day)}
            <button
              type="button"
              aria-pressed={weekday === entry.day}
              aria-label={entry.long}
              onclick={() => (weekday = entry.day)}
            >
              {entry.short}
            </button>
          {/each}
        </div>
      </div>
      <div class="cp-row times">
        <div class={['tn-field', 'narrow', errors.time && 'tn-field-error']}>
          <label class="label" for="time-{uid}">{t('reschedule.time')}</label>
          <input
            class="tn-input"
            id="time-{uid}"
            type="time"
            bind:value={time}
            aria-invalid={errors.time ? 'true' : undefined}
          />
          {#if errors.time}<span class="tn-hint" role="alert">{errors.time}</span>{/if}
        </div>
        <div class={['tn-field', 'narrow', errors.duration && 'tn-field-error']}>
          <label class="label" for="duration-{uid}">{t('reschedule.duration')}</label>
          <input
            class="tn-input"
            id="duration-{uid}"
            type="number"
            inputmode="numeric"
            min={DURATION_MIN}
            max={DURATION_MAX}
            step="5"
            bind:value={duration}
            aria-invalid={errors.duration ? 'true' : undefined}
          />
          {#if errors.duration}<span class="tn-hint" role="alert">{errors.duration}</span>{/if}
        </div>
      </div>
      {#if overlapText}
        <div class="tn-alert tn-alert-warning" role="status">
          <svg class="icon" viewBox="0 0 24 24" aria-hidden="true">
            <path d="M12 4l9 16H3zM12 10v4M12 17h.01" />
          </svg>
          <div>{overlapText}</div>
        </div>
      {/if}
      {#if fixed}
        <span class="cp-cap">{t('reschedule.note')}</span>
      {/if}
      {#if errors.other}<span class="tn-hint failed" role="alert">{errors.other}</span>{/if}
    </form>
  {/if}
  {#snippet actions()}
    <Button onclick={() => (open = false)}>{t('common.cancel')}</Button>
    <Button variant="primary" type="submit" form="reschedule-{uid}" disabled={saving}>
      {fixed ? t('reschedule.submit') : t('reschedule.submitFlexible')}
    </Button>
  {/snippet}
</Dialog>

<style>
  .form {
    gap: 12px;
  }
  .who {
    margin: 0;
    flex-wrap: wrap;
    gap: 4px 14px;
  }
  .field {
    gap: 6px;
  }
  .label {
    font: var(--text-label);
  }
  .times {
    align-items: flex-start;
  }
  .narrow {
    width: 160px;
    min-width: 0;
  }
  .narrow .tn-input {
    width: 100%;
    min-width: 0;
  }
  .failed {
    color: var(--danger);
  }
  .tn-alert {
    max-width: none;
    align-items: center;
  }
  .icon {
    width: 18px;
    height: 18px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.75;
    stroke-linecap: round;
    stroke-linejoin: round;
    flex: none;
    margin: 0;
  }
</style>
