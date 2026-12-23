<!--
  個案頁（畫布 A1 右側、A10、A11、A36）：姓名與狀態、四個分頁（諮商紀錄、基本資料、臨床資訊、附件）。
  紀錄在第一個分頁，不必捲過所有資料才看得到；寫紀錄在另一頁（RecordEditor），可以對照上次紀錄。
  摘要、基本資料、臨床資訊與標題列的姓名、個案代號，點選內容就在原處修改（CaseValue、caseEdit）。
  附件分頁在 AttachmentsTab，開啟附件（預覽或以外部程式開啟）由 AttachmentViewer 負責。
-->
<script lang="ts">
  import './case.css';
  import { onDestroy, onMount, tick, untrack } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { revealItemInDir } from '@tauri-apps/plugin-opener';
  import { resolve } from '$app/paths';
  import { errorText } from '#lib/errors.ts';
  import { formatMonth, formatWeekday, toDate } from '#lib/i18n/format.ts';
  import { plural, t, type MessageKey } from '#lib/i18n/index.svelte.ts';
  import {
    editRecord,
    goToCases,
    newRecord,
    notifyCasesChanged,
    takeExportRequest,
    takeShownRecord
  } from '#lib/navigation.ts';
  import { loadSchedulePreferences } from '#lib/preferences.svelte.ts';
  import { matchCalendarShortcut } from '#lib/shortcuts.ts';
  import PaneToggle from '#lib/shell/PaneToggle.svelte';
  import { isDocked } from '#lib/shell/panes.svelte.ts';
  import { recordRecent, sidebar } from '#lib/shell/sidebarData.svelte.ts';
  import {
    lookaheadEnd,
    nextOccurrenceFor,
    startOfWeek,
    toYmd,
    type Occurrence
  } from '#lib/today/schedule.ts';
  import type { Appointment, Case, Session } from '#lib/types.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import DeleteButton from '#lib/ui/DeleteButton.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import { currentMenu, isMenuOpen, toggleMenu, type MenuContent } from '#lib/ui/menu.svelte.ts';
  import { showToast } from '#lib/ui/toast.svelte.ts';
  import { forgetUndo, undoLast } from '#lib/ui/undo.ts';
  import { deleteErrorText, findByReference, type Attachment } from './attachments.ts';
  import AttachmentsTab from './AttachmentsTab.svelte';
  import AttachmentViewer from './AttachmentViewer.svelte';
  import {
    adjustFields,
    copyClientId,
    pickGroups,
    statusEntries,
    togglePinned
  } from './caseActions.svelte.ts';
  import { CaseEditing, fullLabel } from './caseEdit.svelte.ts';
  import { loadShownFields } from './caseFields.ts';
  import CaseSummary from './CaseSummary.svelte';
  import {
    BASIC_PANELS,
    CASE_TABS,
    CLINICAL_MAIN,
    CLINICAL_SIDE,
    fieldsOf,
    hasValue,
    isShown,
    isVisible,
    newestFirst,
    scheduleText,
    sessionStamp,
    type CaseTab,
    type FieldName,
    type Panel
  } from './caseView.ts';
  import CaseValue from './CaseValue.svelte';
  import DeleteCaseDialog from './DeleteCaseDialog.svelte';
  import ExportDialog from './ExportDialog.svelte';
  import FieldPanel from './FieldPanel.svelte';
  import RecordList from './RecordList.svelte';
  import { forgetUploads, uploadsOf } from './uploads.svelte.ts';
  import { valueText } from './values.ts';

  let { caseId }: { caseId: number } = $props();

  let item = $state<Case | null>(null);
  let sessions = $state<Session[]>([]);
  let attachments = $state.raw<Attachment[]>([]);
  // 正在開啟的附件，與開啟失敗的原因
  let viewing = $state.raw<Attachment | null>(null);
  let viewer = $state<AttachmentViewer>();
  let fileFailed = $state('');
  /** 紀錄與摘要並排至少要多寬；再窄就把摘要收成一列放在上方 */
  const BESIDE = 764;
  let recordsWidth = $state(0);
  let folding = $state(false);
  let summaryOpen = $state(false);
  $effect(() => {
    if (recordsWidth === 0) return;
    // 換了排法後捲軸可能出現或消失，寬度跟著變；留一點差距，免得在交界來回切換
    folding = recordsWidth < BESIDE + (untrack(() => folding) ? 20 : 0);
  });

  let visibility = $state<Record<string, boolean> | null>(null);
  let next = $state<Occurrence | null>(null);
  let failed = $state('');
  let tab = $state<CaseTab>('records');
  let statusButton = $state<HTMLButtonElement>();
  let moreButton = $state<HTMLButtonElement>();
  let pinned = $derived(sidebar.pinned.some((own) => own.id === caseId));

  let exporting = $state(false);
  /** 匯出視窗一開始只選這幾筆（由單筆紀錄的右鍵選單開啟）；null 是預設的選擇 */
  let exportIds = $state.raw<number[] | null>(null);
  /** 打不開資料夾的檔案位置 */
  let folderFailed = $state('');
  /** 在刪除個案的視窗裡匯出的結果，留在那個視窗顯示 */
  let exportedBeforeDelete = $state.raw<{ count: number; path: string } | null>(null);
  let deletingCase = $state(false);
  let deleteBusy = $state(false);
  let deleteFailed = $state('');
  let recordToDelete = $state<Session | null>(null);
  let deleteRecordOpen = $state(false);
  let deleteRecordFailed = $state(false);
  let now = $state(new Date());

  let ordered = $derived(newestFirst(sessions));
  const titleOf = (session: Session) => session.title?.trim() || t('case.records.untitled');
  const risk = $derived(
    item && (item.risk_level === '中' || item.risk_level === '高') ? item.risk_level : null
  );

  // svelte-ignore state_referenced_locally
  const editing = new CaseEditing(caseId, {
    apply: (changes) => {
      if (item) item = { ...item, ...changes } as Case;
    },
    filesChanged: () => void reloadFiles(),
    showField
  });
  onDestroy(() => editing.finish());

  async function loadVisibility() {
    visibility = await loadShownFields(caseId);
    // 正在看的附件分頁被隱藏時，回到第一個分頁
    if (!tabs.includes(tab)) tab = 'records';
  }

  async function loadNext(current: Case) {
    try {
      const preferences = await loadSchedulePreferences();
      const first = startOfWeek(new Date());
      const appointments = await invoke<Appointment[]>('list_appointments_by_date_range', {
        startDate: toYmd(first),
        endDate: toYmd(lookaheadEnd(now))
      });
      now = new Date();
      next = nextOccurrenceFor(current, appointments, now, preferences.sessionMinutes);
    } catch (error) {
      console.error('推算下次晤談失敗:', error);
      next = null;
    }
  }

  async function load() {
    try {
      const [details, list, files] = await Promise.all([
        invoke<Case>('get_case_details', { id: caseId }),
        invoke<Session[]>('list_sessions', { caseId }),
        invoke<Attachment[]>('list_case_attachments', { caseId })
      ]);
      item = details;
      sessions = list;
      attachments = files;
      failed = '';
      void editing.loadUnfinished(details);
      void revealRecord();
      if (takeExportRequest(caseId)) startExport();
      void loadNext(details);
      void recordRecent(caseId);
    } catch (error) {
      console.error('讀取個案資料失敗:', error);
      failed = errorText(error);
    }
  }

  /** 在別處（右鍵選單、復原）變更了這位個案的資料時，更新顯示的內容 */
  async function refreshDetails() {
    if (!item) return;
    try {
      const details = await invoke<Case>('get_case_details', { id: caseId });
      item = details;
      void loadNext(details);
    } catch (error) {
      // 個案剛被刪除時讀不到，接著就會離開這一頁
      console.error('更新個案資料失敗:', error);
    }
  }

  function startExport(ids: number[] | null = null) {
    exportIds = ids;
    exporting = true;
  }

  let recordList = $state<RecordList>();

  /** 從搜尋結果過來時，切到紀錄分頁並展開那一筆 */
  async function revealRecord() {
    // 還沒讀完時先不取，讀完後會再呼叫一次
    if (!item) return;
    const id = takeShownRecord(caseId);
    if (id === null) return;
    tab = 'records';
    await tick();
    await recordList?.reveal(id);
  }

  /** 附件有變動後重新讀取；刪除的若是家庭圖，個案的欄位也已清空 */
  async function reloadFiles() {
    try {
      const [details, files] = await Promise.all([
        invoke<Case>('get_case_details', { id: caseId }),
        invoke<Attachment[]>('list_case_attachments', { caseId })
      ]);
      item = details;
      attachments = files;
    } catch (error) {
      console.error('讀取附件失敗:', error);
      fileFailed = errorText(error);
    }
  }

  onMount(() => {
    // Ctrl Z 只復原在這位個案做的修改
    forgetUndo();
    void loadVisibility();
    void load();
    // 加入附件途中切到其他分頁時，清單與數量仍要更新
    const stopWatching = uploadsOf(caseId).watch(reloadFiles);
    const onShowRecord = () => void revealRecord();
    const onExport = () => {
      if (!item) return;
      takeExportRequest(caseId);
      startExport();
    };
    const onChanged = () => {
      void refreshDetails();
      void loadVisibility();
    };
    // 離開後按「復原」留下的草稿
    const onDraftSaved = () => {
      if (item) void editing.loadUnfinished(item);
    };
    window.addEventListener('show-record', onShowRecord);
    window.addEventListener('export-records', onExport);
    window.addEventListener('cases-changed', onChanged);
    window.addEventListener('case-draft-saved', onDraftSaved);
    return () => {
      stopWatching();
      window.removeEventListener('show-record', onShowRecord);
      window.removeEventListener('export-records', onExport);
      window.removeEventListener('cases-changed', onChanged);
      window.removeEventListener('case-draft-saved', onDraftSaved);
    };
  });

  /** 「今天 14:00」「週四 19:00」或「12 月 28 日 14:00」 */
  function when(occurrence: Occurrence): string {
    const date = toDate(occurrence.date);
    if (!date) return occurrence.time;
    const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
    const days = Math.round((date.getTime() - today.getTime()) / 86_400_000);
    if (days === 0) return t('today.when.today', { time: occurrence.time });
    if (days > 0 && days < 7) {
      return t('today.when.weekday', { weekday: formatWeekday(date), time: occurrence.time });
    }
    return t('today.when.date', {
      month: formatMonth(date),
      day: date.getDate(),
      time: occurrence.time
    });
  }

  /** 姓名下面那一行：時段與地點、晤談次數、下次晤談 */
  let headline = $derived.by(() => {
    if (!item) return [];
    const parts: string[] = [];
    const schedule = scheduleText(item);
    const location = item.counseling_location?.trim();
    if (schedule && location) parts.push(t('case.line.withLocation', { schedule, location }));
    else if (schedule || location) parts.push(schedule || location || '');
    parts.push(
      sessions.length > 0 ? plural('case.line.count', sessions.length) : t('case.line.none')
    );
    if (next) parts.push(t('case.line.next', { when: when(next) }));
    return parts;
  });

  // 設定的表單欄位關閉「附件」時沒有附件分頁
  const showFiles = $derived(visibility?.attachments !== false);
  const showStatus = $derived(!!item?.case_status && isVisible('case_status', visibility));
  const CLINICAL_PANELS = [...CLINICAL_MAIN, ...CLINICAL_SIDE];
  /** 有內容、但沒有顯示的欄位數：不說明的話會以為資料不見了 */
  function hiddenFilled(panels: Panel[]): number {
    const current = item;
    if (!current) return 0;
    return panels
      .flatMap(fieldsOf)
      .filter(
        (field) =>
          field !== 'is_recorded' &&
          !isShown(current, field, visibility) &&
          hasValue(current, field)
      ).length;
  }
  const tabs = $derived(CASE_TABS.filter((id) => id !== 'files' || showFiles));

  function tabLabel(id: CaseTab): string {
    const label = t(`case.tab.${id}` as MessageKey);
    const count = id === 'records' ? sessions.length : id === 'files' ? attachments.length : 0;
    return count > 0 ? t('case.tab.count', { label, count }) : label;
  }

  function onTabKey(event: KeyboardEvent) {
    const step = event.key === 'ArrowRight' ? 1 : event.key === 'ArrowLeft' ? -1 : 0;
    if (!step) return;
    event.preventDefault();
    tab = tabs[(tabs.indexOf(tab) + step + tabs.length) % tabs.length];
    document.getElementById(`case-tab-${tab}`)?.focus();
  }

  function basicNote(): string {
    const hidden = hiddenFilled(BASIC_PANELS);
    return [t('case.editHint'), hidden > 0 ? plural('case.hiddenFilled', hidden) : '']
      .filter(Boolean)
      .join(' ');
  }

  /** 這些區塊有沒有任何要顯示的欄位 */
  function anyShown(panels: Panel[]): boolean {
    const current = item;
    return (
      !!current && panels.flatMap(fieldsOf).some((field) => isShown(current, field, visibility))
    );
  }

  /** 切到有這個欄位的分頁。只用在長篇文字，都在這兩個分頁 */
  async function showField(field: FieldName) {
    tab = CLINICAL_PANELS.flatMap(fieldsOf).includes(field) ? 'clinical' : 'basic';
    await tick();
  }

  /** 接著改上次沒有儲存的長篇文字 */
  async function resumeUnfinished() {
    const { unfinished } = editing;
    if (unfinished) await editing.reopen(unfinished.field, unfinished.value);
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.defaultPrevented || event.repeat || matchCalendarShortcut(event) !== 'undo') return;
    if (currentMenu() || document.querySelector('dialog[open]')) return;
    event.preventDefault();
    void undoLast(caseId);
  }

  /** 開啟個案欄位（家庭圖）指向的附件 */
  function openFile(reference: string) {
    fileFailed = '';
    const found = findByReference(attachments, reference);
    if (found && found.size !== null) viewing = found;
    else fileFailed = t('files.error.notFound');
  }

  function askDeleteRecord(session: Session) {
    recordToDelete = session;
    deleteRecordFailed = false;
    deleteRecordOpen = true;
  }

  async function deleteRecord() {
    const session = recordToDelete;
    if (!session) return;
    deleteRecordFailed = false;
    try {
      await invoke('delete_session', { id: session.id });
      deleteRecordOpen = false;
      sessions = sessions.filter((entry) => entry.id !== session.id);
      // 屬於這次紀錄的附件改為屬於個案
      if (attachments.some((entry) => entry.sessionId === session.id)) void reloadFiles();
      showToast(t('deleteRecord.done'));
      notifyCasesChanged();
    } catch (error) {
      console.error('刪除紀錄失敗:', error);
      deleteRecordFailed = true;
    }
  }

  function askDeleteCase() {
    exportedBeforeDelete = null;
    deletingCase = true;
  }

  function exported(count: number, path: string) {
    folderFailed = '';
    if (deletingCase) {
      exportedBeforeDelete = { count, path };
      return;
    }
    showToast(plural('export.done', count), {
      action: { label: t('export.openFolder'), run: () => openFolder(path) }
    });
  }

  async function openFolder(path: string) {
    folderFailed = '';
    try {
      await revealItemInDir(path);
    } catch (error) {
      console.error('開啟資料夾失敗:', error);
      folderFailed = path;
    }
  }

  async function deleteCase() {
    const id = caseId;
    deleteBusy = true;
    deleteFailed = '';
    try {
      await invoke('delete_case', { id });
      forgetUploads(id);
      deletingCase = false;
      showToast(t('deleteCase.done'));
      notifyCasesChanged();
      window.dispatchEvent(new CustomEvent('case-deleted'));
      void goToCases({ replaceState: true });
    } catch (error) {
      console.error('刪除個案失敗:', error);
      deleteFailed = deleteErrorText(error);
    } finally {
      deleteBusy = false;
    }
  }

  function statusMenu(current: Case): MenuContent {
    return { heading: t('caseMenu.status'), width: 180, items: statusEntries(current) };
  }

  function moreMenu(current: Case): MenuContent {
    return {
      heading: current.name,
      items: [
        { label: t(pinned ? 'case.more.unpin' : 'case.more.pin'), run: () => togglePinned(caseId) },
        { label: t('case.more.groups'), run: () => pickGroups(current) },
        { label: t('caseMenu.copyId'), run: () => copyClientId(current.client_id) },
        'separator',
        { label: t('case.more.delete'), danger: true, run: askDeleteCase }
      ]
    };
  }
