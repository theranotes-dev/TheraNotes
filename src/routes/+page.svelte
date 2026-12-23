<!--
  今日（畫布 A0，今天沒有晤談時是 A35）：今天的晤談、待補紀錄、本週與備份狀態。
  哪一天有哪些晤談由 #lib/today/schedule.ts 推算；這裡負責讀資料與畫面。
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { resolve } from '$app/paths';
  import { caseMenu } from '#lib/case/caseActions.svelte.ts';
  import { valueText } from '#lib/case/values.ts';
  import { errorText } from '#lib/errors.ts';
  import { plural, t } from '#lib/i18n/index.svelte.ts';
  import {
    formatDayHeading,
    formatMonth,
    formatTime,
    formatWeekday,
    formatWeekdayBrief,
    toDate
  } from '#lib/i18n/format.ts';
  import {
    goToCalendar,
    goToSettings,
    openCase,
    startNewCase,
    startRecord
  } from '#lib/navigation.ts';
  import {
    BACKUP_FINISHED,
    backUpWhenDue,
    lastBackupAt,
    saveBackupChoices,
    type BackupSettings
  } from '#lib/settings/backup.ts';
  import '#lib/case/case.css';
  import {
    generalPreferences,
    loadGeneralPreferences,
    loadSchedulePreferences,
    schedulePreferences
  } from '#lib/preferences.svelte.ts';
  import {
    addDays,
    buildToday,
    dayIndex,
    excerpt,
    startOfWeek,
    todayRange,
    toLocalStamp,
    toYmd,
    type Slot,
    type TodayData
  } from '#lib/today/schedule.ts';
  import { shortcutText } from '#lib/shortcuts.ts';
  import type { Appointment, Case, Session } from '#lib/types.ts';
  import { openSearch } from '#lib/shell/search.svelte.ts';
  import { startTour } from '#lib/tour/tour.svelte.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import { contextMenu } from '#lib/ui/menu.svelte.ts';
  import { dismissProblem, showProblem, showToast } from '#lib/ui/toast.svelte.ts';

  let now = $state(new Date());
  let cases = $state<Case[]>([]);
  let appointments = $state<Appointment[]>([]);
  let data = $state<TodayData | null>(null);
  let backupDate = $state.raw<Date | null>(null);
  let backupFailed = $state(false);
  /** 讀到備份狀態之前不顯示這一塊 */
  let backupKnown = $state(false);
  /** 資料庫啟用過自動備份，但這台電腦還沒決定要不要備份時的設定 */
  let backupUndecided = $state.raw<BackupSettings | null>(null);
  let decidingBackup = $state(false);
  let failed = $state('');
  // 下一場的個案的上次晤談（給心理師在開始前回顧）
  let lastSession = $state<{ caseId: number; session: Session | null } | null>(null);

  let model = $derived(
    data
      ? buildToday({
          cases,
          appointments,
          data,
          now,
          pendingDays: schedulePreferences.pendingDays,
          sessionMinutes: schedulePreferences.sessionMinutes
        })
      : null
  );
  let nextSlot = $derived(model?.slots.find((slot) => slot.state === 'next') ?? null);
  let weekDays = $derived(Array.from({ length: 7 }, (_, i) => addDays(startOfWeek(now), i)));
  let busiestDay = $derived(Math.max(1, ...(model?.week.perDay ?? [])));

  async function load() {
    try {
      const [preferences] = await Promise.all([
        loadSchedulePreferences(),
        loadGeneralPreferences()
      ]);
      const range = todayRange(new Date(), preferences.pendingDays);
      const [caseList, appointmentList, todayData] = await Promise.all([
        invoke<Case[]>('list_cases'),
        invoke<Appointment[]>('list_appointments_by_date_range', {
          startDate: range.from,
          endDate: range.to
        }),
        invoke<TodayData>('today_data', range)
      ]);
      cases = caseList;
      appointments = appointmentList;
      data = todayData;
      now = new Date();
      failed = '';
    } catch (error) {
      console.error('讀取今日頁資料失敗:', error);
      failed = errorText(error);
    }
    await loadBackup();
  }

  async function loadBackup() {
    try {
      const settings = await invoke<BackupSettings>('get_backup_settings');
      backupDate = lastBackupAt(settings);
      backupFailed = settings.enabled && settings.last_failure !== null;
      backupUndecided = settings.enabled_elsewhere ? settings : null;
      backupKnown = true;
    } catch (error) {
      // 讀不到設定時也不會自動備份，不能沒有任何說明；原因寫在備份設定頁
      console.error('讀取備份狀態失敗:', error);
      backupFailed = true;
      backupUndecided = null;
      backupKnown = true;
    }
  }

  /** 決定這台電腦要不要自動備份。啟用時沿用原本的頻率與份數，並立即備份一次 */
  async function decideBackup(enabled: boolean) {
    const settings = backupUndecided;
    if (!settings || decidingBackup) return;
    decidingBackup = true;
    dismissProblem('today.backup');
    try {
      await saveBackupChoices({ ...settings, ...settings.enabled_elsewhere, enabled });
      if (enabled) {
        showToast(t('today.backup.turnedOn'));
        await backUpWhenDue();
      } else await loadBackup();
    } catch (error) {
      console.error('儲存備份設定失敗:', error);
      showProblem(t('settings.failed'), errorText(error), 'today.backup');
    } finally {
      decidingBackup = false;
    }
  }

  onMount(() => {
    void load();
    // 每半分鐘更新時間，讓「幾分鐘後」與已結束的狀態跟著走；換日時重新讀取
    const timer = setInterval(() => {
      const current = new Date();
      if (toYmd(current) !== toYmd(now)) void load();
      else now = current;
    }, 30_000);
    const reload = () => void load();
    window.addEventListener('focus', reload);
    window.addEventListener('cases-changed', reload);
    window.addEventListener(BACKUP_FINISHED, loadBackup);
    return () => {
      clearInterval(timer);
      window.removeEventListener('focus', reload);
      window.removeEventListener('cases-changed', reload);
      window.removeEventListener(BACKUP_FINISHED, loadBackup);
    };
  });

  // 下一場換人時讀取那位個案的上次晤談
  $effect(() => {
    const caseId = nextSlot?.caseId;
    const today = model?.date;
    if (!caseId || !today) {
      lastSession = null;
      return;
    }
    if (lastSession?.caseId === caseId) return;
    invoke<Session[]>('list_sessions', { caseId })
      .then((sessions) => {
        const previous = sessions
          .filter((session) => session.session_date < today)
          .sort((a, b) => b.session_date.localeCompare(a.session_date))[0];
        lastSession = { caseId, session: previous ?? null };
      })
      .catch((error) => {
        console.error('讀取上次晤談失敗:', error);
        lastSession = { caseId, session: null };
      });
  });

  let lastNotes = $derived(excerpt(lastSession?.session?.notes));
  let lastPsychologistNotes = $derived(excerpt(lastSession?.session?.psychologist_notes));

  /** 個案的右鍵選單（畫布 A109） */
  const menuFor = (caseId: number) =>
    contextMenu(() => {
      const item = cases.find((own) => own.id === caseId);
      return item ? caseMenu(item) : null;
    });

  function countdown(slot: Slot): string {
    const minutes = slot.minutesUntil;
    if (minutes <= 0) return t('today.slot.now');
    if (minutes < 60) return t('today.slot.inMinutes', { minutes });
    const hours = Math.floor(minutes / 60);
    const rest = minutes % 60;
    return rest === 0
      ? t('today.slot.inHours', { hours })
      : t('today.slot.inHoursMinutes', { hours, minutes: rest });
  }

  function sessionLine(slot: Slot): string {
    return slot.location
      ? t('today.slot.numberAt', { number: slot.number, location: slot.location })
      : t('today.slot.number', { number: slot.number });
  }

  function monthDay(value: string): string {
    const date = toDate(value);
    return date ? t('today.date', { month: formatMonth(date), day: date.getDate() }) : value;
  }

  /** 「今天 11:00」「昨天 18:40」「週四 19:00」（本週或接下來幾天）或「12 月 10 日 19:00」 */
  function when(dateValue: string | Date, time: string): string {
    const date = toDate(dateValue);
    if (!date) return time;
    const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
    const days = Math.round(
      (new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime() - today.getTime()) /
        86_400_000
    );
    if (days === 0) return t('today.when.today', { time });
    if (days === -1) return t('today.when.yesterday', { time });
    // 只有本週之內與接下來幾天用星期幾表示；上週的要寫出日期，才不會和本週的同一天混淆
    const sinceWeekStart = dayIndex(now, startOfWeek(now));
    if (days >= -sinceWeekStart && days < 7) {
      return t('today.when.weekday', { weekday: formatWeekday(date), time });
    }
    return t('today.when.date', { month: formatMonth(date), day: date.getDate(), time });
  }

  function weekSummary(week: NonNullable<typeof model>['week']): string {
    const { total, leaves, moved } = week;
    if (leaves && moved) return plural('today.week.summary.both', total, { total, leaves, moved });
    if (leaves) return plural('today.week.summary.leaves', total, { total, leaves });
    if (moved) return plural('today.week.summary.moved', total, { total, moved });
    return plural('today.week.summary', total, { total });
  }

  async function unhide(caseId: number, sessionDate: string) {
    try {
      await invoke('restore_pending_record', { caseId, sessionDate });
      await load();
    } catch (error) {
      console.error('復原隱藏失敗:', error);
      showProblem(t('common.undoFailed'), t('today.unhideFailed.next'));
    }
  }

  async function hide(slot: Slot) {
    if (!model) return;
    // 永久隱藏時不設期限
    const { hideForever, hideHours } = generalPreferences;
    const until = hideForever ? null : new Date(Date.now() + hideHours * 3_600_000);
    dismissProblem('today.hideFailed');
    try {
      await invoke('dismiss_pending_record', {
        caseId: slot.caseId,
        sessionDate: model.date,
        hiddenUntil: until && toLocalStamp(until)
      });
      const sessionDate = model.date;
      showToast(
        hideForever
          ? t('today.hiddenForever')
          : plural('today.hidden', hideHours, { hours: hideHours }),
        {
          action: { label: t('common.undo'), run: () => unhide(slot.caseId, sessionDate) }
        }
      );
      await load();
    } catch (error) {
      console.error('隱藏待補紀錄失敗:', error);
      showProblem(t('today.hideFailed'), t('common.tryAgainLater'), 'today.hideFailed');
    }
  }
