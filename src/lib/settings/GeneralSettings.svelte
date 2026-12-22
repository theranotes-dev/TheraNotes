<!--
  設定「一般」（畫布 A15）：開啟程式後的頁面、待補紀錄提醒、晤談與紀錄、資料庫位置、導覽教學。
  改了就存，沒有「儲存」按鈕；存不了時在上方說明，畫面上的值維持原本的設定。
  畫布上的「閒置後自動鎖定」與「關閉視窗時一併鎖定」等程式有鎖定功能後才放。
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { errorText } from '#lib/errors.ts';
  import { t, type MessageKey } from '#lib/i18n/index.svelte.ts';
  import {
    generalPreferences,
    HIDE_HOURS_RANGE,
    loadGeneralPreferences,
    loadSchedulePreferences,
    PENDING_DAYS_RANGE,
    saveGeneralPreferences,
    saveSchedulePreferences,
    schedulePreferences,
    SESSION_MINUTES_RANGE,
    type GeneralPreferences,
    type SchedulePreferences,
    type StartPage
  } from '#lib/preferences.svelte.ts';
  import { startTour } from '#lib/tour/tour.svelte.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import '#lib/case/case.css';
  import MoveDatabaseDialog from './MoveDatabaseDialog.svelte';
  import SettingRow from './SettingRow.svelte';
  import SettingsPane from './SettingsPane.svelte';

  const START_PAGES: StartPage[] = ['today', 'cases', 'last'];
  const uid = $props.id();

  let failed = $state('');
  let databasePath = $state('');
  let moving = $state(false);

  // 數字欄位先存使用者打的字，離開欄位或按 Enter 時才檢查並儲存
  let hideHours = $state(String(generalPreferences.hideHours));
  let minutes = $state(String(schedulePreferences.sessionMinutes));
  let days = $state(String(schedulePreferences.pendingDays));

  onMount(async () => {
    const [general, schedule] = await Promise.all([
      loadGeneralPreferences(),
      loadSchedulePreferences()
    ]);
    hideHours = String(general.hideHours);
    minutes = String(schedule.sessionMinutes);
    days = String(schedule.pendingDays);
    await loadDatabasePath();
  });

  async function loadDatabasePath() {
    try {
      databasePath = (await invoke<{ path: string }>('database_location')).path;
    } catch (error) {
      console.error('讀取資料庫位置失敗:', error);
    }
  }

  /** 範圍內的整數才算有效；無效時回傳 null */
  function parse(text: string, range: { min: number; max: number }): number | null {
    if (!/^\d+$/.test(text.trim())) return null;
    const value = Number(text.trim());
    return value >= range.min && value <= range.max ? value : null;
  }

  let hideHoursValue = $derived(parse(hideHours, HIDE_HOURS_RANGE));
  let minutesValue = $derived(parse(minutes, SESSION_MINUTES_RANGE));
  let daysValue = $derived(parse(days, PENDING_DAYS_RANGE));

  async function saveGeneral(changes: Partial<GeneralPreferences>): Promise<boolean> {
    failed = '';
    try {
      const saved = await saveGeneralPreferences(changes);
      hideHours = String(saved.hideHours);
      return true;
    } catch (error) {
      console.error('儲存一般設定失敗:', error);
      failed = errorText(error);
      return false;
    }
  }

  async function saveSchedule(changes: Partial<SchedulePreferences>) {
    failed = '';
    try {
      const saved = await saveSchedulePreferences({ ...schedulePreferences, ...changes });
      minutes = String(saved.sessionMinutes);
      days = String(saved.pendingDays);
    } catch (error) {
      console.error('儲存晤談設定失敗:', error);
      failed = errorText(error);
    }
  }

  /** 勾選框存不了時，把勾選狀態放回原本的設定 */
  async function toggle(event: Event, key: 'showHideButton') {
    const input = event.currentTarget as HTMLInputElement;
    if (!(await saveGeneral({ [key]: input.checked }))) input.checked = generalPreferences[key];
  }

  async function chooseHideMode(event: Event, forever: boolean) {
    const input = event.currentTarget as HTMLInputElement;
    if (!(await saveGeneral({ hideForever: forever }))) {
      input.checked = generalPreferences.hideForever === forever;
    }
  }

  function commitHideHours() {
    if (hideHoursValue !== null && hideHoursValue !== generalPreferences.hideHours) {
      void saveGeneral({ hideHours: hideHoursValue });
    }
  }

  function commitMinutes() {
    if (minutesValue !== null && minutesValue !== schedulePreferences.sessionMinutes) {
      void saveSchedule({ sessionMinutes: minutesValue });
    }
  }

  function commitDays() {
    if (daysValue !== null && daysValue !== schedulePreferences.pendingDays) {
      void saveSchedule({ pendingDays: daysValue });
    }
  }
</script>