</script>

<svelte:window onkeydown={onKeydown} />

{#snippet infoLine(text: string)}
  <div class="cp-row cp-cap note-line">
    <svg class="cp-i" viewBox="0 0 24 24" aria-hidden="true">
      <circle cx="12" cy="12" r="9" /><path d="M12 11v5M12 8h.01" />
    </svg>
    <span>{text}</span>
  </div>
{/snippet}

<main class="cp-col page">
  {#if failed}
    <Alert tone="danger" title={t('case.failed')}>
      {failed}
      {#snippet actions()}
        <Button onclick={() => void load()}>{t('case.retry')}</Button>
      {/snippet}
    </Alert>
  {:else if !item}
    <div class="waiting"><Loader label={t('case.loading')} /></div>
  {:else}
    <nav class="cp-crumb" aria-label={t('case.crumb')}>
      {#if !isDocked('clientList')}
        <span class="expand"><PaneToggle pane="clientList" expanded={false} /></span>
      {/if}
      <a href={resolve('/cases')}>{t('nav.cases')}</a>
      <span>/</span>
      {#if showStatus}
        <a href={resolve('/cases')}>{valueText('case_status', item.case_status)}</a>
        <span>/</span>
      {/if}
      {#if tab === 'records'}
        <b>{item.name}</b>
      {:else}
        <button type="button" class="crumb-link" onclick={() => (tab = 'records')}>
          {item.name}
        </button>
        <span>/</span>
        <b>{t(`case.tab.${tab}` as MessageKey)}</b>
      {/if}
    </nav>

    <div class="cp-row top">
      <div class="cp-col who">
        <div class="cp-row name">
          <h1 class="cp-t2"><CaseValue {item} field="name" {editing} heading /></h1>
          <span class="cp-mono"><CaseValue {item} field="client_id" {editing} heading /></span>
          {#if showStatus}
            <button
              type="button"
              class="tn-tag status"
              class:tn-tag-success={item.case_status === '晤談中'}
              bind:this={statusButton}
              aria-haspopup="menu"
              aria-expanded={isMenuOpen(statusButton) ? 'true' : 'false'}
              aria-label={t('case.status.change', {
                status: valueText('case_status', item.case_status)
              })}
              onclick={(event) => item && toggleMenu(event.currentTarget, statusMenu(item))}
            >
              {valueText('case_status', item.case_status)}
              <svg class="cp-i" viewBox="0 0 24 24" aria-hidden="true">
                <path d="M6 9l6 6 6-6" />
              </svg>
            </button>
          {/if}
          {#if risk && isVisible('risk_level', visibility)}
            <span
              class="tn-tag"
              class:tn-tag-danger={risk === '高'}
              class:tn-tag-warning={risk === '中'}
            >
              {t('today.risk', { level: valueText('risk_level', risk) })}
            </span>
          {/if}
        </div>
        <!-- 窄視窗換行時，一項不拆成兩行；分隔的「·」留在上一行的結尾 -->
        <div class="cp-cap">
          {#each headline as part, index (index)}<span class="part">
              {part}{index < headline.length - 1 ? t('common.separator') : ''}
            </span>{/each}
        </div>
      </div>
      <span class="cp-sp"></span>
      <button
        type="button"
        class="tn-expand"
        aria-label={t('case.adjustFields')}
        title={t('case.adjustFields')}
        onclick={() => item && adjustFields(item)}
      >
        <svg
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <path d="M4 7h9M17 7h3M4 17h3M11 17h9" />
          <circle cx="15" cy="7" r="2" /><circle cx="9" cy="17" r="2" />
        </svg>
        <span class="tn-expand-label">{t('case.adjustFields')}</span>
      </button>
      <button
        type="button"
        class="tn-expand"
        aria-label={t('case.export')}
        title={t('case.export')}
        onclick={() => startExport()}
      >
        <svg
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <path d="M12 4v11M7.5 10.5 12 15l4.5-4.5M5 19.5h14" />
        </svg>
        <span class="tn-expand-label">{t('case.export')}</span>
      </button>
      <button
        type="button"
        class="cp-ibtn"
        bind:this={moreButton}
        aria-label={t('case.more')}
        aria-haspopup="menu"
        aria-expanded={isMenuOpen(moreButton) ? 'true' : 'false'}
        onclick={(event) =>
          item && toggleMenu(event.currentTarget, moreMenu(item), { align: 'end' })}
      >
        <svg class="cp-i dots" viewBox="0 0 24 24" aria-hidden="true">
          <path d="M5 12h.01M12 12h.01M19 12h.01" />
        </svg>
      </button>
    </div>

    <div class="tn-tabs" role="tablist">
      {#each tabs as id (id)}
        <button
          type="button"
          class="tn-tab"
          role="tab"
          id="case-tab-{id}"
          aria-selected={tab === id ? 'true' : 'false'}
          aria-controls="case-panel-{id}"
          tabindex={tab === id ? 0 : -1}
          onclick={() => (tab = id)}
          onkeydown={onTabKey}
        >
          {tabLabel(id)}
        </button>
      {/each}
    </div>

    <div
      class="cp-col tabpanel"
      role="tabpanel"
      id="case-panel-{tab}"
      aria-labelledby="case-tab-{tab}"
    >
      {#if fileFailed}
        <Alert tone="danger" title={t('case.files.failed')} onclose={() => (fileFailed = '')}>
          {fileFailed}
        </Alert>
      {/if}
      {#if folderFailed}
        <Alert
          tone="danger"
          title={t('export.openFolderFailed')}
          onclose={() => (folderFailed = '')}
        >
          {t('export.savedAt', { path: folderFailed })}
        </Alert>
      {/if}
      {#if editing.unfinished}
        <Alert title={t('case.unfinished', { label: fullLabel(editing.unfinished.field) })}>
          {#snippet actions()}
            <Button onclick={() => editing.discardUnfinished()}>
              {t('case.unfinished.discard')}
            </Button>
            <Button variant="primary" onclick={() => void resumeUnfinished()}>
              {t('case.unfinished.resume')}
            </Button>
          {/snippet}
        </Alert>
      {/if}
      {#if tab === 'records'}
        <div class={['records', folding && 'stacked']} bind:clientWidth={recordsWidth}>
          {#if folding}
            <CaseSummary {item} {visibility} {editing} folding bind:open={summaryOpen} />
          {/if}
          <div class="cp-col list">
            <div class="cp-row">
              <span class="cp-lbl">{t('case.records.order')}</span>
              <span class="cp-sp"></span>
              {#if ordered.length > 0}
                <Button variant="primary" onclick={() => void newRecord(caseId)}>
                  <svg class="cp-i" viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M12 5v14M5 12h14" />
                  </svg>{t('case.records.add')}
                </Button>
              {/if}
            </div>
            {#if ordered.length === 0}
              <div class="cp-pane cp-col empty">
                <span class="empty-icon">
                  <svg class="cp-i" viewBox="0 0 24 24" aria-hidden="true">
                    <path
                      d="M7 3.5h7l4 4V20a.5.5 0 0 1-.5.5h-10.5a.5.5 0 0 1-.5-.5V4a.5.5 0 0 1 .5-.5zM14 3.5v4h4M9.5 12.5h5M9.5 16h5"
                    />
                  </svg>
                </span>
                <h2 class="cp-t3">{t('case.records.empty.title')}</h2>
                <p class="cp-cap">{t('case.records.empty.body')}</p>
                <div class="empty-actions">
                  <Button variant="primary" onclick={() => void newRecord(caseId)}>
                    <svg class="cp-i" viewBox="0 0 24 24" aria-hidden="true">
                      <path d="M12 5v14M5 12h14" />
                    </svg>{t('case.records.add')}
                  </Button>
                </div>
              </div>
            {:else}
              <RecordList
                bind:this={recordList}
                sessions={ordered}
                onedit={(session) => void editRecord(caseId, session.id)}
                ondelete={askDeleteRecord}
                onexport={(session) => startExport([session.id])}
              />
            {/if}
          </div>
          {#if !folding}<CaseSummary {item} {visibility} {editing} />{/if}
        </div>
      {:else if tab === 'basic'}
        <div class="panels">
          {#each BASIC_PANELS as panel (panel.id)}
            <FieldPanel {panel} {item} {visibility} {editing} onopenfile={openFile} />
          {/each}
        </div>
        {@render infoLine(basicNote())}
        <div class="cp-row danger-row">
          <div class="cp-col">
            <b>{t('case.delete.title')}</b>
            <span class="cp-cap">
              {t('case.delete.body', { records: sessions.length, files: attachments.length })}
            </span>
          </div>
          <span class="cp-sp"></span>
          <DeleteButton
            label={t('case.delete.label', { name: item.name })}
            onclick={askDeleteCase}
          />
        </div>
      {:else if tab === 'clinical'}
        {#if anyShown(CLINICAL_PANELS)}
          <div class="clinical">
            {#if anyShown(CLINICAL_MAIN)}
              <div class="cp-col main-col">
                {#each CLINICAL_MAIN as panel (panel.id)}
                  <FieldPanel {panel} {item} {visibility} {editing} onopenfile={openFile} />
                {/each}
              </div>
            {/if}
            {#if anyShown(CLINICAL_SIDE)}
              <div class="cp-col side-col">
                {#each CLINICAL_SIDE as panel (panel.id)}
                  <FieldPanel {panel} {item} {visibility} {editing} onopenfile={openFile} />
                {/each}
              </div>
            {/if}
          </div>
          {#if hiddenFilled(CLINICAL_PANELS) > 0}
            {@render infoLine(plural('case.hiddenFilled', hiddenFilled(CLINICAL_PANELS)))}
          {/if}
        {:else}
          <p class="cp-cap">{t('case.clinical.empty')}</p>
        {/if}
      {:else}
        <AttachmentsTab
          {caseId}
          caseName={item.name}
          items={attachments}
          sessions={ordered}
          genogram={item.family_genogram}
          onopen={(file) => {
            fileFailed = '';
            viewing = file;
          }}
          onexternal={(file) => {
            fileFailed = '';
            viewer?.openExternal(file);
          }}
          onchanged={reloadFiles}
        />
      {/if}
    </div>
  {/if}
</main>

{#if item}
  <DeleteCaseDialog
    bind:open={deletingCase}
    name={item.name}
    clientId={item.client_id}
    records={sessions.length}
    files={attachments.length}
    originals={attachments.some((file) => file.original)}
    busy={deleteBusy}
    failed={deleteFailed}
    exported={exportedBeforeDelete}
    onexport={() => startExport()}
    onconfirm={() => void deleteCase()}
  />

  <Dialog
    bind:open={deleteRecordOpen}
    title={recordToDelete ? t('deleteRecord.title', { title: titleOf(recordToDelete) }) : ''}
    role="alertdialog"
  >
    {#if recordToDelete}
      <div class="cp-col confirm">
        <p>{t('deleteRecord.who', { name: item.name, when: sessionStamp(recordToDelete) })}</p>
        <p class="ink">{t('deleteRecord.body')}</p>
        {#if deleteRecordFailed}
          <Alert tone="danger" title={t('deleteRecord.failed')}>
            <span>{t('deleteRecord.failed.next')}</span>
          </Alert>
        {/if}
      </div>
    {/if}
    {#snippet actions()}
      <Button onclick={() => (deleteRecordOpen = false)}>{t('common.cancel')}</Button>
      <Button variant="danger" onclick={() => void deleteRecord()}>
        {t('deleteRecord.confirm')}
      </Button>
    {/snippet}
  </Dialog>

  <AttachmentViewer
    bind:this={viewer}
    bind:item={viewing}
    caseName={item.name}
    {sessions}
    onfailed={(text) => (fileFailed = text)}
  />

  {#if exporting}
    <ExportDialog
      {item}
      {sessions}
      beforeDelete={deletingCase}
      initialIds={deletingCase ? null : exportIds}
      onexported={exported}
      onclose={() => (exporting = false)}
    />
  {/if}
{/if}

<style>
  .page {
    padding: 16px 32px 32px;
    gap: 14px;
    min-height: 100%;
  }
  .part {
    display: inline-block;
    max-width: 100%;
    white-space: pre-wrap;
  }
  .waiting {
    display: grid;
    place-content: center;
    min-height: 320px;
  }
  .top {
    align-items: flex-start;
  }
  .who {
    gap: 6px;
  }
  .name {
    gap: 10px;
    flex-wrap: wrap;
  }
  /* 視窗較窄時（側欄已收合成圖示），兩側留白也跟著縮小 */
  @media (max-width: 1180px) {
    .page {
      padding-left: 24px;
      padding-right: 24px;
    }
  }
  @media (max-width: 900px) {
    .page {
      padding-left: 18px;
      padding-right: 18px;
    }
  }
  .expand {
    margin: -6px 2px -6px -8px;
  }
  .crumb-link {
    border: 0;
    background: none;
    padding: 0;
    font: inherit;
    color: var(--ink-muted);
    cursor: pointer;
  }
  .crumb-link:hover {
    color: var(--brand-strong);
    text-decoration: underline;
  }
  .status {
    border: 0;
    font-family: inherit;
    cursor: pointer;
  }
  .status:hover {
    box-shadow: 0 0 0 1px currentColor;
  }
  .status:focus-visible,
  .status[aria-expanded='true'] {
    box-shadow: 0 0 0 2px var(--brand);
    outline: none;
  }
  .status .cp-i {
    width: 14px;
    height: 14px;
  }
  .dots {
    stroke-width: 2.5;
  }
  .tabpanel {
    gap: 14px;
    flex: 1;
  }
  .records {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 24px;
  }
  .records.stacked {
    gap: 14px;
  }
  .list {
    flex: 999 1 420px;
    gap: 12px;
  }
  .empty {
    align-items: center;
    text-align: center;
    gap: 10px;
    padding: 56px 32px;
  }
  .empty .cp-cap {
    max-width: 420px;
  }
  .empty-icon {
    width: 56px;
    height: 56px;
    border-radius: 50%;
    background: var(--bg-subtle);
    display: grid;
    place-content: center;
    color: var(--ink-muted);
  }
  .empty-icon .cp-i {
    width: 26px;
    height: 26px;
  }
  .empty-actions {
    margin-top: 8px;
  }
  .panels {
    display: flex;
    flex-wrap: wrap;
    align-items: stretch;
    gap: 14px;
  }
  /* 兩個一列，太窄時自動變成一欄 */
  .panels > :global(section) {
    flex: 1 1 40%;
    min-width: 300px;
  }
  .note-line {
    gap: 8px;
  }
  .danger-row {
    margin-top: auto;
    padding: 14px 20px;
    border: 1px solid var(--line);
    border-radius: var(--radius-lg);
  }
  .danger-row b {
    font-size: 14px;
  }
  .clinical {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 14px;
  }
  .main-col {
    flex: 3 1 360px;
    gap: 14px;
  }
  .side-col {
    flex: 2 1 280px;
    gap: 14px;
  }
  .confirm {
    gap: 12px;
  }
  .ink {
    color: var(--ink);
  }
</style>