</script>

<div class="screen">
  <header class="top">
    <button type="button" class="tn-search find" data-tour="search" onclick={() => openSearch()}>
      <svg
        viewBox="0 0 24 24"
        width="18"
        height="18"
        fill="none"
        stroke="currentColor"
        stroke-width="1.75"
        stroke-linecap="round"
        aria-hidden="true"
      >
        <circle cx="11" cy="11" r="7" /><path d="M20 20l-4-4" />
      </svg>
      <span class="find-text">{t('search.placeholder')}</span>
      <span class="tn-kbd" aria-hidden="true">{shortcutText('search')}</span>
    </button>
    <span class="sp"></span>
    <button
      class="tn-expand"
      aria-label={t('cases.new')}
      title={t('cases.new')}
      onclick={startNewCase}
    >
      <svg
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="2.25"
        stroke-linecap="round"
        aria-hidden="true"
      >
        <path d="M12 5v14M5 12h14" />
      </svg>
      <span class="tn-expand-label">{t('cases.new')}</span>
    </button>
  </header>
  <main class="content">
    <section class="main" data-tour={model || failed ? 'today' : undefined}>
      <div class="title">
        <h1>{t('today.title')}</h1>
        <span class="date">{formatDayHeading(now)}</span>
        <span class="sp"></span>
        {#if model && model.slots.length > 0}
          <span class="cap">
            {plural('today.summary', model.slots.length, { done: model.doneCount })}
          </span>
        {/if}
      </div>

      {#if failed}
        <Alert tone="danger" title={t('today.failed')}>
          {failed}
          {#snippet actions()}
            <Button onclick={load}>{t('today.retry')}</Button>
          {/snippet}
        </Alert>
      {/if}

      {#if !model}
        {#if !failed}
          <div class="pane waiting"><Loader label={t('today.loading')} /></div>
        {/if}
      {:else if cases.length === 0}
        <!-- 第一次使用，還沒有任何個案（畫布 A34） -->
        <div class="pane empty">
          <span class="empty-icon">
            <svg
              viewBox="0 0 24 24"
              width="24"
              height="24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.75"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <circle cx="9" cy="8" r="3.5" />
              <path
                d="M2.5 20a6.5 6.5 0 0 1 13 0M16 4.6a3.5 3.5 0 0 1 0 6.8M18 14a6.5 6.5 0 0 1 3.5 6"
              />
            </svg>
          </span>
          <h2>{t('today.noCases.title')}</h2>
          <p class="cap">{t('today.noCases.body')}</p>
          <div class="empty-actions">
            <Button variant="primary" onclick={startNewCase}>
              <svg
                viewBox="0 0 24 24"
                width="18"
                height="18"
                fill="none"
                stroke="currentColor"
                stroke-width="1.75"
                stroke-linecap="round"
                aria-hidden="true"
              >
                <path d="M12 5v14M5 12h14" />
              </svg>
              {t('cases.new')}
            </Button>
            <Button onclick={startTour}>{t('today.noCases.tour')}</Button>
          </div>
        </div>
      {:else if model.slots.length === 0}
        <div class="pane empty">
          <span class="empty-icon">
            <svg
              viewBox="0 0 24 24"
              width="26"
              height="26"
              fill="none"
              stroke="currentColor"
              stroke-width="1.75"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <rect x="3.5" y="5" width="17" height="15" rx="2.5" />
              <path d="M3.5 10h17M8 3v4M16 3v4" />
            </svg>
          </span>
          <h2>{t('today.empty.title')}</h2>
          {#if model.next}
            <p class="cap">
              {t('today.empty.next', {
                when: when(model.next.date, model.next.time),
                name: model.next.name
              })}
            </p>
          {/if}
          <div class="empty-actions">
            <Button onclick={goToCalendar}>{t('today.openCalendar')}</Button>
          </div>
        </div>
      {:else}
        {#each model.slots as slot (slot.caseId + slot.time)}
          <div class="slot">
            <time class:current={slot.state === 'next'}>{slot.time}</time>
            {#if slot.state === 'next'}
              <div class="note next" role="group" oncontextmenu={menuFor(slot.caseId)}>
                <div class="row">
                  <div class="who">
                    <div class="name-line">
                      <b class="big">{slot.name}</b>
                      <span class="mono">{slot.clientId}</span>
                      <span class="tn-tag tn-tag-brand">{countdown(slot)}</span>
                      {#if slot.risk}
                        <span
                          class="tn-tag"
                          class:tn-tag-warning={slot.risk === '中'}
                          class:tn-tag-danger={slot.risk === '高'}
                        >
                          {t('today.risk', { level: valueText('risk_level', slot.risk) })}
                        </span>
                      {/if}
                    </div>
                    <span class="cap">{sessionLine(slot)}</span>
                  </div>
                  <span class="sp"></span>
                  <Button href={resolve('/cases/[id=integer]', { id: slot.caseId })}>
                    {t('today.slot.openCase')}
                  </Button>
                  <Button
                    variant="primary"
                    onclick={() => startRecord(slot.caseId, { date: model.date, time: slot.time })}
                  >
                    {t('today.slot.write')}
                  </Button>
                </div>
                {#if lastSession?.caseId === slot.caseId && lastSession.session && (lastNotes || lastPsychologistNotes)}
                  <div class="last">
                    <div class="over">
                      {t('today.last.heading', {
                        date: monthDay(lastSession.session.session_date)
                      })}
                    </div>
                    {#if lastNotes}<p class="clamp">{lastNotes}</p>{/if}
                    {#if lastPsychologistNotes}
                      <p class="cap clamp">
                        {t('today.last.psychologist', { text: lastPsychologistNotes })}
                      </p>
                    {/if}
                  </div>
                {/if}
              </div>
            {:else}
              <div
                class="note row"
                class:pending={slot.state === 'pending'}
                role="group"
                oncontextmenu={menuFor(slot.caseId)}
              >
                <div class="who">
                  <div class="name-line">
                    <b>{slot.name}</b>
                    <span class="mono">{slot.clientId}</span>
                  </div>
                  {#if slot.state === 'done'}
                    <span class="cap">{t('today.slot.doneRecorded')}</span>
                  {:else if slot.state === 'pending'}
                    <span class="pending-text">{t('today.slot.donePending')}</span>
                  {:else if slot.state === 'hidden'}
                    <span class="cap">{t('today.slot.ended')}</span>
                  {:else}
                    <span class="cap">{sessionLine(slot)}</span>
                  {/if}
                </div>
                <span class="sp"></span>
                {#if slot.state === 'done'}
                  <Button variant="ghost" onclick={() => openCase(slot.caseId)}>
                    {t('today.slot.viewRecord')}
                  </Button>
                {:else if slot.state === 'pending' || slot.state === 'hidden'}
                  {#if slot.state === 'pending' && generalPreferences.showHideButton}
                    <Button
                      variant="ghost"
                      title={generalPreferences.hideForever
                        ? t('today.slot.hide.titleForever')
                        : plural('today.slot.hide.title', generalPreferences.hideHours, {
                            hours: generalPreferences.hideHours
                          })}
                      onclick={() => hide(slot)}
                    >
                      {t('today.slot.hide')}
                    </Button>
                  {/if}
                  <Button
                    onclick={() => startRecord(slot.caseId, { date: model.date, time: slot.time })}
                  >
                    {t('today.slot.write')}
                  </Button>
                {:else}
                  <Button variant="ghost" onclick={() => openCase(slot.caseId)}>
                    {t('today.slot.details')}
                  </Button>
                {/if}
              </div>
            {/if}
          </div>
        {/each}
      {/if}
    </section>

    {#if model}
      <aside class="side">
        <div class="pane panel" class:tight={model.pending.length === 0}>
          <div class="row">
            <h2>{t('today.pending.title')}</h2>
            {#if model.pending.length > 0}
              <span class="tn-tag tn-tag-warning">
                {t('today.pending.count', { count: model.pending.length })}
              </span>
            {/if}
          </div>
          {#if model.pending.length === 0}
            <p class="cap">{t('today.pending.none')}</p>
          {:else}
            <ul class="pending-list">
              {#each model.pending as item (item.caseId + item.date)}
                <li>
                  <button
                    class="item"
                    aria-label={t('today.pending.write', {
                      name: item.name,
                      when: when(item.date, item.time)
                    })}
                    oncontextmenu={menuFor(item.caseId)}
                    onclick={() => startRecord(item.caseId, { date: item.date, time: item.time })}
                  >
                    <b>{item.name}</b>
                    {#if item.risk === '高'}
                      <span class="tn-tag tn-tag-danger">
                        {t('today.risk', { level: valueText('risk_level', item.risk) })}
                      </span>
                    {/if}
                    <span class="sp"></span>
                    <span class="cap">{when(item.date, item.time)}</span>
                  </button>
                </li>
              {/each}
            </ul>
          {/if}
        </div>

        {#if model.week.total > 0}
          <div class="pane panel">
            <h2>{t('today.week.title')}</h2>
            <div class="bars" role="img" aria-label={t('today.week.chart')}>
              {#each model.week.perDay as count, i (i)}
                <span
                  class="bar"
                  class:today={i === model.week.todayIndex}
                  style:height={`${count === 0 ? 3 : Math.max(12, Math.round((count / busiestDay) * 48))}px`}
                  title={t('today.week.day', { weekday: formatWeekday(weekDays[i]), count })}
                ></span>
              {/each}
            </div>
            <div class="days cap" aria-hidden="true">
              {#each weekDays as day, i (i)}
                <span class:today={i === model.week.todayIndex}>
                  {formatWeekdayBrief(day)}
                </span>
              {/each}
            </div>
            <p class="cap">{weekSummary(model.week)}</p>
            <div><Button onclick={goToCalendar}>{t('today.openCalendar')}</Button></div>
          </div>
        {/if}

        {#if backupUndecided}
          <!-- 換了電腦或重新安裝過：不說明的話會以為仍在自動備份 -->
          <div class="pane panel">
            <h2>{t('today.backup.title')}</h2>
            <p class="cap">{t('today.backup.undecided')}</p>
            <div class="decide">
              <Button
                variant="primary"
                disabled={decidingBackup}
                onclick={() => void decideBackup(true)}
              >
                {t('today.backup.turnOn')}
              </Button>
              <Button disabled={decidingBackup} onclick={() => void decideBackup(false)}>
                {t('today.backup.notHere')}
              </Button>
            </div>
          </div>
        {:else if backupKnown && !backupDate && !backupFailed}
          <!-- 從未備份過（畫布 A34） -->
          <div class="pane panel">
            <h2>{t('today.backup.title')}</h2>
            <p class="cap">{t('today.backup.never')}</p>
            <div>
              <Button onclick={() => goToSettings('backup')}>{t('today.backup.settings')}</Button>
            </div>
          </div>
        {:else if backupKnown}
          <div class="pane backup">
            <span class="dot" class:never={backupFailed}></span>
            <b>
              {#if backupFailed}
                {t('today.backup.failed')}
              {:else if backupDate}
                {t('today.backup.done', { when: when(backupDate, formatTime(backupDate)) })}
              {/if}
            </b>
            {#if backupFailed}
              <button type="button" class="cp-link" onclick={() => goToSettings('backup')}>
                {t('today.backup.view')}
              </button>
            {/if}
          </div>
        {/if}
      </aside>
    {/if}
  </main>
</div>

<style>
  .decide {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .screen {
    display: flex;
    flex-direction: column;
    min-height: 100%;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 64px;
    padding: 0 32px;
    border-bottom: 1px solid var(--line);
    flex: none;
  }
  .sp {
    flex: 1;
  }
  /* 看起來是搜尋框，按下後在搜尋視窗裡輸入 */
  .find {
    flex: 0 1 520px;
    min-width: 0;
    font: inherit;
    color: var(--ink-muted);
    text-align: left;
    cursor: text;
  }
  .find svg {
    flex: none;
  }
  .find:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: 1px;
  }
  .find-text {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .content {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 32px;
    padding: 28px 32px;
  }
  .main {
    display: flex;
    flex-direction: column;
    gap: 16px;
    flex: 999 1 560px;
    min-width: 0;
  }
  /* 放在右側時一列只容得下一張卡片；視窗較窄、移到下方時左右並排 */
  .side {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 16px;
    flex: 1 1 320px;
    min-width: 0;
  }
  .side > * {
    flex: 1 1 280px;
    min-width: 0;
    box-sizing: border-box;
  }
  .title {
    display: flex;
    align-items: baseline;
    gap: 12px;
  }
  h1 {
    margin: 0;
    font: var(--text-h2);
  }
  h2 {
    margin: 0;
    font: var(--text-h3);
  }
  .date {
    font-size: 15px;
    line-height: 1.45;
    color: var(--ink-muted);
  }
  .cap {
    margin: 0;
    font-size: 13px;
    line-height: 1.45;
    color: var(--ink-muted);
  }
  .mono {
    font-family: var(--font-mono);
    font-size: 13px;
    color: var(--ink-muted);
  }
  .over {
    font: var(--text-overline);
    letter-spacing: 0.08em;
    color: var(--ink-muted);
    margin-bottom: 4px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .pane {
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius-lg);
  }
  .waiting {
    display: grid;
    place-content: center;
    padding: 56px 32px;
  }

  /* 今天的場次 */
  .slot {
    display: grid;
    grid-template-columns: 64px minmax(0, 1fr);
    gap: 16px;
    align-items: start;
  }
  .slot time {
    font-family: var(--font-mono);
    font-size: 14px;
    color: var(--ink-muted);
    padding-top: 16px;
    text-align: right;
  }
  .slot time.current {
    color: var(--brand-strong);
    font-weight: 600;
  }
  .note {
    padding: 14px 18px;
    border: 1px solid var(--line);
    border-radius: var(--radius-lg);
    background: var(--surface);
    min-width: 0;
  }
  .note.row {
    flex-wrap: wrap;
  }
  .note.pending {
    border-color: var(--warning);
    background: var(--warning-soft);
  }
  .note.pending .mono {
    color: var(--ink);
  }
  .pending-text {
    font-size: 13px;
    font-weight: 500;
    color: var(--warning);
  }
  .note.next {
    display: flex;
    flex-direction: column;
    gap: 12px;
    border: 2px solid var(--brand-strong);
    box-shadow: var(--shadow-md);
  }
  .note.next > .row {
    flex-wrap: wrap;
  }
  .who {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .name-line {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }
  .name-line b {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .big {
    font-size: 18px;
  }
  .last {
    padding: 12px 14px;
    border-radius: var(--radius-md);
    background: var(--bg-subtle);
  }
  .last p {
    margin: 0;
    font-size: 14px;
    line-height: 1.7;
    color: var(--ink);
  }
  .last p.cap {
    margin-top: 6px;
    font-size: 13px;
    line-height: 1.45;
    color: var(--ink-muted);
  }
  /* 上次晤談只顯示前幾行，完整內容在個案頁 */
  .clamp {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    overflow: hidden;
  }

  /* 今天沒有晤談 */
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 10px;
    padding: 56px 32px;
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
  .empty .cap {
    max-width: 420px;
  }
  .empty-actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 12px;
    margin-top: 8px;
  }

  /* 右欄 */
  .panel {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 18px 20px;
  }
  .panel.tight {
    gap: 8px;
  }
  .pending-list {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .pending-list li + li {
    border-top: 1px solid var(--line);
  }
  .item {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 8px 0;
    border: 0;
    background: transparent;
    font: inherit;
    color: inherit;
    text-align: left;
    cursor: pointer;
  }
  .item b {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .item .cap {
    flex: none;
  }
  .item:hover b {
    color: var(--brand-strong);
  }
  .item:focus-visible {
    outline: 2px solid var(--brand-strong);
    outline-offset: 2px;
    border-radius: var(--radius-sm, 6px);
  }
  .bars {
    display: flex;
    align-items: flex-end;
    gap: 6px;
    height: 56px;
  }
  .bar {
    flex: 1;
    border-radius: 4px;
    background: var(--line);
  }
  .bar.today {
    background: var(--brand);
  }
  .days {
    display: flex;
    gap: 6px;
    text-align: center;
  }
  .days span {
    flex: 1;
  }
  .days .today {
    color: var(--brand-strong);
    font-weight: 700;
  }
  .backup {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 14px 20px;
  }
  .backup b {
    font-size: 14px;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--success);
    flex: none;
  }
  .dot.never {
    background: var(--line-strong);
  }
</style>