<div class="cp-col set-page">
  {#if failed}
    <Alert tone="danger" title={t('settings.failed')} onclose={() => (failed = '')}>
      {failed}
    </Alert>
  {/if}

  <SettingsPane title={t('settings.general.start')}>
    <SettingRow label={t('settings.general.startPage')} labelId="start-page-{uid}">
      <div class="cp-seg" role="group" aria-labelledby="start-page-{uid}">
        {#each START_PAGES as option (option)}
          <button
            type="button"
            aria-pressed={generalPreferences.startPage === option}
            onclick={() => saveGeneral({ startPage: option })}
          >
            {t(`settings.general.startPage.${option}` as MessageKey)}
          </button>
        {/each}
      </div>
    </SettingRow>
  </SettingsPane>

  <SettingsPane title={t('settings.general.pending')}>
    <label class="tn-check tn-switch set-row switch">
      <span>{t('settings.general.hideButton')}</span>
      <input
        type="checkbox"
        checked={generalPreferences.showHideButton}
        onchange={(event) => toggle(event, 'showHideButton')}
      />
    </label>
    <div
      class={['set-row', 'cp-col', 'hide-mode', !generalPreferences.showHideButton && 'off']}
      role="radiogroup"
      aria-labelledby="after-hide-{uid}"
    >
      <span class="cp-lbl" id="after-hide-{uid}">{t('settings.general.afterHide')}</span>
      <div class="cp-row option">
        <label class="tn-check">
          <input
            type="radio"
            name="hide-mode-{uid}"
            class="radio"
            checked={!generalPreferences.hideForever}
            disabled={!generalPreferences.showHideButton}
            onchange={(event) => chooseHideMode(event, false)}
          />
          {t('settings.general.hideFor')}
        </label>
        <input
          class="tn-input number"
          inputmode="numeric"
          autocomplete="off"
          aria-label={t('settings.general.hideHours')}
          disabled={!generalPreferences.showHideButton}
          aria-invalid={hideHoursValue === null ? 'true' : undefined}
          aria-describedby={hideHoursValue === null ? `hide-hours-error-${uid}` : undefined}
          bind:value={hideHours}
          onchange={commitHideHours}
        />
        <span>{t('settings.general.hideForUnit')}</span>
      </div>
      {#if hideHoursValue === null}
        <span class="tn-hint error" id="hide-hours-error-{uid}">
          {t('scheduleSettings.range', HIDE_HOURS_RANGE)}
        </span>
      {/if}
      <label class="tn-check">
        <input
          type="radio"
          name="hide-mode-{uid}"
          class="radio"
          checked={generalPreferences.hideForever}
          disabled={!generalPreferences.showHideButton}
          onchange={(event) => chooseHideMode(event, true)}
        />
        {t('settings.general.hideForever')}
      </label>
      <span class="cp-cap">{t('settings.general.hideForever.help')}</span>
    </div>
  </SettingsPane>

  <SettingsPane title={t('scheduleSettings.title')}>
    <SettingRow
      label={t('scheduleSettings.minutes')}
      hint={minutesValue === null
        ? t('scheduleSettings.range', SESSION_MINUTES_RANGE)
        : t('scheduleSettings.minutes.help')}
      labelFor="session-minutes-{uid}"
    >
      <input
        class="tn-input number"
        id="session-minutes-{uid}"
        inputmode="numeric"
        autocomplete="off"
        aria-invalid={minutesValue === null ? 'true' : undefined}
        bind:value={minutes}
        onchange={commitMinutes}
      />
      <span>{t('settings.unit.minutes')}</span>
    </SettingRow>
    <SettingRow
      label={t('scheduleSettings.days')}
      hint={daysValue === null
        ? t('scheduleSettings.range', PENDING_DAYS_RANGE)
        : t('scheduleSettings.days.help')}
      labelFor="pending-days-{uid}"
    >
      <input
        class="tn-input number"
        id="pending-days-{uid}"
        inputmode="numeric"
        autocomplete="off"
        aria-invalid={daysValue === null ? 'true' : undefined}
        bind:value={days}
        onchange={commitDays}
      />
      <span>{t('settings.unit.days')}</span>
    </SettingRow>
  </SettingsPane>

  <SettingsPane title={t('settings.general.database')}>
    <div class="cp-row">
      <span class="cp-mono path">{databasePath}</span>
      <Button onclick={() => (moving = true)} disabled={!databasePath}>
        {t('settings.general.database.change')}
      </Button>
    </div>
    <span class="cp-cap">{t('settings.general.database.help')}</span>
  </SettingsPane>

  <SettingsPane title={t('settings.general.tour')}>
    <div class="cp-row">
      <span class="cp-cap grow">{t('settings.general.tour.help')}</span>
      <Button onclick={startTour}>{t('settings.general.tour.start')}</Button>
    </div>
  </SettingsPane>
</div>

<MoveDatabaseDialog bind:open={moving} currentPath={databasePath} />

<style>
  .set-page {
    gap: 16px;
  }
  .switch {
    justify-content: space-between;
    font-size: 14px;
  }
  .hide-mode {
    gap: 12px;
  }
  /* 不顯示「隱藏」按鈕時，這些選項用不到 */
  .hide-mode.off {
    opacity: 0.55;
  }
  .option {
    gap: 8px;
    font-size: 15px;
  }
  .radio {
    border-radius: 50%;
  }
  .number {
    width: 64px;
    height: 32px;
    text-align: center;
    font-family: var(--font-mono);
  }
  .error {
    color: var(--danger);
  }
  .path {
    flex: 1;
    min-width: 0;
    color: var(--ink);
    word-break: break-all;
  }
  .grow {
    flex: 1;
  }
</style>
