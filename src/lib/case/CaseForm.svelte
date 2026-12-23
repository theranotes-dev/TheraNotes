<!--
  新增與編輯個案（畫布 A7、A41）。
  左邊是欄位分類，右邊是各分類的欄位，下方固定一列顯示草稿狀態與儲存按鈕。
  只顯示設定的表單欄位頁中啟用的欄位；沒有顯示的欄位保留原值。
  附件在個案頁的附件分頁加入；表單裡只有家庭圖是檔案，儲存時才存入。
-->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { resolve } from '$app/paths';
  import { onDestroy, onMount, tick } from 'svelte';
  import { scrollBehavior } from '#lib/appearance/display.svelte.ts';
  import { errorText } from '#lib/errors.ts';
  import DateField from '#lib/ui/DateField.svelte';
  import { firstInvalidDate } from '#lib/ui/dateGrid.ts';
  import { createDraft, type Draft } from '#lib/drafts.ts';
  import { formatList, formatWeekday, formatWeekdayBrief, formatYmd } from '#lib/i18n/format.ts';
  import { t, type MessageKey } from '#lib/i18n/index.svelte.ts';
  import { goToCases, notifyCasesChanged, openCase } from '#lib/navigation.ts';
  import { loadSchedulePreferences, schedulePreferences } from '#lib/preferences.svelte.ts';
  import { isFortnightly, toYmd, weekdaysInOrder } from '#lib/today/schedule.ts';
  import type { Case } from '#lib/types.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import { dismissProblem, showProblem, showToast } from '#lib/ui/toast.svelte.ts';
  import AttachmentField from './AttachmentField.svelte';
  import { addAttachment, attachmentErrorText, type NewFile } from './attachments.ts';
  import {
    clientIdTaken,
    controlOf,
    emptyForm,
    FILE_SLOTS,
    followStatus,
    fromCase,
    genderOptions,
    nextSlotDates,
    nextTurn,
    parseDraft,
    serialize,
    serializeDraft,
    slotConflicts,
    suggestClientId,
    toAddArgs,
    toCase,
    visibleSections,
    type CaseFormValues
  } from './caseForm.ts';
  import { optionsOf, valueText } from './values.ts';
  import './case.css';

  /** 有 caseId 是編輯，沒有是新增 */
  let { caseId = null }: { caseId?: number | null } = $props();

  let original = $state<Case | null>(null);
  let others = $state<Case[]>([]);
  let visibility = $state<Record<string, boolean>>({});
  let form = $state<CaseFormValues>(emptyForm(toYmd(new Date())));
  let pending = $state<Record<string, NewFile | null>>(
    Object.fromEntries(FILE_SLOTS.map((slot) => [slot, null]))
  );
  /** 開啟表單時的內容，用來比對有沒有改過 */
  let initial = $state('');
  let draft: Draft | null = null;
  let ready = $state(false);
  let failed = $state('');
  let saving = $state(false);
  let saveError = $state('');
  let errors = $state<{ client_id?: string; name?: string }>({});
  let draftSaved = $state(false);
  /** 草稿寫不進去，要讓使用者知道內容還沒有存下來 */
  let draftFailed = $state(false);
  // 帶入草稿前的內容；有值代表這次開啟時帶入了先前的草稿
  let restoredOver = $state<CaseFormValues | null>(null);
  let left = false;
  /** 這次開啟後送過草稿；改回原本的內容時要捨棄 */
  let unsavedDraft = false;
  let activeSection = $state('basic');

  const uid = $props.id();
  const today = new Date();

  const sections = $derived(visibleSections(visibility));
  const dirty = $derived(ready && serialize(form) !== initial);
  const hasPending = $derived(Object.values(pending).some(Boolean));
  const conflicts = $derived(
    ready
      ? slotConflicts(form, others, schedulePreferences.sessionMinutes, caseId ?? undefined)
      : []
  );

  // 2024-01-01 是星期一，用來取得一到日的寫法；按鈕依每週起始日排列
  let weekdays = $derived(
    weekdaysInOrder().map((day) => ({
      day,
      short: formatWeekdayBrief(new Date(2024, 0, day)),
      long: formatWeekday(new Date(2024, 0, day), 'long')
    }))
  );

  function labelOf(field: string): string {
    const own: Record<string, MessageKey> = {
      client_id: 'caseForm.client_id',
      name: 'caseForm.name',
      identifier_no: 'caseForm.identifier_no',
      recurr_day_of_week: 'caseForm.recurr_day',
      recurr_start_time: 'caseForm.recurr_time',
      is_flexible_time: 'caseForm.flexible',
      is_recorded: 'caseForm.recorded'
    };
    return t(own[field] ?? (`caseField.${field}` as MessageKey));
  }

  function placeholderOf(field: string): string | undefined {
    if (field === 'name') return t('caseForm.name.placeholder');
    if (field === 'case_source') return t('caseForm.case_source.placeholder');
    return undefined;
  }

  function optionLabel(field: string, value: string): string {
    return field === 'gender' && value === '' ? t('caseForm.gender.none') : valueText(field, value);
  }

  function segOptions(field: string): string[] {
    return field === 'gender' ? genderOptions(form.text.gender ?? '') : optionsOf(field);
  }

  /** 下拉選項；目前的值不在清單裡（沒有填，或舊資料的其他寫法）時把它排在最前面，避免開啟表單就改掉原值 */
  function selectOptions(field: string): string[] {
    const options = optionsOf(field);
    const current = form.text[field] ?? '';
    return options.includes(current) ? options : [current, ...options];
  }

  function draftResult(saved: boolean) {
    draftFailed = !saved;
    if (!saved) return;
    draftSaved = true;
    dismissProblem('record.draftFailed');
  }

  async function restoreDraft(start: CaseFormValues) {
    if (!draft) return;
    const saved = await draft.load();
    if (saved === null) return;
    const restored = parseDraft(saved, start);
    if (!restored || serialize(restored) === serialize(start)) {
      await draft.discard();
      return;
    }
    form = restored;
    draftSaved = true;
    unsavedDraft = true;
    // 提示放在下方的狀態列：畫面右下角的操作訊息會蓋住儲存按鈕
    restoredOver = start;
  }

  function discardRestored() {
    if (!restoredOver) return;
    void draft?.discard();
    unsavedDraft = false;
    form = JSON.parse(serialize(restoredOver)) as CaseFormValues;
    draftSaved = false;
    draftFailed = false;
    restoredOver = null;
  }

  async function load() {
    try {
      const [settings, list] = await Promise.all([
        invoke<Record<string, boolean>>('get_field_visibility_settings').catch(() => ({})),
        invoke<Case[]>('list_cases'),
        loadSchedulePreferences().catch(() => null)
      ]);
      visibility = settings;
      others = list;

      let start: CaseFormValues;
      if (caseId !== null) {
        const details = await invoke<Case>('get_case_details', { id: caseId });
        original = details;
        start = fromCase(details);
        draft = createDraft({ kind: 'edit_case', caseId }, draftResult);
      } else {
        const now = new Date();
        start = emptyForm(toYmd(now), suggestClientId(list.length, now));
        draft = createDraft({ kind: 'new_case' }, draftResult);
      }
      initial = serialize(start);
      form = start;
      try {
        await restoreDraft(start);
      } catch (error) {
        console.error('讀取草稿失敗:', error);
      }
      ready = true;
    } catch (error) {
      console.error('讀取個案資料失敗:', error);
      failed = errorText(error);
    }
  }

  /** 從側欄或個案清單直接改了這位個案的狀態：沒有在表單裡動過的話，跟著更新 */
  async function onCasesChanged() {
    if (!ready || !original || left) return;
    try {
      const details = await invoke<Case>('get_case_details', { id: original.id });
      if (left) return;
      const opened = JSON.parse(initial) as CaseFormValues;
      const latest = fromCase(details);
      const { case_status, case_close_date } = details;
      original = { ...original, case_status, case_close_date };
      initial = serialize(followStatus(opened, opened.text, latest));
      form = followStatus(form, opened.text, latest);
      if (restoredOver) restoredOver = followStatus(restoredOver, opened.text, latest);
    } catch (error) {
      console.error('重新讀取個案狀態失敗:', error);
    }
  }

  onMount(() => {
    void load();
    // Ctrl S
    const onSave = () => void save();
    const onChanged = () => void onCasesChanged();
    window.addEventListener('app-save-trigger', onSave);
    window.addEventListener('cases-changed', onChanged);
    return () => {
      window.removeEventListener('app-save-trigger', onSave);
      window.removeEventListener('cases-changed', onChanged);
    };
  });

  // 離開時把還沒寫入的草稿寫進資料庫（已儲存或已取消的不再寫）
  onDestroy(() => {
    if (left) return;
    void draft?.finish().then((saved) => {
      if (!saved)
        showProblem(t('record.draftFailed'), t('record.draftFailed.left'), 'record.draftFailed');
    });
  });

  // 自動儲存草稿；改回原本的內容時不留草稿
  $effect(() => {
    const content = serialize(form);
    if (!ready || !draft || left) return;
    if (content !== initial) {
      draft.save(serializeDraft(form, JSON.parse(initial) as CaseFormValues));
      unsavedDraft = true;
    } else if (unsavedDraft) {
      unsavedDraft = false;
      draftSaved = false;
      draftFailed = false;
      void draft.discard();
    }
  });

  function validate(): boolean {
    const next: typeof errors = {};
    if (!form.client_id.trim()) next.client_id = t('caseForm.error.client_id');
    else if (clientIdTaken(form.client_id, others, caseId ?? undefined)) {
      next.client_id = t('caseForm.error.taken');
    }
    if (!form.name.trim()) next.name = t('caseForm.error.name');
    errors = next;
    return !next.client_id && !next.name;
  }

  async function save() {
    if (!ready || saving) return;
    saveError = '';
    const unreadable = firstInvalidDate(document.querySelector('.form-body'));
    if (unreadable) {
      unreadable.focus();
      return;
    }
    if (!validate()) {
      await tick();
      document.querySelector<HTMLElement>('.form-body [aria-invalid="true"]')?.focus();
      return;
    }
    saving = true;
    try {
      let savedId: number;
      const failedUploads: string[] = [];
      if (original) {
        savedId = original.id;
        // 先存入附件，把參照寫進對應欄位
        for (const slot of FILE_SLOTS) {
          const file = pending[slot];
          if (!file) continue;
          try {
            form.text[slot] = await addAttachment(file, savedId);
          } catch (error) {
            console.error('加入附件失敗:', error);
            saveError = t('common.field', {
              name: labelOf(slot),
              value: attachmentErrorText(error)
            });
            return;
          }
          pending[slot] = null;
        }
        await invoke('update_case', { caseData: toCase(form, original) });
        // 1.x 的行事曆還在聽這個事件
        window.dispatchEvent(new CustomEvent('case-updated', { detail: { caseId: savedId } }));
      } else {
        savedId = await invoke<number>('add_case', toAddArgs(form));
        // 附件要等個案建立後才能存入（附件屬於個案）
        for (const slot of FILE_SLOTS) {
          const file = pending[slot];
          if (!file) continue;
          try {
            await addAttachment(file, savedId, slot);
          } catch (error) {
            console.error('加入附件失敗:', error);
            failedUploads.push(
              t('caseForm.uploadFailed.item', {
                name: labelOf(slot),
                reason: attachmentErrorText(error)
              })
            );
          }
        }
      }
      left = true;
      await draft?.discard();
      dismissProblem('record.draftFailed');
      notifyCasesChanged();
      showToast(t(original ? 'caseForm.updated' : 'caseForm.created'));
      if (failedUploads.length > 0) {
        showProblem(
          t('caseForm.uploadFailed'),
          t('caseForm.uploadFailed.next', { list: formatList(failedUploads) })
        );
      }
      void openCase(savedId);
    } catch (error) {
      console.error('儲存個案資料失敗:', error);
      saveError = errorText(error);
    } finally {
      saving = false;
    }
  }

  async function cancel() {
    left = true;
    await draft?.discard();
    dismissProblem('record.draftFailed');
    if (caseId !== null) void openCase(caseId);
    else void goToCases();
  }

  function goToSection(id: string) {
    activeSection = id;
    document
      .getElementById(`${uid}-${id}`)
      ?.scrollIntoView({ block: 'start', behavior: scrollBehavior() });
  }

  // 捲動時，左邊的分類跟著標示目前看到的那一類
  function onScroll(event: Event) {
    const body = event.currentTarget as HTMLElement;
    const top = body.getBoundingClientRect().top;
    let current = sections[0]?.id ?? 'basic';
    for (const section of sections) {
      const element = document.getElementById(`${uid}-${section.id}`);
      if (element && element.getBoundingClientRect().top - top <= 48) current = section.id;
    }
    activeSection = current;
  }

  function conflictName(other: Case): string {
    return isFortnightly(other)
      ? t('caseForm.conflict.fortnightly', { name: other.name })
      : other.name;
  }

  function slotText(): string {
    const day = weekdays.find((entry) => entry.day === form.recurr_day_of_week);
    return `${day?.long ?? ''} ${(form.text.recurr_start_time ?? '').slice(0, 5)}`.trim();
  }
