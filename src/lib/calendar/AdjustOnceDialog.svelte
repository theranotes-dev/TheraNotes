<!--
  重複的行程只調整其中一次的時間。拖曳後選「僅這一次」（RepeatScopeDialog）的另一種做法，
  不使用滑鼠也能完成。
-->
<script lang="ts">
  import { t } from '#lib/i18n/index.svelte.ts';
  import { minutesOfDay } from '#lib/today/schedule.ts';
  import Button from '#lib/ui/Button.svelte';
  import DateField from '#lib/ui/DateField.svelte';
  import { firstInvalidDate } from '#lib/ui/dateGrid.ts';
  import Dialog from '#lib/ui/Dialog.svelte';
  import TextField from '#lib/ui/TextField.svelte';
  import '#lib/case/case.css';
  import type { EventSlot } from './repeat.ts';

  type Props = {
    title: string;
    rule: 'weekly' | 'monthly';
    /** 這一次目前的時間 */
    slot: EventSlot;
    /** 寫不進去時回傳 false */
    onapply: (slot: EventSlot) => Promise<boolean>;
    onclose: () => void;
  };
  let { title, rule, slot, onapply, onclose }: Props = $props();

  const uid = $props.id();
  let open = $state(true);
  // svelte-ignore state_referenced_locally
  let { date, start, end } = $state({ ...slot });
  let errors = $state<{ date?: string; time?: string; other?: string }>({});
  let saving = $state(false);

  function close() {
    open = false;
    onclose();
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (saving) return;
    const unreadable = firstInvalidDate(event.currentTarget as HTMLFormElement);
    if (unreadable) {
      unreadable.focus();
      return;
    }
    const next: typeof errors = {};
    if (!/^\d{4}-\d{2}-\d{2}$/.test(date)) next.date = t('event.error.date');
    const from = minutesOfDay(start);
    const to = minutesOfDay(end);
    if (from === null || to === null || to <= from) next.time = t('event.error.time');
    errors = next;
    if (next.date || next.time) return;
    saving = true;
    const saved = await onapply({ date, start, end });
    saving = false;
    if (saved) close();
    else errors = { other: t('calendar.failed.inDialog') };
  }
</script>

<Dialog bind:open title={t('adjustOnce.title', { title })} width={420} {onclose}>
  <form id="adjust-{uid}" class="cp-col" onsubmit={submit} novalidate>
    <span class="cp-cap">{t(`calendar.scope.once.${rule}`)}</span>
    <DateField label={t('event.date')} bind:value={date} error={errors.date} />
    <div class="cp-row times">
      <TextField
        type="time"
        label={t('event.start')}
        bind:value={start}
        aria-invalid={errors.time ? 'true' : undefined}
      />
      <TextField
        type="time"
        label={t('event.end')}
        bind:value={end}
        aria-invalid={errors.time ? 'true' : undefined}
      />
    </div>
    {#if errors.time}<span class="tn-hint error" role="alert">{errors.time}</span>{/if}
    {#if errors.other}<span class="tn-hint error" role="alert">{errors.other}</span>{/if}
  </form>
  {#snippet actions()}
    <Button onclick={close}>{t('common.cancel')}</Button>
    <Button variant="primary" type="submit" form="adjust-{uid}" disabled={saving}>
      {t('calendar.scope.apply')}
    </Button>
  {/snippet}
</Dialog>

<style>
  form {
    gap: 14px;
  }
  /* 設計系統的欄位預設 320px 寬，這裡要填滿整個視窗 */
  form :global(.tn-field) {
    width: auto;
  }
  form :global(.tn-input) {
    width: 100%;
    min-width: 0;
  }
  .times {
    align-items: flex-start;
  }
  .times :global(.tn-field) {
    flex: 1 1 150px;
    min-width: 0;
  }
  .error {
    color: var(--danger);
    margin-top: -8px;
  }
</style>
