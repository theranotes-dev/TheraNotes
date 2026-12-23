<!--
  撰寫紀錄（畫布 A6）：左邊寫，右邊對照上次紀錄、個案摘要或全部紀錄。
  sessionId 有值是修改既有紀錄，沒有則是新增。
  輸入的內容會自動存成草稿（加密資料庫內），下次開啟同一筆時自動帶入。
  選好的附件在儲存紀錄後才加入（那時才有紀錄可以歸屬），草稿只記住檔案的位置。
  新增的紀錄會帶入設定中選好的範本；「範本」選單可以套用其他範本，或把內容存為範本（A117、A118）。
-->
<script lang="ts">
  import './case.css';
  import { onDestroy, onMount, tick } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { open as pickFiles } from '@tauri-apps/plugin-dialog';
  import { resolve } from '$app/paths';
  import { createDraft, type Draft } from '#lib/drafts.ts';
  import { errorText } from '#lib/errors.ts';
  import { formatTime } from '#lib/i18n/format.ts';
  import { t } from '#lib/i18n/index.svelte.ts';
  import {
    goToSettings,
    notifyCasesChanged,
    openCase,
    takeRecordRequest
  } from '#lib/navigation.ts';
  import { toYmd } from '#lib/today/schedule.ts';
  import type { Case, Session } from '#lib/types.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import DateField from '#lib/ui/DateField.svelte';
  import { firstInvalidDate } from '#lib/ui/dateGrid.ts';
  import ColumnResizer from '#lib/ui/ColumnResizer.svelte';
  import { columnCss } from '#lib/ui/columnWidths.svelte.ts';
  import TextField from '#lib/ui/TextField.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import { isMenuOpen, toggleMenu, type MenuEntry } from '#lib/ui/menu.svelte.ts';
  import { dismissProblem, dismissToast, showProblem, showToast } from '#lib/ui/toast.svelte.ts';
  import { fromPath, UPLOAD_EXTENSIONS } from './attachments.ts';
  import { loadShownFields } from './caseFields.ts';
  import CaseSummary from './CaseSummary.svelte';
  import { newestFirst } from './caseView.ts';
  import RecordList from './RecordList.svelte';
  import RecordTags from './RecordTags.svelte';
  import { listTemplates, withTemplate, type RecordTemplate } from './recordTemplates.ts';
  import SaveTemplateDialog from './SaveTemplateDialog.svelte';
  import { uploadsOf } from './uploads.svelte.ts';
  import { valueText } from './values.ts';

  let { caseId, sessionId = null }: { caseId: number; sessionId?: number | null } = $props();

  type Fields = {
    sessionDate: string;
    sessionTime: string;
    title: string;
    notes: string;
    psychologistNotes: string;
    tags: string;
    /** 儲存後要加入的附件，一行一個檔案位置 */
    files: string;
  };
  type AsideTab = 'last' | 'summary' | 'all';
  const ASIDE_TABS: AsideTab[] = ['last', 'summary', 'all'];

  let item = $state<Case | null>(null);
  let sessions = $state<Session[]>([]);
  let visibility = $state<Record<string, boolean> | null>(null);
  let editingSession = $state<Session | null>(null);
  let failed = $state('');
  /** 紀錄或草稿存不了的說明，留在畫面上直到關閉或存成功 */
  let saveFailed = $state.raw<{ about: 'record' | 'draft'; title: string } | null>(null);

  let form = $state<Fields>({
    sessionDate: '',
    sessionTime: '',
    title: '',
    notes: '',
    psychologistNotes: '',
    tags: '',
    files: ''
  });
  let initial: Fields | null = null;
  // 讀完資料與草稿後才開始自動儲存
  let ready = $state(false);
  let notesInput = $state<HTMLTextAreaElement>();
  let draftSavedAt = $state<Date | null>(null);
  /** 草稿寫不進去，要讓使用者知道內容還沒有存下來 */
  let draftFailed = $state(false);
  /** 這次開啟後送過草稿；改回原本的內容時要捨棄 */
  let unsavedDraft = false;
  /** 帶入的內容取自 1.x 的共用草稿，還沒存成這位個案自己的草稿 */
  let sharedDraft: Draft | null = null;
  let dateError = $state('');
  let writing = $state<HTMLElement>();
  let recordTags = $state<RecordTags>();
  let saving = $state(false);
  let asideTab = $state<AsideTab>('last');
  let templates = $state.raw<RecordTemplate[]>([]);
  let templateButton = $state<HTMLButtonElement>();
  let savingTemplate = $state(false);

  let draft: Draft | null = null;
  let left = false;

  // 對照用的其他紀錄：修改時只看這一筆之前的
  let others = $derived(
    newestFirst(sessions).filter((session) => {
      if (!editingSession) return true;
      if (session.id === editingSession.id) return false;
      return session.session_date <= editingSession.session_date;
    })
  );
  let risk = $derived(
    item && (item.risk_level === '中' || item.risk_level === '高') ? item.risk_level : null
  );
  let files = $derived(form.files ? form.files.split('\n').map(fromPath) : []);
  let crumbTitle = $derived(
    form.title.trim() || t(editingSession ? 'case.records.untitled' : 'record.new')
  );

  function changed(a: Fields, b: Fields): boolean {
    return (Object.keys(a) as (keyof Fields)[]).some((key) => a[key] !== b[key]);
  }

  function draftResult(saved: boolean) {
    draftFailed = !saved;
    if (!saved) return;
    draftSavedAt = new Date();
    if (saveFailed?.about === 'draft') saveFailed = null;
    dismissProblem('record.draftFailed');
    // 內容已存成這位個案自己的草稿，共用的那一份才可以刪除
    void sharedDraft?.discard();
    sharedDraft = null;
  }

  /** 不留草稿：已儲存、捨棄，或改回原本的內容 */
  async function dropDraft() {
    unsavedDraft = false;
    draftSavedAt = null;
    draftFailed = false;
    dismissProblem('record.draftFailed');
    const shared = sharedDraft;
    sharedDraft = null;
    await Promise.all([draft?.discard(), shared?.discard()]);
  }

  /** 「已帶入先前的草稿」那則訊息 */
  let restoredNote: number | null = null;

  async function restoreDraft(start: Fields) {
    const own = draft;
    if (!own) return;
    // 舊版的新增紀錄草稿不分個案，升級時移入後放在共用的位置，被取用後即刪除
    const shared = sessionId === null ? createDraft({ kind: 'new_session' }) : null;
    let source = own;
    let saved = await own.load();
    if (saved === null && shared) {
      saved = await shared.load();
      source = shared;
    }
    if (saved === null) return;
    let parsed: Partial<Fields>;
    try {
      parsed = JSON.parse(saved);
    } catch {
      await source.discard();
      return;
    }
    const restored: Fields = {
      sessionDate: parsed.sessionDate || start.sessionDate,
      sessionTime: parsed.sessionTime ?? start.sessionTime,
      title: parsed.title ?? start.title,
      notes: parsed.notes ?? start.notes,
      psychologistNotes: parsed.psychologistNotes ?? start.psychologistNotes,
      // 較早的草稿沒有這兩項
      tags: parsed.tags ?? start.tags,
      files: parsed.files ?? start.files
    };
    if (!changed(restored, start)) {
      await source.discard();
      return;
    }
    form = restored;
    if (source !== own) {
      // 取自共用草稿時，改存成這位個案自己的草稿
      sharedDraft = source;
      own.save(JSON.stringify(restored));
      await own.flush();
    }
    unsavedDraft = true;
    restoredNote = showToast(t('record.draftRestored'), {
      action: {
        label: t('record.draftDiscard'),
        run: () => {
          form = { ...start };
          void dropDraft();
        }
      }
    });
  }

  /** 讀取範本，回傳新增紀錄時使用的那一份。讀不到時仍可撰寫，只是沒有範本可用 */
  async function loadTemplates(): Promise<RecordTemplate | undefined> {
    try {
      const loaded = await listTemplates();
      templates = loaded.templates;
      return templates.find(({ id }) => id === loaded.default_id);
    } catch (error) {
      console.error('讀取紀錄範本失敗:', error);
      return undefined;
    }
  }

  async function load() {
    try {
      const [details, list, template] = await Promise.all([
        invoke<Case>('get_case_details', { id: caseId }),
        invoke<Session[]>('list_sessions', { caseId }),
        loadTemplates()
      ]);
      const existing = sessionId === null ? null : list.find((entry) => entry.id === sessionId);
      if (sessionId !== null && !existing) {
        failed = t('error.recordNotFound');
        return;
      }
      item = details;
      sessions = list;
      editingSession = existing ?? null;

      let start: Fields;
      if (existing) {
        start = {
          sessionDate: existing.session_date,
          sessionTime: existing.session_time ?? '',
          title: existing.title ?? '',
          notes: existing.notes ?? '',
          psychologistNotes: existing.psychologist_notes ?? '',
          tags: existing.session_tags ?? '',
          files: ''
        };
        draft = createDraft({ kind: 'edit_session', caseId, sessionId: existing.id }, draftResult);
      } else {
        // 從今日頁按「寫紀錄」過來時帶入那一場的日期與時間；否則是今天與固定時段
        const request = takeRecordRequest(caseId);
        const fixedTime =
          !details.is_flexible_time && details.recurr_start_time
            ? details.recurr_start_time.slice(0, 5)
            : '';
        start = {
          sessionDate: request?.date || toYmd(new Date()),
          sessionTime: request?.time || fixedTime,
          title: t('today.slot.number', { number: list.length + 1 }),
          notes: template?.notes ?? '',
          psychologistNotes: template?.psychologist_notes ?? '',
          tags: '',
          files: ''
        };
        draft = createDraft({ kind: 'new_session', caseId }, draftResult);
      }
      initial = start;
      form = { ...start };
      try {
        await restoreDraft(start);
      } catch (error) {
        console.error('讀取草稿失敗:', error);
      }
      ready = true;
      if (!editingSession) await startTyping();
    } catch (error) {
      console.error('讀取紀錄失敗:', error);
      failed = errorText(error);
    }
  }

  /** 寫新的紀錄時直接就能打字；接續草稿時游標放在最後 */
  async function startTyping() {
    await tick();
    notesInput?.focus({ preventScroll: true });
    notesInput?.setSelectionRange(form.notes.length, form.notes.length);
  }

  // ── 範本 ────────────────────────────────────
  let applied: number | null = null;

  /** 套用後又繼續輸入時收起「復原」，免得蓋掉剛打的字 */
  function typed() {
    if (applied !== null) dismissToast(applied);
    applied = null;
  }

  function applyTemplate(template: RecordTemplate) {
    const { notes, psychologistNotes } = form;
    form.notes = withTemplate(notes, template.notes);
    form.psychologistNotes = withTemplate(psychologistNotes, template.psychologist_notes);
    applied = showToast(t('templates.applied', { name: template.name }), {
      action: {
        label: t('common.undo'),
        run: () => {
          form.notes = notes;
          form.psychologistNotes = psychologistNotes;
        }
      }
    });
    void startTyping();
  }

  function openTemplates(button: HTMLElement) {
    const items: MenuEntry[] = templates.map((template) => ({
      label: template.name,
      disabled: !template.notes.trim() && !template.psychologist_notes.trim(),
      run: () => applyTemplate(template)
    }));
    if (items.length > 0) items.push('separator');
    items.push(
      {
        label: t('templates.menu.save'),
        disabled: !form.notes.trim() && !form.psychologistNotes.trim(),
        run: () => (savingTemplate = true)
      },
      { label: t('templates.menu.manage'), run: () => goToSettings('templates') }
    );
    const heading = templates.length > 0 ? t('templates.menu.apply') : t('templates.menu');
    toggleMenu(button, { heading, items, width: 250 }, { align: 'end' });
  }

  function templateSaved(template: RecordTemplate) {
    savingTemplate = false;
    templates = [...templates, template];
    showToast(t('templates.saved', { name: template.name }));
  }

  onMount(() => {
    void loadShownFields(caseId).then((shown) => (visibility = shown));
    void load();
    // Ctrl S
    const onSave = () => void save();
    window.addEventListener('app-save-trigger', onSave);
    return () => window.removeEventListener('app-save-trigger', onSave);
  });

  // 離開時把還沒寫入的草稿寫進資料庫（已儲存或已捨棄的不再寫）
  onDestroy(() => {
    // 這兩則訊息上的按鈕只對這個畫面有意義，離開後不留著
    if (restoredNote !== null) dismissToast(restoredNote);
    if (applied !== null) dismissToast(applied);
    if (left) return;
    void draft?.finish().then((saved) => {
      if (!saved)
        showProblem(t('record.draftFailed'), t('record.draftFailed.left'), 'record.draftFailed');
    });
  });

  // 自動儲存草稿；改回原本的內容時不留草稿
  $effect(() => {
    const snapshot: Fields = { ...form };
    if (!ready || !initial || !draft || left) return;
    if (changed(snapshot, initial)) {
      draft.save(JSON.stringify(snapshot));
      unsavedDraft = true;
    } else if (unsavedDraft) {
      void dropDraft();
    }
  });

  async function save() {
    // left：剛存完、正要換頁時又按了一次，不可再存一筆
    if (!ready || saving || left || !item) return;
    recordTags?.commit();
    const unreadable = firstInvalidDate(writing);
    if (unreadable) {
      unreadable.focus();
      return;
    }
    if (!form.sessionDate) {
      dateError = t('record.dateRequired');
      return;
    }
    dateError = '';
    saving = true;
    saveFailed = null;
    let savedId: number;
    try {
      if (editingSession) {
        const updated: Session = {
          ...editingSession,
          session_date: form.sessionDate,
          session_time: form.sessionTime || null,
          title: form.title || null,
          notes: form.notes || null,
          psychologist_notes: form.psychologistNotes || null,
          session_tags: form.tags || null
        };
        await invoke('update_session', { sessionData: updated });
        savedId = editingSession.id;
      } else {
        savedId = await invoke<number>('add_session', {
          caseId,
          sessionDate: form.sessionDate,
          sessionTime: form.sessionTime || '',
          title: form.title || '',
          notes: form.notes || '',
          psychologistNotes: form.psychologistNotes || '',
          sessionTags: form.tags || null
        });
      }
      left = true;
      // 在背景加入，進度與結果由附件分頁或操作訊息說明
      void uploadsOf(caseId).add(
        files.map((file) => ({ ...file, sessionId: savedId })),
        item.name
      );
      await dropDraft();
      showToast(t('record.saved'));
      notifyCasesChanged();
      void openCase(caseId);
    } catch (error) {
      console.error('儲存紀錄失敗:', error);
      saveFailed = { about: 'record', title: t('record.failed') };
    } finally {
      saving = false;
    }
  }

  async function chooseFiles() {
    try {
      const picked = await pickFiles({
        multiple: true,
        filters: [{ name: t('files.pickerFilter'), extensions: UPLOAD_EXTENSIONS }]
      });
      if (!picked) return;
      const paths = form.files ? form.files.split('\n') : [];
      form.files = [...new Set([...paths, ...[picked].flat()])].join('\n');
    } catch (error) {
      console.error('選擇檔案失敗:', error);
      showProblem(t('files.pickFailed'), t('common.tryAgainLater'));
    }
  }

  function removeFile(index: number) {
    form.files = form.files
      .split('\n')
      .filter((_, position) => position !== index)
      .join('\n');
  }

  async function keepDraft() {
    if (!ready || !initial || !draft) return;
    recordTags?.commit();
    saveFailed = null;
    if (changed({ ...form }, initial)) {
      draft.save(JSON.stringify(form));
      if (!(await draft.flush())) {
        saveFailed = { about: 'draft', title: t('record.draftFailed') };
        return;
      }
      showToast(t('record.draftKept'));
    }
    left = true;
    void openCase(caseId);
  }

  function onTabKey(event: KeyboardEvent) {
    const step = event.key === 'ArrowRight' ? 1 : event.key === 'ArrowLeft' ? -1 : 0;
    if (!step) return;
    event.preventDefault();
    const index = (ASIDE_TABS.indexOf(asideTab) + step + ASIDE_TABS.length) % ASIDE_TABS.length;
    asideTab = ASIDE_TABS[index];
    document.getElementById(`record-tab-${asideTab}`)?.focus();
  }
  function asideLabel(id: AsideTab): string {
    if (id === 'last') return t('record.aside.last');
    if (id === 'summary') return t('record.aside.summary');
    return t('record.aside.all', { count: others.length });
  }
