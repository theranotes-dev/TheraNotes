<!--
  設定「一般」頁的「晤談與紀錄」區塊：每次晤談的預設長度、待補紀錄的範圍。
  兩項都存在資料庫裡（跟著資料庫走），今日頁與行事曆會用到。
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { t } from '#lib/i18n/index.svelte.ts';
  import {
    loadSchedulePreferences,
    PENDING_DAYS_RANGE,
    saveSchedulePreferences,
    schedulePreferences,
    SESSION_MINUTES_RANGE
  } from '#lib/preferences.svelte.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import TextField from '#lib/ui/TextField.svelte';
  import { showToast } from '#lib/ui/toast.svelte.ts';

  let minutes = $state(String(schedulePreferences.sessionMinutes));
  let days = $state(String(schedulePreferences.pendingDays));
  let saving = $state(false);
  let failed = $state('');

  onMount(async () => {
    const current = await loadSchedulePreferences();
    minutes = String(current.sessionMinutes);
    days = String(current.pendingDays);
  });

  /** 範圍內的整數才算有效；無效時回傳 null */
  function parse(text: string, range: { min: number; max: number }): number | null {
    if (!/^\d+$/.test(text.trim())) return null;
    const value = Number(text.trim());
    return value >= range.min && value <= range.max ? value : null;
  }

  let minutesValue = $derived(parse(minutes, SESSION_MINUTES_RANGE));
  let daysValue = $derived(parse(days, PENDING_DAYS_RANGE));
  let changed = $derived(
    minutesValue !== schedulePreferences.sessionMinutes ||
      daysValue !== schedulePreferences.pendingDays
  );

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (minutesValue === null || daysValue === null || saving) return;
    saving = true;
    failed = '';
    try {
      const saved = await saveSchedulePreferences({
        sessionMinutes: minutesValue,
        pendingDays: daysValue
      });
      minutes = String(saved.sessionMinutes);
      days = String(saved.pendingDays);
      showToast(t('scheduleSettings.saved'));
    } catch (error) {
      console.error('儲存晤談設定失敗:', error);
      failed = String(error);
    } finally {
      saving = false;
    }
  }
</script>

<section class="pane" aria-labelledby="schedule-settings-title">
  <h2 id="schedule-settings-title">{t('scheduleSettings.title')}</h2>
  <form onsubmit={save}>
    <TextField
      label={t('scheduleSettings.minutes')}
      bind:value={minutes}
      inputmode="numeric"
      autocomplete="off"
      hint={t('scheduleSettings.minutes.help')}
      error={minutesValue === null ? t('scheduleSettings.range', SESSION_MINUTES_RANGE) : ''}
    />
    <TextField
      label={t('scheduleSettings.days')}
      bind:value={days}
      inputmode="numeric"
      autocomplete="off"
      hint={t('scheduleSettings.days.help')}
      error={daysValue === null ? t('scheduleSettings.range', PENDING_DAYS_RANGE) : ''}
    />
    {#if failed}
      <Alert tone="danger" title={t('scheduleSettings.failed')}>{failed}</Alert>
    {/if}
    <div>
      <Button
        variant="primary"
        type="submit"
        disabled={!changed || minutesValue === null || daysValue === null || saving}
      >
        {t('scheduleSettings.save')}
      </Button>
    </div>
  </form>
</section>

<style>
  .pane {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 20px 24px;
    margin-bottom: 24px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius-lg);
  }
  h2 {
    margin: 0;
    font: var(--text-h3);
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  /* 數字欄位不需要撐滿整個面板 */
  form :global(.tn-field) {
    width: 100%;
    max-width: 420px;
  }
</style>
