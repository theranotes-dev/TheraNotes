<!--
  調整一位個案要顯示的欄位（畫布 A155），由個案頁的「調整欄位」與右鍵選單開啟。
  只影響這位個案；取消勾選不會刪除內容。與設定的「表單欄位」不同的選項標上圓點。
-->
<script lang="ts">
  import './case.css';
  import { invoke } from '@tauri-apps/api/core';
  import { t } from '#lib/i18n/index.svelte.ts';
  import { notifyCasesChanged } from '#lib/navigation.ts';
  import {
    FIELD_GROUPS,
    isOn,
    withOption,
    type FieldOption,
    type Visibility
  } from '#lib/settings/formFields.ts';
  import type { Case } from '#lib/types.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import { showProblem } from '#lib/ui/toast.svelte.ts';
  import { showUndoable } from '#lib/ui/undo.ts';
  import type { Attachment } from './attachments.ts';
  import {
    choicesFrom,
    isFilled,
    loadFieldSettings,
    withChoices,
    type FieldChoices
  } from './caseFields.ts';

  type Props = { open: boolean; caseId: number; name: string };
  let { open = $bindable(), caseId, name }: Props = $props();

  let defaults = $state.raw<Visibility | null>(null);
  let current = $state.raw<Visibility>({});
  let saved: FieldChoices = {};
  let item = $state.raw<Case | null>(null);
  let files = $state(0);
  let failed = $state('');
  let busy = $state(false);

  $effect(() => {
    if (open) void load(caseId);
  });

  async function load(id: number) {
    defaults = null;
    failed = '';
    try {
      const [settings, details, attachments] = await Promise.all([
        loadFieldSettings(id),
        invoke<Case>('get_case_details', { id }),
        invoke<Attachment[]>('list_case_attachments', { caseId: id })
      ]);
      // 讀取期間換成另一位個案
      if (id !== caseId) return;
      saved = settings.choices;
      item = details;
      files = attachments.length;
      current = withChoices(settings.defaults, saved);
      defaults = settings.defaults;
    } catch (error) {
      console.error('讀取個案的欄位設定失敗:', error);
      failed = t('fieldChooser.loadFailed');
    }
  }

  const differs = (option: FieldOption) =>
    !!defaults && !option.required && isOn(option, defaults) !== isOn(option, current);
  const changedFromDefaults = $derived(
    !!defaults && Object.keys(choicesFrom(defaults, current)).length > 0
  );

  async function store(id: number, choices: FieldChoices) {
    await invoke('save_case_field_choices', { caseId: id, choices });
    notifyCasesChanged();
  }

  async function save() {
    if (busy || !defaults) return;
    const id = caseId;
    const before = saved;
    const next = choicesFrom(defaults, current);
    const same =
      Object.keys(next).length === Object.keys(before).length &&
      Object.entries(next).every(([field, shown]) => before[field] === shown);
    if (same) {
      open = false;
      return;
    }
    busy = true;
    failed = '';
    try {
      await store(id, next);
      open = false;
      showUndoable(t('fieldChooser.saved', { name }), async () => {
        try {
          await store(id, before);
          return true;
        } catch (error) {
          console.error('復原個案的欄位設定失敗:', error);
          showProblem(t('common.undoFailed'), t('common.tryAgainLater'));
          return false;
        }
      });
    } catch (error) {
      console.error('儲存個案的欄位設定失敗:', error);
      failed = t('common.tryAgainLater');
    } finally {
      busy = false;
    }
  }
</script>

<Dialog bind:open title={t('fieldChooser.title', { name })} width={720} dismissible={!busy}>
  <div class="cp-col content">
    <p class="cp-cap">{t('fieldChooser.body')}</p>
    {#if defaults && item}
      <div class="cp-col groups">
        {#each FIELD_GROUPS as group (group.id)}
          <div class="cp-row group" role="group" aria-label={t(group.title)}>
            <b>{t(group.title)}</b>
            <div class="options">
              {#each group.options as option (option.id)}
                <label class={['tn-check', option.required && 'locked']}>
                  <input
                    type="checkbox"
                    checked={isOn(option, current)}
                    disabled={option.required}
                    onchange={(event) =>
                      (current = withOption(current, option, event.currentTarget.checked))}
                  />
                  <span class="name">
                    {t(option.label)}
                    {#if differs(option)}
                      <span
                        class="dot"
                        role="img"
                        aria-label={t('fieldChooser.differs')}
                        title={t('fieldChooser.differs')}
                      ></span>
                    {/if}
                    {#if !isOn(option, current) && isFilled(option, item, files)}
                      <span class="tn-tag filled">{t('fieldChooser.filled')}</span>
                    {/if}
                  </span>
                </label>
              {/each}
            </div>
          </div>
        {/each}
      </div>
      <p class="cp-row cp-cap legend">
        <span class="dot" aria-hidden="true"></span>{t('fieldChooser.legend')}
      </p>
    {:else if !failed}
      <div class="waiting"><Loader label={t('fieldChooser.loading')} /></div>
    {/if}
    {#if failed}
      <Alert tone="danger" title={t('fieldChooser.failed')}>{failed}</Alert>
    {/if}
  </div>
  {#snippet actions()}
    <Button
      variant="ghost"
      disabled={busy || !changedFromDefaults}
      onclick={() => defaults && (current = defaults)}
    >
      {t('fieldChooser.reset')}
    </Button>
    <span class="cp-sp"></span>
    <Button onclick={() => (open = false)} disabled={busy}>{t('common.cancel')}</Button>
    <Button variant="primary" disabled={busy || !defaults} onclick={() => void save()}>
      {t('common.save')}
    </Button>
  {/snippet}
</Dialog>

<style>
  .content {
    gap: 12px;
  }
  .groups {
    max-height: calc(100vh - 320px);
    min-height: 160px;
    overflow-y: auto;
  }
  .group {
    align-items: flex-start;
    padding: 11px 0;
  }
  .group + .group {
    border-top: 1px solid var(--line);
  }
  .group b {
    width: 104px;
    flex: none;
    font-size: 14px;
    color: var(--ink);
  }
  .options {
    display: flex;
    flex: 1;
    flex-wrap: wrap;
    gap: 8px 18px;
  }
  .options .tn-check {
    font-size: 14px;
  }
  .locked {
    opacity: 0.55;
  }
  .name {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .dot {
    width: 7px;
    height: 7px;
    flex: none;
    border-radius: 50%;
    background: var(--brand);
  }
  .filled {
    font-size: 12px;
  }
  .legend {
    gap: 6px;
  }
  .waiting {
    display: grid;
    place-content: center;
    min-height: 240px;
  }
</style>