</script>

<main class="cp-col page">
  {#if failed}
    <div class="pad">
      <Alert tone="danger" title={t('record.loadFailed')}>
        {failed}
        {#snippet actions()}
          <Button onclick={() => void openCase(caseId)}>{t('nav.cases')}</Button>
        {/snippet}
      </Alert>
    </div>
  {:else if !item || !ready}
    <div class="waiting"><Loader label={t('record.loading')} /></div>
  {:else}
    <h1 class="tn-sr-only">{item.name} {crumbTitle}</h1>
    <div class="cp-row bar">
      <nav class="cp-crumb" aria-label={t('case.crumb')}>
        <a href={resolve('/cases')}>{t('nav.cases')}</a>
        <span>/</span>
        <a href={resolve('/cases/[id=integer]', { id: caseId })}>{item.name}</a>
        <span>/</span>
        <b>{crumbTitle}</b>
      </nav>
      {#if risk}
        <span
          class="tn-tag"
          class:tn-tag-danger={risk === '高'}
          class:tn-tag-warning={risk === '中'}
        >
          {t('today.risk', { level: valueText('risk_level', risk) })}
        </span>
      {/if}
      <span class="cp-sp"></span>
      {#if draftFailed}
        <span class="cp-cap" role="status">{t('record.draftFailed')}</span>
      {:else if draftSavedAt}
        <span class="cp-row cp-cap saved" role="status">
          <span class="dot"></span>{t('record.draftSaved', { time: formatTime(draftSavedAt) })}
        </span>
      {/if}
      <Button onclick={() => void keepDraft()} disabled={saving}>{t('record.saveDraft')}</Button>
      <Button variant="primary" onclick={() => void save()} disabled={saving}>
        {t('record.save')}
      </Button>
    </div>

    {#if saveFailed}
      <div class="save-failed">
        <Alert tone="danger" title={saveFailed.title} onclose={() => (saveFailed = null)}>
          <span>{t('record.failed.next')}</span>
        </Alert>
      </div>
    {/if}

    <div class="split">
      <section bind:this={writing} class="cp-col writing" aria-label={t('record.writing')}>
        <input
          class="tn-input heading"
          aria-label={t('record.title')}
          placeholder={t('record.title.placeholder')}
          bind:value={form.title}
        />
        <div class="cp-row when">
          <DateField
            class="date"
            label={t('record.date')}
            bind:value={form.sessionDate}
            error={dateError}
          />
          <TextField
            class="time"
            type="time"
            label={t('record.time')}
            bind:value={form.sessionTime}
          />
          {#if !editingSession && !item.is_flexible_time && item.recurr_start_time}
            <span class="cp-cap time-hint">{t('record.timeHint')}</span>
          {/if}
          <button
            bind:this={templateButton}
            type="button"
            class="tn-btn templates"
            aria-haspopup="menu"
            aria-expanded={isMenuOpen(templateButton)}
            onclick={(event) => openTemplates(event.currentTarget)}
          >
            {t('templates.menu')}
            <svg class="cp-i" viewBox="0 0 24 24" aria-hidden="true"><path d="M6 9l6 6 6-6" /></svg>
          </button>
        </div>
        <label class="tn-field grow">
          <span>{t('record.notes')}</span>
          <textarea
            class="tn-input notes"
            bind:this={notesInput}
            placeholder={t('record.notes.placeholder')}
            oninput={typed}
            bind:value={form.notes}></textarea>
        </label>
        <label class="tn-field">
          <span>{t('record.psychologist')}</span>
          <textarea
            class="tn-input psychologist"
            aria-label={t('record.psychologist')}
            aria-describedby="record-private-hint"
            placeholder={t('record.psychologist.placeholder')}
            oninput={typed}
            bind:value={form.psychologistNotes}></textarea>
          <span class="tn-hint" id="record-private-hint">{t('record.privateHint')}</span>
        </label>
        <div class="cp-row extras">
          <RecordTags bind:this={recordTags} bind:value={form.tags} />
          {#if visibility?.attachments !== false}
            <Button variant="ghost" class="attach" onclick={() => void chooseFiles()}>
              <svg class="cp-i" viewBox="0 0 24 24" aria-hidden="true">
                <path
                  d="M20 11.5l-8 8a5 5 0 0 1-7-7l8.5-8.5a3.5 3.5 0 0 1 5 5L10 17.5a2 2 0 0 1-3-3l7.5-7.5"
                />
              </svg>{t('record.attach')}
            </Button>
          {/if}
        </div>
        {#if files.length > 0}
          <div class="cp-col files">
            <span class="cp-cap">{t('record.files')}</span>
            <ul>
              {#each files as file, index (index)}
                <li class="cp-row">
                  <span class="file-name">{file.name}</span>
                  <button
                    type="button"
                    class="cp-link"
                    aria-label={t('record.files.remove', { name: file.name })}
                    onclick={() => removeFile(index)}
                  >
                    {t('record.files.removeShort')}
                  </button>
                </li>
              {/each}
            </ul>
          </div>
        {/if}
      </section>

      <ColumnResizer column="reference" label={t('columns.reference')} />
      <aside
        class="cp-col aside"
        aria-label={t('record.aside')}
        style:--column-width={columnCss('reference')}
      >
        <div class="tn-tabs" role="tablist">
          {#each ASIDE_TABS as id (id)}
            <button
              type="button"
              class="tn-tab"
              role="tab"
              id="record-tab-{id}"
              aria-selected={asideTab === id ? 'true' : 'false'}
              aria-controls="record-panel"
              tabindex={asideTab === id ? 0 : -1}
              onclick={() => (asideTab = id)}
              onkeydown={onTabKey}
            >
              {asideLabel(id)}
            </button>
          {/each}
        </div>
        <div
          class="cp-col aside-panel"
          role="tabpanel"
          id="record-panel"
          aria-labelledby="record-tab-{asideTab}"
        >
          {#if asideTab === 'summary'}
            <CaseSummary {item} {visibility} bare />
          {:else if others.length === 0}
            <p class="cp-cap">{t('record.aside.none')}</p>
          {:else if asideTab === 'last'}
            {#key asideTab}
              <RecordList sessions={others.slice(0, 2)} compact />
            {/key}
          {:else}
            {#key asideTab}
              <RecordList sessions={others} initialOpen={null} compact />
            {/key}
          {/if}
        </div>
        <span class="cp-sp"></span>
        <div class="tn-alert">
          <svg class="cp-i" viewBox="0 0 24 24" aria-hidden="true">
            <circle cx="12" cy="12" r="9" /><path d="M12 11v5M12 8h.01" />
          </svg>
          <div>{t('record.draftNote')}</div>
        </div>
      </aside>
    </div>
  {/if}
</main>

{#if savingTemplate && item}
  <SaveTemplateDialog
    notes={form.notes}
    psychologistNotes={form.psychologistNotes}
    client={item}
    onsaved={templateSaved}
    onclose={() => (savingTemplate = false)}
  />
{/if}

<style>
  .page {
    min-height: 100%;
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
  .bar {
    min-height: 60px;
    padding: 8px 32px;
    border-bottom: 1px solid var(--line);
    flex: none;
    flex-wrap: wrap;
  }
  .save-failed {
    padding: 12px 32px 0;
    flex: none;
  }
  .saved {
    gap: 6px;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--success);
    flex: none;
  }
  .split {
    display: flex;
    flex-wrap: wrap;
    align-items: stretch;
    flex: 1;
    min-height: 0;
  }
  .writing {
    flex: 999 1 480px;
    padding: 24px 40px;
    gap: 16px;
  }
  /* 日期與時間欄位是另一個元件，要用 :global 才套得到 */
  .writing :global(.tn-field) {
    width: auto;
    min-width: 0;
  }
  .writing :global(.tn-field .tn-input) {
    width: 100%;
    min-width: 0;
  }
  .heading {
    height: 44px;
    font-size: 24px;
    font-weight: 700;
    border-color: transparent;
    padding: 0;
    background: transparent;
  }
  .heading:focus-visible {
    padding: 0 8px;
  }
  /* 欄位上方對齊：日期欄位下方出現說明時，時間欄位不會跟著往下移 */
  .when {
    gap: 16px;
    align-items: flex-start;
    flex-wrap: wrap;
  }
  .writing :global(.date) {
    width: 170px;
  }
  /* Windows 的時間欄位會加上「上午／下午」，太窄時看不到分鐘 */
  .writing :global(.time) {
    width: 150px;
  }
  /* 與高 40px 的輸入框中線對齊；放不下而換到下一行時，上方也不會空一大段 */
  .time-hint {
    align-self: flex-end;
    padding-bottom: 11px;
  }
  .templates {
    align-self: flex-end;
    margin-left: auto;
  }
  .grow {
    flex: 1;
  }
  textarea {
    resize: vertical;
    font-family: inherit;
  }
  /* 紀錄內文字級（設定頁「外觀與語言」）加在原本的字級上 */
  .notes {
    flex: 1;
    min-height: 260px;
    font-size: calc(16px + var(--record-text-step, 0px));
    line-height: 1.8;
    padding: 14px 16px;
  }
  .psychologist {
    min-height: 120px;
    font-size: calc(15px + var(--record-text-step, 0px));
    line-height: 1.7;
    padding: 10px 12px;
  }
  .extras {
    align-items: flex-start;
    gap: 8px;
  }
  .extras :global(.attach) {
    flex: none;
    padding: 0 10px;
  }
  .files {
    gap: 6px;
    align-items: flex-start;
  }
  .files ul {
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: 14px;
    max-width: 100%;
  }
  .files li {
    min-height: 28px;
  }
  .file-name {
    overflow-wrap: anywhere;
  }
  .aside {
    flex: 1 1 380px;
    max-width: 100%;
    padding: 20px 24px;
    gap: 14px;
    background: var(--bg-subtle);
    border-left: 1px solid var(--line);
  }
  @media (min-width: 1180px) {
    .aside {
      flex: none;
      width: var(--column-width);
      box-sizing: border-box;
    }
  }
  .aside-panel {
    gap: 14px;
  }
  .aside .tn-alert {
    max-width: none;
  }
</style>
