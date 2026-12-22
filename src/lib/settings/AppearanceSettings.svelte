<!--
  設定「外觀與語言」（畫布 A16）：介面縮放、紀錄內文字級、減少動態效果、日期格式。
  縮放、字級與動態效果存在這台電腦（登入前的畫面也套用）；日期格式跟著資料庫。
  畫布上的「主題」等白色與深色主題完成後才放（#86、#93），「介面語言」隨英文介面（#85）加入，
  「每週起始日」另一個 PR 加入。
-->
<script lang="ts">
  import {
    display,
    RECORD_TEXT_SIZES,
    setRecordText,
    setReduceMotion,
    setZoom,
    ZOOM_LEVELS
  } from '#lib/appearance/display.svelte.ts';
  import { DATE_FORMATS, dateDisplay, type DateFormat } from '#lib/i18n/dateFormat.svelte.ts';
  import { formatNumber, formatYmd } from '#lib/i18n/format.ts';
  import { t, type MessageKey } from '#lib/i18n/index.svelte.ts';
  import { saveFormatPreferences } from '#lib/preferences.svelte.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import '#lib/case/case.css';
  import SettingRow from './SettingRow.svelte';
  import SettingsPane from './SettingsPane.svelte';

  const uid = $props.id();
  let failed = $state('');
  // 日期格式的選項用今天的日期示範
  const sample = new Date();

  async function chooseDateFormat(format: DateFormat) {
    failed = '';
    try {
      await saveFormatPreferences({ dateFormat: format });
    } catch (error) {
      console.error('儲存日期格式失敗:', error);
      failed = String(error);
    }
  }
</script>

<div class="cp-col set-page">
  {#if failed}
    <Alert tone="danger" title={t('settings.failed')} onclose={() => (failed = '')}>
      {failed}
    </Alert>
  {/if}

  <SettingsPane title={t('settings.appearance.text')}>
    <SettingRow
      label={t('settings.appearance.zoom')}
      hint={t('settings.appearance.zoom.help')}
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
