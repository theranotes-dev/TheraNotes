<!--
  設定「表單欄位」（畫布 A18）：哪些欄位顯示在個案表單與個案頁。勾選後立即儲存。
  快速套用、全選、取消全選與恢復預設會一次改掉許多欄位，操作訊息附「復原」。
-->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onMount } from 'svelte';
  import { errorText } from '#lib/errors.ts';
  import { t } from '#lib/i18n/index.svelte.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import { dismissToast, showToast } from '#lib/ui/toast.svelte.ts';
  import '#lib/case/case.css';
  import {
    allOff,
    allOn,
    countOn,
    FIELD_GROUPS,
    isOn,
    matchingPreset,
    PRESET_IDS,
    PRESETS,
    sameChoices,
    withOnly,
    withOption,
    type FieldOption,
    type PresetId,
    type Visibility
  } from './formFields.ts';
  import SettingsPane from './SettingsPane.svelte';

  const uid = $props.id();
  let settings = $state.raw<Visibility | null>(null);
  /** 最後一次確定存好的設定，存不了時回到這裡 */
  let stored: Visibility | null = null;
  let failed = $state('');
  let loadFailed = $state('');
  let preset = $derived(settings ? matchingPreset(settings) : null);

  onMount(async () => {
    try {
      settings = stored = await invoke<Visibility>('get_field_visibility_settings');
    } catch (error) {
      console.error('讀取表單欄位設定失敗:', error);
      loadFailed = errorText(error);
    }
  });

  // 連續勾選時依序存入，最後的結果才會是畫面上的樣子
  let queue: Promise<unknown> = Promise.resolve();

  /** 先照新的設定顯示再存入；存不了就回到最後一次存好的設定 */
  function save(next: Visibility): Promise<boolean> {
    settings = next;
    failed = '';
    const result = queue.then(async () => {
      try {
        await invoke('save_field_visibility_settings', { settings: next });
        stored = next;
        return true;
      } catch (error) {
        console.error('儲存表單欄位設定失敗:', error);
        failed = errorText(error);
        // 後面還有新的變更時不動畫面，由後面那次決定
        if (settings === next) settings = stored;
        return false;
      }
    });
    queue = result;
    return result;
  }

  let undoToast: number | null = null;

  async function toggle(input: HTMLInputElement, item: FieldOption) {
    if (!settings) return;
    // 「復原」會寫回整份舊設定，之後又另外勾選時就收起，免得蓋掉這次的勾選
    if (undoToast !== null) dismissToast(undoToast);
    undoToast = null;
    await save(withOption(settings, item, input.checked));
    if (settings) input.checked = isOn(item, settings);
  }

  function offerUndo(message: string, previous: Visibility) {
    undoToast = showToast(message, {
      action: { label: t('common.undo'), run: () => void save(previous) }
    });
  }

  /** 一次改掉許多欄位：成功後說明做了什麼，並可復原。沒有任何改變時不做事 */
  async function replaceAll(next: Visibility, message: string) {
    const previous = settings;
    if (!previous || sameChoices(previous, next)) return;
    if (await save(next)) offerUndo(message, previous);
  }

  function applyPreset(id: PresetId) {
    if (!settings) return;
    void replaceAll(
      withOnly(settings, PRESETS[id]),
      t('settings.form.applied', { name: t(`settings.form.preset.${id}`) })
    );
  }

  async function reset() {
    const previous = settings;
    if (!previous) return;
    failed = '';
    try {
      await queue;
      settings = stored = await invoke<Visibility>('reset_field_visibility_to_defaults');
      if (!sameChoices(previous, stored)) offerUndo(t('settings.form.resetDone'), previous);
    } catch (error) {
      console.error('恢復表單欄位預設失敗:', error);
      failed = errorText(error);
    }
  }
</script>

<div class="cp-col set-page">
  {#if failed}
    <Alert tone="danger" title={t('settings.failed')} onclose={() => (failed = '')}>
      {failed}
    </Alert>
  {/if}
  {#if loadFailed}
    <Alert tone="danger" title={t('settings.form.loadFailed')}>{loadFailed}</Alert>
  {/if}

  {#if settings}
    {@const current = settings}
    <SettingsPane title={t('settings.section.form')} hint={t('settings.form.help')}>
      {#snippet actions()}
        <Button
          variant="ghost"
          onclick={() => void replaceAll(allOn(current), t('settings.form.allOnDone'))}
        >
          {t('settings.form.allOn')}
        </Button>
        <Button
          variant="ghost"
          onclick={() => void replaceAll(allOff(current), t('settings.form.allOffDone'))}
        >
          {t('settings.form.allOff')}
        </Button>
        <Button onclick={() => void reset()}>{t('settings.form.reset')}</Button>
      {/snippet}

      <div class="cp-row presets" role="group" aria-labelledby="presets-{uid}">
        <span class="cp-cap" id="presets-{uid}">{t('settings.form.presets')}</span>
        {#each PRESET_IDS as id (id)}
          <button
            type="button"
            class="preset"
            aria-pressed={preset === id}
            onclick={() => applyPreset(id)}
          >
            {t(`settings.form.preset.${id}`)}
          </button>
        {/each}
      </div>

      <div class="field-groups">
        {#each FIELD_GROUPS as group (group.id)}
          <div class="field-group" role="group" aria-labelledby="group-{group.id}-{uid}">
            <div class="cp-col side">
              <b id="group-{group.id}-{uid}">{t(group.title)}</b>
              <span class="cp-cap">
                {t('settings.form.count', {
                  shown: countOn(group, current),
                  total: group.options.length
                })}
              </span>
            </div>
            <div class="checks">
              {#each group.options as item (item.id)}
                <label class={['tn-check', item.required && 'required']}>
                  <input
                    type="checkbox"
                    checked={isOn(item, current)}
                    disabled={item.required}
                    onchange={(event) => void toggle(event.currentTarget, item)}
                  />{t(item.label)}
                </label>
              {/each}
            </div>
          </div>
        {/each}
      </div>
    </SettingsPane>
  {/if}
</div>

<style>
  .set-page {
    gap: 16px;
  }
  .presets {
    flex-wrap: wrap;
    gap: 6px;
  }
  /* 與個案清單的狀態篩選相同（畫布的 .chip） */
  .preset {
    font: inherit;
    font-size: 13px;
    font-weight: 500;
    line-height: 26px;
    padding: 0 12px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--line-strong);
    background: var(--surface);
    color: var(--ink);
    cursor: pointer;
    white-space: nowrap;
  }
  .preset[aria-pressed='true'] {
    background: var(--ink);
    border-color: var(--ink);
    color: var(--bg);
  }
  .field-groups {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-top: -8px;
  }
  .field-group {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 12px 0;
  }
  .field-group + .field-group {
    border-top: 1px solid var(--line);
  }
  .side {
    flex: none;
    width: 128px;
    font-size: 14px;
  }
  .checks {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 8px 18px;
  }
  .checks .tn-check {
    font-size: 14px;
  }
  .required {
    opacity: 0.55;
  }
</style>
