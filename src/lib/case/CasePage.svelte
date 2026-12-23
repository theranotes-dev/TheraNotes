<!--
  個案頁（畫布 A1 右側、A10、A11、A36）：姓名與狀態、四個分頁（諮商紀錄、基本資料、臨床資訊、附件）。
  紀錄在第一個分頁，不必捲過所有資料才看得到；寫紀錄在另一頁（RecordEditor），可以對照上次紀錄。
  附件分頁在 AttachmentsTab，開啟附件（預覽或以外部程式開啟）由 AttachmentViewer 負責。
-->
<script lang="ts">
  import './case.css';
  import { onMount, tick } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { revealItemInDir } from '@tauri-apps/plugin-opener';
  import { resolve } from '$app/paths';
  import { errorText } from '#lib/errors.ts';
  import { formatMonth, formatWeekday, toDate } from '#lib/i18n/format.ts';
  import { plural, t, type MessageKey } from '#lib/i18n/index.svelte.ts';
  import {
    editCase,
    editRecord,
    goToCases,
    newRecord,
    notifyCasesChanged,
    takeShownRecord
  } from '#lib/navigation.ts';
  import { loadSchedulePreferences } from '#lib/preferences.svelte.ts';
  import { recordRecent, setPinned, sidebar } from '#lib/shell/sidebarData.svelte.ts';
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
  import { menuKeys } from '#lib/ui/menuKeys.ts';
  import Loader from '#lib/ui/Loader.svelte';
  import { dismissProblem, showProblem, showToast } from '#lib/ui/toast.svelte.ts';
  import { deleteErrorText, findByReference, type Attachment } from './attachments.ts';
  import AttachmentsTab from './AttachmentsTab.svelte';
  import AttachmentViewer from './AttachmentViewer.svelte';
  import CaseSummary from './CaseSummary.svelte';
  import GroupPicker from './GroupPicker.svelte';
  import {
    BASIC_PANELS,
    CASE_TABS,
    CLINICAL_MAIN,
    CLINICAL_SIDE,
    fieldLabel,
    hasValue,
    isVisible,
    newestFirst,
    scheduleText,
    sessionStamp,
    type CaseTab,
    type Panel
  } from './caseView.ts';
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
  let fileFailed = $state('');
  let visibility = $state<Record<string, boolean> | null>(null);
  let next = $state<Occurrence | null>(null);
  let failed = $state('');
  let tab = $state<CaseTab>('records');
  let menuOpen = $state(false);
  let pickingGroups = $state(false);
  let pinned = $derived(sidebar.pinned.some((own) => own.id === caseId));

  async function togglePinned() {
    menuOpen = false;
    const next = !pinned;
    try {
      dismissProblem('case.pinFailed');
      const undo = await setPinned(caseId, next);
      showToast(t(next ? 'case.pinned' : 'case.unpinned'), {
        action: { label: t('common.undo'), run: undo }
      });
    } catch (error) {
      console.error('變更釘選失敗:', error);
      showProblem(t('case.pinFailed'), t('common.tryAgainLater'), 'case.pinFailed');
    }
  }
  let exporting = $state(false);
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

  async function loadVisibility() {
    try {
      const settings = await invoke<Record<string, boolean>>('get_field_visibility_settings');
      // 後端的鍵是 show_欄位名
      visibility = Object.fromEntries(
        Object.entries(settings).map(([key, value]) => [key.replace(/^show_/, ''), value])
      );
    } catch (error) {
      // 讀不到設定時全部顯示
      console.error('讀取欄位設定失敗:', error);
      visibility = null;
    }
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
      void revealRecord();
      void loadNext(details);
      void recordRecent(caseId);
    } catch (error) {
      console.error('讀取個案資料失敗:', error);
      failed = errorText(error);
    }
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
    void loadVisibility();
    void load();
    // 加入附件途中切到其他分頁時，清單與數量仍要更新
    const stopWatching = uploadsOf(caseId).watch(reloadFiles);
    const onShowRecord = () => void revealRecord();
    const onExport = () => {
      if (item) exporting = true;
    };
    window.addEventListener('show-record', onShowRecord);
    window.addEventListener('export-records', onExport);
    return () => {
      stopWatching();
      window.removeEventListener('show-record', onShowRecord);
      window.removeEventListener('export-records', onExport);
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
    if (!item) return '';
    const parts: string[] = [];
    const schedule = scheduleText(item);
    const location = item.counseling_location?.trim();
    if (schedule && location) parts.push(t('case.line.withLocation', { schedule, location }));
    else if (schedule || location) parts.push(schedule || location || '');
    parts.push(
      sessions.length > 0 ? plural('case.line.count', sessions.length) : t('case.line.none')
    );
    if (next) parts.push(t('case.line.next', { when: when(next) }));
    return parts.join(t('common.separator'));
  });

  // 設定的表單欄位關閉「附件」時沒有附件分頁
  const showFiles = $derived(visibility?.attachments !== false);
  const showStatus = $derived(!!item?.case_status && isVisible('case_status', visibility));
  // 有內容、但在設定的表單欄位關閉的欄位：不說明的話會以為資料不見了
  const hiddenFilled = $derived.by(() => {
    const current = item;
    if (!current) return 0;
    return BASIC_PANELS.flatMap((panel) => [...panel.fields, ...(panel.sub?.fields ?? [])]).filter(
      (field) =>
        field !== 'is_recorded' && !isVisible(field, visibility) && hasValue(current, field)
    ).length;
  });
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

  function hasContent(panels: Panel[]): boolean {
    const current = item;
    if (!current) return false;
    return panels.some((panel) =>
      [...panel.fields, ...(panel.sub?.fields ?? [])].some(
        (field) => isVisible(field, visibility) && hasValue(current, field)
      )
    );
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

  function closeMenuOnOutside(event: MouseEvent) {
    if (menuOpen && !(event.target as HTMLElement).closest('.more')) menuOpen = false;
  }
</script>

<svelte:window
  onclick={closeMenuOnOutside}
  onkeydown={(event) => {
    if (event.key === 'Escape') menuOpen = false;
  }}
/>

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
          <h1 class="cp-t2">{item.name}</h1>
          <span class="cp-mono">{item.client_id}</span>
          {#if showStatus}
            <span class="tn-tag" class:tn-tag-success={item.case_status === '晤談中'}>
              {valueText('case_status', item.case_status)}
            </span>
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
        <div class="cp-cap">{headline}</div>
      </div>
      <span class="cp-sp"></span>
      <button
        type="button"
        class="tn-expand"
        aria-label={t('case.edit')}
        title={t('case.edit')}
        onclick={() => void editCase(caseId)}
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
          <path d="M4 20h4L19 9l-4-4L4 16zM13.5 6.5l4 4" />
        </svg>
        <span class="tn-expand-label">{t('case.edit')}</span>
      </button>
      <button
        type="button"
        class="tn-expand"
        aria-label={t('case.export')}
        title={t('case.export')}
        onclick={() => (exporting = true)}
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
      <div class="more">
        <button
          type="button"
          class="cp-ibtn"
          aria-label={t('case.more')}
          aria-haspopup="menu"
          aria-expanded={menuOpen ? 'true' : 'false'}
          onclick={() => (menuOpen = !menuOpen)}
        >
          <svg class="cp-i dots" viewBox="0 0 24 24" aria-hidden="true">
            <path d="M5 12h.01M12 12h.01M19 12h.01" />
          </svg>
        </button>
        {#if menuOpen}
          <div
            class="menu"
            role="menu"
            aria-label={t('case.more')}
            {@attach menuKeys({ close: () => (menuOpen = false) })}
          >
            <button type="button" role="menuitem" tabindex="-1" onclick={() => void togglePinned()}>
              {pinned ? t('case.more.unpin') : t('case.more.pin')}
            </button>
            <button
              type="button"
              role="menuitem"
              tabindex="-1"
              onclick={() => {
                menuOpen = false;
                pickingGroups = true;
              }}
            >
              {t('case.more.groups')}
            </button>
            <button
              type="button"
              role="menuitem"
              tabindex="-1"
              class="danger"
              onclick={() => {
                menuOpen = false;
                askDeleteCase();
              }}
            >
              {t('case.more.delete')}
            </button>
          </div>
        {/if}
      </div>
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
      {#if tab === 'records'}
        <div class="records">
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
              />
            {/if}
          </div>
          <CaseSummary {item} {visibility} />
        </div>
      {:else if tab === 'basic'}
        <div class="panels">
          {#each BASIC_PANELS as panel (panel.id)}
            <FieldPanel {panel} {item} {visibility} onopenfile={openFile} />
          {/each}
        </div>
        <div class="cp-row cp-cap note-line">
          <svg class="cp-i" viewBox="0 0 24 24" aria-hidden="true">
            <circle cx="12" cy="12" r="9" /><path d="M12 11v5M12 8h.01" />
          </svg>
          <span>
            {t('case.collapsed')}
            {#if hiddenFilled > 0}{plural('case.hiddenFilled', hiddenFilled)}{/if}
          </span>
        </div>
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
        {#if hasContent([...CLINICAL_MAIN, ...CLINICAL_SIDE])}
          <div class="clinical">
            {#if hasContent(CLINICAL_MAIN)}
              <div class="cp-col main-col">
                {#each CLINICAL_MAIN as panel (panel.id)}
                  <FieldPanel {panel} {item} {visibility} onopenfile={openFile} />
                {/each}
              </div>
            {/if}
            {#if hasContent(CLINICAL_SIDE)}
              <div class="cp-col side-col">
                {#each CLINICAL_SIDE as panel (panel.id)}
                  <FieldPanel {panel} {item} {visibility} onopenfile={openFile} />
                {/each}
              </div>
            {/if}
          </div>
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
    onexport={() => (exporting = true)}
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
    bind:item={viewing}
    caseName={item.name}
    {sessions}
    onfailed={(text) => (fileFailed = text)}
  />

  <GroupPicker bind:open={pickingGroups} {caseId} name={item.name} />

  {#if exporting}
    <ExportDialog
      {item}
      {sessions}
      beforeDelete={deletingCase}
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
  .more {
    position: relative;
  }
  .dots {
    stroke-width: 2.5;
  }
  .menu {
    position: absolute;
    right: 0;
    top: 40px;
    z-index: 5;
    min-width: 140px;
    padding: 6px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
    box-shadow: var(--shadow-md);
  }
  .menu button {
    display: block;
    width: 100%;
    padding: 8px 10px;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    font: inherit;
    font-size: 14px;
    color: var(--ink);
    text-align: left;
    white-space: nowrap;
    cursor: pointer;
  }
  .menu button:hover,
  .menu button:focus-visible {
    background: var(--surface-hover);
  }
  .menu .danger {
    color: var(--danger);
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
