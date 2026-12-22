<!--
  設定「外觀與語言」（畫布 A16）：介面縮放、紀錄內文字級、減少動態效果、介面語言、日期格式。
  縮放、字級、動態效果與語言存在這台電腦（登入前的畫面也套用）；日期格式跟著資料庫。
  畫布上的「主題」等白色與深色主題完成後才放（#86、#93）。
  每週起始日也跟著資料庫；換起始日時，若有改到週日或從週日改出的改期，提醒到行事曆確認。
-->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import {
    display,
    RECORD_TEXT_SIZES,
    setRecordText,
    setReduceMotion,
    setZoom,
    ZOOM_LEVELS
  } from '#lib/appearance/display.svelte.ts';
  import { errorText } from '#lib/errors.ts';
  import { DATE_FORMATS, dateDisplay, type DateFormat } from '#lib/i18n/dateFormat.svelte.ts';
  import { formatNumber, formatWeekday, formatYmd } from '#lib/i18n/format.ts';
  import {
    getLocale,
    LOCALE_NAMES,
    LOCALES,
    plural,
    setLocale,
    t,
    type MessageKey
  } from '#lib/i18n/index.svelte.ts';
  import { goToCalendar } from '#lib/navigation.ts';
  import { saveFormatPreferences, type WeekStartName } from '#lib/preferences.svelte.ts';
  import { addDays, crossesSunday, toYmd } from '#lib/today/schedule.ts';
  import type { Appointment } from '#lib/types.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import '#lib/case/case.css';
  import { shortcutKeys } from '#lib/shortcuts.ts';
  import SettingRow from './SettingRow.svelte';
  import SettingsPane from './SettingsPane.svelte';

  const uid = $props.id();
  let failed = $state('');
  /** 換了每週起始日後，需要到行事曆確認的改期筆數 */
  let toCheck = $state(0);
  // 日期格式的選項用今天的日期示範
  const sample = new Date();
  // 2026-01-05 是週一、2026-01-04 是週日
  const WEEK_STARTS: { value: WeekStartName; day: Date }[] = [
    { value: 'monday', day: new Date(2026, 0, 5) },
    { value: 'sunday', day: new Date(2026, 0, 4) }
  ];

  async function chooseDateFormat(format: DateFormat) {
    failed = '';
    try {
      await saveFormatPreferences({ dateFormat: format });
    } catch (error) {
      console.error('儲存日期格式失敗:', error);
      failed = errorText(error);
    }
  }

  async function chooseWeekStart(value: WeekStartName) {
    if ((value === 'sunday') === (dateDisplay.weekStart === 0)) return;
    failed = '';
    try {
      await saveFormatPreferences({ weekStart: value });
    } catch (error) {
      console.error('儲存每週起始日失敗:', error);
      failed = errorText(error);
      return;
    }
    toCheck = await countCrossingSunday();
  }

  /** 四週前起（含之後所有）改到週日或從週日改出的改期 */
  async function countCrossingSunday(): Promise<number> {
    try {
      const appointments = await invoke<Appointment[]>('list_appointments_by_date_range', {
        startDate: toYmd(addDays(new Date(), -28)),
        endDate: '9999-12-31'
      });
      return appointments.filter(crossesSunday).length;
    } catch (error) {
      console.error('檢查改期失敗:', error);
      return 0;
    }
  }
</script>

<div class="cp-col set-page">
  {#if failed}
    <Alert tone="danger" title={t('settings.failed')} onclose={() => (failed = '')}>
      {failed}
    </Alert>
  {/if}

  {#if toCheck > 0}
    <Alert
      title={plural('settings.appearance.weekStart.check', toCheck)}
      onclose={() => (toCheck = 0)}
    >
      {t('settings.appearance.weekStart.checkBody')}
      {#snippet actions()}
        <Button onclick={() => goToCalendar()}>{t('today.openCalendar')}</Button>
      {/snippet}
    </Alert>
  {/if}

  <SettingsPane title={t('settings.appearance.text')}>
    <SettingRow
      label={t('settings.appearance.zoom')}
      hint={t('settings.appearance.zoom.help', { key: shortcutKeys('zoom')[0] })}
      labelId="zoom-{uid}"
    >
      <div class="cp-seg" role="group" aria-labelledby="zoom-{uid}">
        {#each ZOOM_LEVELS as level (level)}
          <button
            type="button"
            aria-pressed={display.zoom === level}
            onclick={() => setZoom(level)}
          >
            {formatNumber(level, { style: 'percent' })}
          </button>
        {/each}
      </div>
    </SettingRow>
    <SettingRow
      label={t('settings.appearance.recordText')}
      hint={t('settings.appearance.recordText.help')}
      labelId="record-text-{uid}"
    >
      <div class="cp-seg" role="group" aria-labelledby="record-text-{uid}">
        {#each RECORD_TEXT_SIZES as size (size)}
          <button
            type="button"
            aria-pressed={display.recordText === size}
            onclick={() => setRecordText(size)}
          >
            {t(`settings.appearance.recordText.${size}` as MessageKey)}
          </button>
        {/each}
      </div>
    </SettingRow>
    <label class="tn-check tn-switch set-row switch">
      <span class="cp-col">
        <span>{t('settings.appearance.reduceMotion')}</span>
        <span class="cp-cap">{t('settings.appearance.reduceMotion.help')}</span>
      </span>
      <input
        type="checkbox"
        checked={display.reduceMotion}
        onchange={(event) => setReduceMotion(event.currentTarget.checked)}
      />
    </label>
  </SettingsPane>

  <SettingsPane title={t('settings.appearance.format')}>
    <SettingRow label={t('settings.appearance.language')} labelId="language-{uid}">
      <div class="cp-seg" role="group" aria-labelledby="language-{uid}">
        {#each LOCALES as locale (locale)}
          <button
            type="button"
            lang={locale}
            aria-pressed={getLocale() === locale}
            onclick={() => setLocale(locale)}
          >
            {LOCALE_NAMES[locale]}
          </button>
        {/each}
      </div>
    </SettingRow>
    <SettingRow label={t('settings.appearance.dateFormat')} labelId="date-format-{uid}">
      <div class="cp-seg" role="group" aria-labelledby="date-format-{uid}">
        {#each DATE_FORMATS as format (format)}
          <button
            type="button"
            aria-pressed={dateDisplay.format === format}
            onclick={() => chooseDateFormat(format)}
          >
            {formatYmd(sample, format)}
          </button>
        {/each}
      </div>
    </SettingRow>
    <SettingRow label={t('settings.appearance.weekStart')} labelId="week-start-{uid}">
      <div class="cp-seg" role="group" aria-labelledby="week-start-{uid}">
        {#each WEEK_STARTS as option (option.value)}
          <button
            type="button"
            aria-pressed={(option.value === 'sunday') === (dateDisplay.weekStart === 0)}
            onclick={() => chooseWeekStart(option.value)}
          >
            {formatWeekday(option.day)}
          </button>
        {/each}
      </div>
    </SettingRow>
  </SettingsPane>
</div>

<style>
  .set-page {
    gap: 16px;
  }
  .switch {
    justify-content: space-between;
    font-size: 14px;
  }
</style>
