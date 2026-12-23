<!--
  新增行程（畫布 A4），也用來編輯既有的行程。重複的行程一次改整個系列，
  只改其中一次時由這裡開啟 AdjustOnceDialog；
  單獨調整過的那一次（拖曳後選「僅這一次」）說明改到什麼時候，並可還原。
  畫布上「也寫入 Google 行事曆」那一區等外部行事曆連結做好才放。
-->
<script lang="ts">
  import { t, type MessageKey } from '#lib/i18n/index.svelte.ts';
  import { minutesOfDay } from '#lib/today/schedule.ts';
  import Button from '#lib/ui/Button.svelte';
  import DateField from '#lib/ui/DateField.svelte';
  import { firstInvalidDate } from '#lib/ui/dateGrid.ts';
  import Dialog from '#lib/ui/Dialog.svelte';
  import '#lib/case/case.css';
  import TextField from '#lib/ui/TextField.svelte';
  import { EVENT_TITLE_MAX, eventErrorText, type EventInput } from './calendarData.ts';
  import { realignExceptions } from './repeat.ts';
  import type { CalendarEvent, RepeatRule } from './week.ts';

  type Props = {
    open?: boolean;
    /** 要編輯的行程；新增時是 null */
    event: CalendarEvent | null;
    /** 新增時預設的內容 */
    defaults: { title: string; notes: string; date: string; start: string; end: string };
    /** 點選的這一次單獨改到什麼時候；沒有調整過時是 null */
    adjustedTo?: string | null;
    /** 回傳後端的錯誤代碼（或其他錯誤）；成功時回傳 null */
    onsave: (input: EventInput) => Promise<unknown>;
    ondelete: (event: CalendarEvent) => void;
    /** 只調整點選的這一次 */
    onadjust?: () => void;
    onrestore?: () => void;
  };

  let {
    open = $bindable(false),
    event,
    defaults,
    adjustedTo = null,
    onsave,
    ondelete,
    onadjust,
    onrestore
  }: Props = $props();

  const REPEATS: RepeatRule[] = ['none', 'weekly', 'monthly'];

  let title = $state('');
  let date = $state('');
  let start = $state('');
  let end = $state('');
  let repeat = $state<RepeatRule>('none');
  let notes = $state('');
  let errors = $state<{ title?: string; date?: string; time?: string; other?: string }>({});
  let saving = $state(false);
  const uid = $props.id();

  $effect(() => {
    if (!open) return;
    title = event?.title ?? defaults.title;
    date = event?.event_date ?? defaults.date;
    start = event?.start_time ?? defaults.start;
    end = event?.end_time ?? defaults.end;
    repeat = event?.repeat_rule ?? 'none';
    notes = event ? (event.notes ?? '') : defaults.notes;
    errors = {};
    saving = false;
  });

  function check(): typeof errors {
    const next: typeof errors = {};
    const trimmed = title.trim();
    if (!trimmed) next.title = t('event.error.title');
    else if ([...trimmed].length > EVENT_TITLE_MAX) {
      next.title = t('event.error.titleTooLong', { max: EVENT_TITLE_MAX });
    }
    if (!/^\d{4}-\d{2}-\d{2}$/.test(date)) next.date = t('event.error.date');
    const from = minutesOfDay(start);
    const to = minutesOfDay(end);
    if (from === null || to === null || to <= from) next.time = t('event.error.time');
    return next;
  }

  async function submit(submitEvent: SubmitEvent) {
    submitEvent.preventDefault();
    if (saving) return;
    const unreadable = firstInvalidDate(submitEvent.currentTarget as HTMLFormElement);
    if (unreadable) {
      unreadable.focus();
      return;
    }
    errors = check();
    if (errors.title || errors.date || errors.time) return;
    saving = true;
    const series = {
      event_date: date,
      repeat_rule: repeat,
      // 結束重複的日期還沒有欄位，編輯時保留原本的設定
      repeat_until: repeat === 'none' ? null : (event?.repeat_until ?? null)
    };
    const error = await onsave({
      title: title.trim(),
      ...series,
      start_time: start,
      end_time: end,
      notes: notes.trim() || null,
      exceptions: event ? realignExceptions(event, series) : []
    });
    saving = false;
    if (error === null) {
      open = false;
      return;
    }
    const known = eventErrorText(error);
    errors = known ? { [known.field]: known.message } : { other: t('calendar.failed.inDialog') };
  }