</script>

<main class="cp-col page">
  {#if failed}
    <div class="pad">
      <Alert tone="danger" title={t('caseForm.loadFailed')}>
        {failed}
        {#snippet actions()}
          <Button onclick={() => void goToCases()}>{t('nav.cases')}</Button>
        {/snippet}
      </Alert>
    </div>
  {:else if !ready}
    <div class="waiting"><Loader label={t('caseForm.loading')} /></div>
  {:else}
    <div class="cp-col head">
      <nav class="cp-crumb" aria-label={t('case.crumb')}>
        <a href={resolve('/cases')}>{t('nav.cases')}</a>
        <span>/</span>
        {#if original}
          <a href={resolve('/cases/[id=integer]', { id: original.id })}>{original.name}</a>
          <span>/</span>
          <b>{t('caseForm.edit.crumb')}</b>
        {:else}
          <b>{t('caseForm.new.title')}</b>
        {/if}
      </nav>
      <div class="cp-row">
        <h1 class="cp-t2">{t(original ? 'caseForm.edit.title' : 'caseForm.new.title')}</h1>
        <span class="cp-sp"></span>
        <span class="cp-cap">{t('caseForm.required')}</span>
      </div>
    </div>

    <div class="split">
      <nav class="cp-col anchors" aria-label={t('caseForm.sections')}>
        {#each sections as section (section.id)}
          <button
            type="button"
            class="anc"
            aria-current={activeSection === section.id ? 'true' : undefined}
            onclick={() => goToSection(section.id)}
          >
            {t(section.title)}
          </button>
        {/each}
        <span class="cp-sp"></span>
        <p class="cp-cap">{t('caseForm.visibilityNote')}</p>
      </nav>

      <form
        class="cp-col form-body"
        novalidate
        onscroll={onScroll}
        onsubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        {#if saveError}
          <Alert tone="danger" title={t('caseForm.failed')}>{saveError}</Alert>
        {/if}
        {#each sections as section (section.id)}
          <section
            class="cp-pane cp-col group"
            id="{uid}-{section.id}"
            aria-labelledby="{uid}-{section.id}-title"
          >
            <h2 class="cp-lbl" id="{uid}-{section.id}-title">{t(section.title)}</h2>
            {#each section.rows as row (row.join())}
              <div class="fields">
                {#each row as field (field)}
                  {@const control = controlOf(field)}
                  {@const fieldId = `${uid}-f-${field}`}
                  {#if field === 'client_id' || field === 'name'}
                    <div
                      class={[
                        'tn-field',
                        field === 'client_id' ? 'narrow' : 'wide',
                        errors[field] && 'tn-field-error'
                      ]}
                    >
                      <label class="label" for={fieldId}>
                        {labelOf(field)}<b class="star" aria-hidden="true"> *</b>
                      </label>
                      <input
                        class={['tn-input', field === 'client_id' && 'mono']}
                        id={fieldId}
                        bind:value={form[field]}
                        required
                        placeholder={placeholderOf(field)}
                        aria-invalid={errors[field] ? 'true' : undefined}
                        aria-describedby={errors[field] ? `${fieldId}-error` : undefined}
                        oninput={() => (errors[field] = undefined)}
                      />
                      {#if errors[field]}
                        <span class="tn-hint" id="{fieldId}-error" role="alert">
                          {errors[field]}
                        </span>
                      {/if}
                    </div>
                  {:else if field === 'recurr_day_of_week'}
                    <div class="tn-field fit">
                      <span class="label" id="{fieldId}-label">{labelOf(field)}</span>
                      <div class="seg" role="group" aria-labelledby="{fieldId}-label">
                        {#each weekdays as entry (entry.day)}
                          <button
                            type="button"
                            aria-pressed={form.recurr_day_of_week === entry.day}
                            aria-label={entry.long}
                            onclick={() =>
                              (form.recurr_day_of_week =
                                form.recurr_day_of_week === entry.day ? null : entry.day)}
                          >
                            {entry.short}
                          </button>
                        {/each}
                      </div>
                    </div>
                  {:else if control === 'seg'}
                    <div class="tn-field fit">
                      <span class="label" id="{fieldId}-label">{labelOf(field)}</span>
                      <div class="seg" role="group" aria-labelledby="{fieldId}-label">
                        {#each segOptions(field) as option (option)}
                          <button
                            type="button"
                            aria-pressed={form.text[field] === option}
                            onclick={() => (form.text[field] = option)}
                          >
                            {optionLabel(field, option)}
                          </button>
                        {/each}
                      </div>
                    </div>
                  {:else if control === 'check'}
                    <label class="tn-check">
                      {#if field === 'is_flexible_time'}
                        <input type="checkbox" bind:checked={form.is_flexible_time} />
                      {:else}
                        <input type="checkbox" bind:checked={form.is_recorded} />
                      {/if}
                      {labelOf(field)}
                    </label>
                  {:else if control === 'select'}
                    <div class="tn-field wide">
                      <label class="label" for={fieldId}>{labelOf(field)}</label>
                      <select class="tn-input" id={fieldId} bind:value={form.text[field]}>
                        {#each selectOptions(field) as option (option)}
                          <option value={option}>{valueText(field, option)}</option>
                        {/each}
                      </select>
                    </div>
                  {:else if control === 'textarea'}
                    <div class="tn-field full">
                      <label class="label" for={fieldId}>{labelOf(field)}</label>
                      <textarea
                        class="tn-input area"
                        id={fieldId}
                        rows={field === 'case_conceptualization' ? 5 : 3}
                        bind:value={form.text[field]}></textarea>
                    </div>
                  {:else if control === 'file'}
                    <div class="full">
                      <AttachmentField
                        id={fieldId}
                        label={labelOf(field)}
                        bind:value={form.text[field]}
                        bind:pending={pending[field]}
                      />
                    </div>
                  {:else if control === 'date'}
                    <DateField
                      class="narrow"
                      id={fieldId}
                      label={labelOf(field)}
                      bind:value={form.text[field]}
                    />
                  {:else}
                    <div class={['tn-field', control === 'time' ? 'tiny' : 'wide']}>
                      <label class="label" for={fieldId}>{labelOf(field)}</label>
                      <input
                        class="tn-input"
                        id={fieldId}
                        type={control === 'text' ? 'text' : control}
                        placeholder={placeholderOf(field)}
                        bind:value={form.text[field]}
                      />
                    </div>
                  {/if}
                {/each}
              </div>
              {#if row.includes('recurr_day_of_week') && form.recurr_day_of_week}
                <div class="fields">
                  <div class="tn-field fit">
                    <span class="label" id="{uid}-repeat">{t('caseForm.repeat')}</span>
                    <div class="seg" role="group" aria-labelledby="{uid}-repeat">
                      {#each [1, 2] as weeks (weeks)}
                        <button
                          type="button"
                          aria-pressed={form.recurr_interval_weeks === weeks}
                          onclick={() => (form.recurr_interval_weeks = weeks)}
                        >
                          {t(
                            weeks === 1 ? 'caseForm.repeat.weekly' : 'caseForm.repeat.fortnightly'
                          )}
                        </button>
                      {/each}
                    </div>
                  </div>
                  {#if form.recurr_interval_weeks === 2}
                    <div class="tn-field fit">
                      <span class="label" id="{uid}-turn">{t('caseForm.nextTurn')}</span>
                      <div class="seg" role="group" aria-labelledby="{uid}-turn">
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
                </div>
              {/if}
            {/each}
            {#if section.id === 'sessions' && conflicts.length > 0}
              <div class="tn-alert tn-alert-warning" role="status">
                <svg viewBox="0 0 24 24" aria-hidden="true">
                  <path d="M12 9v4" /><path d="M12 17h.01" />
                  <path
                    d="M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z"
                  />
                </svg>
                <div>
                  {t(original ? 'caseForm.conflict.edit' : 'caseForm.conflict.new', {
                    slot: slotText(),
                    names: formatList(conflicts.map(conflictName))
                  })}
                </div>
              </div>
            {/if}
          </section>
        {/each}
      </form>
    </div>

    <div class="cp-row foot">
      {#if draftFailed && (!original || dirty)}
        <span class="cp-cap status" role="status">{t('record.draftFailed')}</span>
      {:else if restoredOver}
        <span class="cp-row cp-cap status" role="status">
          <span class="dot"></span>
          {t('record.draftRestored')}
          <button type="button" class="cp-link" onclick={discardRestored}>
            {t('record.draftDiscard')}
          </button>
        </span>
      {:else if original ? dirty || hasPending : draftSaved}
        <span class="cp-row cp-cap status" role="status">
          <span class="dot"></span>
          {#if original}
            {t('caseForm.unsaved')}
          {:else}
            {t(hasPending ? 'caseForm.draftSaved.withoutFile' : 'caseForm.draftSaved')}
          {/if}
        </span>
      {/if}
      <span class="cp-sp"></span>
      <Button onclick={() => void cancel()}>{t('common.cancel')}</Button>
      <Button variant="primary" disabled={saving} onclick={() => void save()}>
        {t(original ? 'caseForm.save' : 'caseForm.create')}
      </Button>
    </div>
  {/if}
</main>

<style>
  .page {
    height: 100vh;
    min-height: 0;
    min-width: 0;
  }
  .pad {
    padding: 24px 32px;
  }
  .waiting {
    display: grid;
    place-content: center;
    min-height: 320px;
  }
  .head {
    padding: 16px 32px;
    gap: 10px;
    border-bottom: 1px solid var(--line);
    flex: none;
  }
  .split {
    display: flex;
    align-items: stretch;
    flex: 1;
    min-height: 0;
  }
  .anchors {
    width: 184px;
    flex: none;
    padding: 20px 12px 20px 24px;
    gap: 2px;
  }
  /* 與畫布的 .anc 相同 */
  .anc {
    display: block;
    padding: 7px 12px;
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    font: inherit;
    font-size: 14px;
    text-align: left;
    color: var(--ink-muted);
    cursor: pointer;
  }
  .anc:hover {
    background: var(--surface-hover);
    color: var(--ink);
  }
  .anc[aria-current='true'] {
    background: var(--brand-soft);
    color: var(--brand-strong);
    font-weight: 700;
  }
  .form-body {
    flex: 1;
    padding: 16px 32px 24px 16px;
    gap: 12px;
    overflow-y: auto;
  }
  .group {
    padding: 14px 22px;
    gap: 12px;
    max-width: 820px;
    scroll-margin-top: 16px;
  }
  .fields {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 16px;
  }
  .fields :global(.tn-field) {
    width: auto;
    min-width: 0;
  }
  .fields .tn-field .tn-input {
    width: 100%;
    min-width: 0;
  }
  /* 日期欄位是另一個元件（DateField），要用 :global 才套得到 */
  .fields :global(.narrow) {
    flex: 0 0 170px;
  }
  /* Windows 的時間欄位會加上「上午／下午」，太窄時看不到分鐘 */
  .tiny {
    flex: 0 0 150px;
  }
  .wide {
    flex: 1 1 180px;
  }
  .fit {
    flex: none;
  }
  .full {
    flex: 1 1 100%;
  }
  /* 與設計系統 .tn-field > span（欄位標籤）相同 */
  .label {
    font-size: 14px;
    font-weight: 500;
    color: var(--ink);
  }
  .star {
    margin-left: 4px;
    color: var(--brand-strong);
  }
  .mono {
    font-family: var(--font-mono);
  }
  .area {
    height: auto;
    padding: 10px 12px;
    line-height: 1.6;
    resize: vertical;
  }
  /* 與畫布的 .seg 相同 */
  .seg {
    display: inline-flex;
    flex-wrap: wrap;
    align-self: flex-start;
    padding: 3px;
    border-radius: var(--radius-md);
    background: var(--bg-subtle);
    border: 1px solid var(--line);
  }
  .seg button {
    font: inherit;
    font-size: 13px;
    font-weight: 500;
    height: 28px;
    padding: 0 12px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: var(--ink-muted);
    cursor: pointer;
  }
  .seg button[aria-pressed='true'] {
    background: var(--surface);
    color: var(--ink);
    box-shadow: var(--shadow-sm);
  }
  .seg button:focus-visible {
    outline: 2px solid var(--brand);
    outline-offset: 1px;
  }
  .tn-alert {
    max-width: none;
  }
  .foot {
    min-height: 64px;
    padding: 0 32px;
    border-top: 1px solid var(--line);
    background: var(--surface);
    flex: none;
  }
  .status {
    gap: 6px;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--success);
    flex: none;
  }
</style>