</script>

<Dialog bind:open title={event ? t('event.edit') : t('event.new')}>
  <form id="event-{uid}" class="cp-col form" onsubmit={submit} novalidate>
    <TextField label={t('event.title')} bind:value={title} error={errors.title} />
    <div class="cp-row when">
      <DateField class="date" label={t('event.date')} bind:value={date} error={errors.date} />
      <TextField
        class="time"
        type="time"
        label={t('event.start')}
        bind:value={start}
        aria-invalid={errors.time ? 'true' : undefined}
      />
      <TextField
        class="time"
        type="time"
        label={t('event.end')}
        bind:value={end}
        aria-invalid={errors.time ? 'true' : undefined}
      />
    </div>
    {#if errors.time}<span class="tn-hint error" role="alert">{errors.time}</span>{/if}
    <div class="cp-col field">
      <span class="label" id="repeat-{uid}">{t('event.repeat')}</span>
      <div class="cp-seg" role="group" aria-labelledby="repeat-{uid}">
        {#each REPEATS as rule (rule)}
          <button type="button" aria-pressed={repeat === rule} onclick={() => (repeat = rule)}>
            {t(`event.repeat.${rule}` as MessageKey)}
          </button>
        {/each}
      </div>
      {#if event && event.repeat_rule !== 'none'}
        <span class="cp-cap">
          {t('event.repeatNote')}
          <button type="button" class="cp-link" onclick={onadjust}>{t('event.adjustOnce')}</button>
        </span>
      {/if}
      {#if event && adjustedTo}
        <span class="cp-cap">
          {t('event.adjusted', { slot: adjustedTo })}
          <button type="button" class="cp-link" onclick={onrestore}>
            {t('calendar.menu.restoreEvent')}
          </button>
        </span>
      {/if}
    </div>
    <div class="tn-field">
      <label class="label" for="notes-{uid}">{t('event.notes')}</label>
      <textarea
        class="tn-input notes"
        id="notes-{uid}"
        placeholder={t('event.notesPlaceholder')}
        bind:value={notes}></textarea>
    </div>
    {#if errors.other}<span class="tn-hint error" role="alert">{errors.other}</span>{/if}
  </form>
  {#snippet actions()}
    {#if event}
      <Button variant="ghost" class="remove" onclick={() => event && ondelete(event)}>
        {t('event.delete')}
      </Button>
    {/if}
    <Button onclick={() => (open = false)}>{t('common.cancel')}</Button>
    <Button variant="primary" type="submit" form="event-{uid}" disabled={saving}>
      {event ? t('event.save') : t('event.submit')}
    </Button>
  {/snippet}
</Dialog>

<style>
  .form {
    gap: 14px;
  }
  /* 設計系統的欄位預設 320px 寬，這裡要填滿整個視窗 */
  .form :global(.tn-field) {
    width: auto;
  }
  .form :global(.tn-input) {
    width: 100%;
    min-width: 0;
  }
  /* Windows 的時間欄位會加上「上午／下午」，三欄並排時看不到時間，所以日期自成一列 */
  .when {
    align-items: flex-start;
    flex-wrap: wrap;
  }
  .when :global(.date) {
    flex: 1 1 100%;
    min-width: 0;
  }
  .when :global(.time) {
    flex: 1 1 150px;
    min-width: 0;
  }
  .field {
    gap: 6px;
  }
  .label {
    font: var(--text-label);
  }
  .notes {
    min-height: 64px;
    padding: 10px 12px;
    line-height: 1.6;
    resize: vertical;
  }
  .error {
    color: var(--danger);
    margin-top: -8px;
  }
  :global(.tn-btn.remove) {
    margin-right: auto;
  }
</style>
