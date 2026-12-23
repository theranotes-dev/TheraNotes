<!--
  行事曆（畫布 A2、A37）：一週的晤談與其他行程，點選晤談可開啟個案、寫紀錄、本週改期、本週請假。
  右側是本週調整、時間不固定的個案（拖到格子裡排進這一週）與圖例。
  拖曳色塊改時間、拖曳上下緣改長度、在空白處點按或拖曳新增行程（A112、A113），計算在 ./drag.ts。
  一週的內容由 ./week.ts 推算；這裡負責讀資料、畫面與寫入。
  畫布上的「外部行事曆」一區等 Google／Apple 行事曆連結做好才放。
-->
<script lang="ts">
  import { onMount, tick } from 'svelte';
  import type { Attachment } from 'svelte/attachments';
  import { invoke } from '@tauri-apps/api/core';
  import { errorText } from '#lib/errors.ts';
  import { t } from '#lib/i18n/index.svelte.ts';
  import { formatMonth, formatWeekday, formatWeekdayBrief, formatYmd } from '#lib/i18n/format.ts';
  import { notifyCasesChanged, openCase, startRecord, takeShownEvent } from '#lib/navigation.ts';
  import { loadSchedulePreferences, schedulePreferences } from '#lib/preferences.svelte.ts';
  import { matchCalendarShortcut } from '#lib/shortcuts.ts';
  import { addDays, normalizeTime, parseYmd, startOfWeek, toYmd } from '#lib/today/schedule.ts';
  import type { Appointment, Case } from '#lib/types.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import ColumnResizer from '#lib/ui/ColumnResizer.svelte';
  import { columnCss } from '#lib/ui/columnWidths.svelte.ts';
  import {
    closeMenu,
    contextMenu,
    currentMenu,
    toggleMenu,
    type MenuContent,
    type MenuEntry
  } from '#lib/ui/menu.svelte.ts';
  import { startsDrag } from '#lib/ui/pointerDrag.ts';
  import { dismissToast, isLatestAction, showToast } from '#lib/ui/toast.svelte.ts';
  import '#lib/case/case.css';
  import {
    addEvent,
    deleteEvent,
    listEvents,
    replaceWeek,
    updateEvent,
    type EventInput
  } from './calendarData.ts';
  import {
    clickedSpan,
    drawnSpan,
    movedSpan,
    resizedSpan,
    sameSpan,
    spanEnd,
    untilMidnight,
    type Edge,
    type Span
  } from './drag.ts';
  import { loadShownFields } from '#lib/case/caseFields.ts';
  import type { CaseChanges } from '#lib/case/caseEdit.svelte.ts';
  import ScheduleEditor from '#lib/case/ScheduleEditor.svelte';
  import AdjustOnceDialog from './AdjustOnceDialog.svelte';
  import EventDialog from './EventDialog.svelte';
  import { gridPointer } from './gridPointer.ts';
  import { adjustOnce, inputOf, moveSeries, restoreOnce, type EventSlot } from './repeat.ts';
  import RepeatScopeDialog, { type Scope } from './RepeatScopeDialog.svelte';
  import RescheduleDialog from './RescheduleDialog.svelte';
  import {
    blockBox,
    buildWeek,
    DURATION_MAX,
    endTime,
    HOUR_HEIGHT,
    isoWeek,
    leaveRows,
    rescheduleRows,
    type AppointmentInput,
    type CalendarEvent,
    type EventBlock,
    type FlexibleItem,
    type Placed,
    type SessionBlock,
    type Slot
  } from './week.ts';

  // 這一週的第一天（依設定的每週起始日）
  let firstDay = $state(startOfWeek(new Date()));
  let now = $state(new Date());
  let cases = $state<Case[]>([]);
  let appointments = $state<Appointment[]>([]);
  let events = $state<CalendarEvent[]>([]);
  let loaded = $state(false);
  let loadFailed = $state('');
  let actionFailed = $state('');

  let model = $derived(
    buildWeek({
      cases,
      appointments,
      events,
      firstDay,
      now,
      sessionMinutes: schedulePreferences.sessionMinutes
    })
  );
  let today = $derived(toYmd(now));
  let isThisWeek = $derived(toYmd(firstDay) === toYmd(startOfWeek(now)));
  // ISO 週次以週一起算，取這一週的週三來算，週日開始時也落在同一週
  let week = $derived(isoWeek(addDays(firstDay, 3)));
  let lastDay = $derived(addDays(firstDay, 6));
  let hours = $derived(
    Array.from({ length: model.endHour - model.startHour }, (_, i) => model.startHour + i)
  );
  let gridHeight = $derived((model.endHour - model.startHour) * HOUR_HEIGHT);
  let byId = $derived(new Map(cases.map((item) => [item.id, item])));
  let columns = $derived(model.dates.map((date, index) => ({ date, blocks: model.days[index] })));

  let title = $derived(
    firstDay.getMonth() === lastDay.getMonth()
      ? t('calendar.range', {
          month: formatMonth(firstDay),
          day: firstDay.getDate(),
          endDay: lastDay.getDate()
        })
      : t('calendar.rangeAcross', {
          month: formatMonth(firstDay),
          day: firstDay.getDate(),
          endMonth: formatMonth(lastDay),
          endDay: lastDay.getDate()
        })
  );
  // 路徑上的月份跟著週次所屬的年月（該週的星期四）
  let crumbMonth = $derived(addDays(firstDay, 3));

  // 讀取：快速切換週次時，只採用最後一次的結果
  let request = 0;
  async function load() {
    const id = ++request;
    const from = toYmd(firstDay);
    const to = toYmd(addDays(firstDay, 6));
    try {
      await loadSchedulePreferences();
      const [caseList, appointmentList, eventList] = await Promise.all([
        invoke<Case[]>('list_cases'),
        invoke<Appointment[]>('list_appointments_by_date_range', {
          startDate: from,
          endDate: to
        }),
        listEvents(from, to)
      ]);
      if (id !== request) return;
      cases = caseList;
      appointments = appointmentList;
      events = eventList;
      now = new Date();
      loadFailed = '';
    } catch (error) {
      if (id !== request) return;
      console.error('讀取行事曆失敗:', error);
      loadFailed = errorText(error);
    }
    loaded = true;
  }

  $effect(() => {
    void firstDay;
    void load();
  });

  // ---- 從搜尋結果過來 ----

  /** 讀到那一週之後要移到的行程 */
  let shownKey = $state<string | null>(null);

  async function goToShownEvent() {
    const shown = takeShownEvent();
    const day = shown && parseYmd(shown.date);
    if (!shown || !day) return;
    // 每週起始日讀到之後，才知道這一天在哪一週
    await loadSchedulePreferences().catch(() => undefined);
    firstDay = startOfWeek(day);
    shownKey = shown.key;
  }

  onMount(() => {
    void goToShownEvent();
    const onShow = () => void goToShownEvent();
    window.addEventListener('show-event', onShow);
    const timer = setInterval(() => (now = new Date()), 30_000);
    const reload = () => void load();
    window.addEventListener('focus', reload);
    window.addEventListener('cases-changed', reload);
    window.addEventListener('case-deleted', reload);
    return () => {
      clearInterval(timer);
      window.removeEventListener('show-event', onShow);
      window.removeEventListener('focus', reload);
      window.removeEventListener('cases-changed', reload);
      window.removeEventListener('case-deleted', reload);
    };
  });

  // 格線往前延伸時（有 08:00 以前的行程），一開始仍捲到 08:00
  let scroller = $state<HTMLDivElement>();
  let body = $state<HTMLDivElement>();
  let scrolledFor = '';
  $effect(() => {
    const key = `${toYmd(firstDay)}|${model.startHour}`;
    if (!loaded || !scroller || scrolledFor === key) return;
    scrolledFor = key;
    // 視窗較窄時格線不自己捲動，由外層一起捲
    const target = scroller.scrollHeight > scroller.clientHeight ? scroller : body;
    target?.scrollTo?.({ top: Math.max(0, (8 - model.startHour) * HOUR_HEIGHT) });
  });

  // 從搜尋結果過來時，那一週讀到之後把焦點放在行程上：看得出是哪一個，按 Enter 就能開啟。
  // 要排在上面捲到 08:00 的後面
  $effect(() => {
    if (!shownKey || !loaded || !scroller || !model.dates.length) return;
    const block = scroller.querySelector<HTMLElement>(`[data-key="${shownKey}"]`);
    if (!block) return;
    shownKey = null;
    block.scrollIntoView?.({ block: 'center' });
    block.focus({ preventScroll: true });
  });

  function goWeek(offset: number) {
    firstDay = addDays(firstDay, offset * 7);
  }

  function slotText(date: string, time: string) {
    return t('calendar.slot', { weekday: formatWeekday(date), time });
  }

  // ---- 寫入與復原 ----

  /** 最後一個可以復原的變更。訊息消失後，仍可在這一頁按 Ctrl Z 復原 */
  let lastUndo: { toast: number; run: () => Promise<boolean> } | null = null;

  function offerUndo(message: string, undo: () => Promise<unknown>) {
    const entry = {
      toast: 0,
      run: async () => {
        if (lastUndo === entry) lastUndo = null;
        try {
          await undo();
          await load();
          return true;
        } catch (error) {
          console.error('復原失敗:', error);
          actionFailed = errorText(error);
          return false;
        }
      }
    };
    entry.toast = showToast(message, {
      action: { label: t('common.undo'), run: async () => void (await entry.run()) }
    });
    lastUndo = entry;
  }

  async function undoLast() {
    // 之後從側欄做了別的操作時，不可復原使用者以為的另一個變更
    if (!lastUndo || !isLatestAction(lastUndo.toast)) return;
    dismissToast(lastUndo.toast);
    if (await lastUndo.run()) showToast(t('calendar.undone'));
  }

  /** 寫入一個變更並重新讀取；成功後顯示訊息，並附「復原」 */
  async function change(
    write: () => Promise<{ message: string; undo: () => Promise<unknown> }>
  ): Promise<boolean> {
    try {
      const { message, undo } = await write();
      await load();
      actionFailed = '';
      offerUndo(message, undo);
      return true;
    } catch (error) {
      console.error('更新行事曆失敗:', error);
      actionFailed = errorText(error);
      return false;
    }
  }

  /** 把個案這一週的調整換成 rows */
  function apply(caseId: number, rows: AppointmentInput[], message: string) {
    const from = toYmd(firstDay);
    const to = toYmd(addDays(firstDay, 6));
    return change(async () => {
      const previous = await replaceWeek(caseId, from, to, rows);
      return { message, undo: () => replaceWeek(caseId, from, to, previous) };
    });
  }

  // ---- 修改固定時段：與個案頁相同的小視窗，貼著點選的晤談 ----

  let slotEditing = $state.raw<{ item: Case; anchor: HTMLElement; flexible: boolean } | null>(null);

  async function openSlotEditor(block: SessionBlock & { key: string }) {
    const item = byId.get(block.caseId);
    const shown = await loadShownFields(block.caseId);
    const anchor = document.querySelector<HTMLElement>(`[data-key="${CSS.escape(block.key)}"]`);
    if (item && anchor) {
      slotEditing = { item, anchor, flexible: shown?.is_flexible_time !== false };
    }
  }

  function closeSlotEditor(refocus: boolean) {
    const anchor = slotEditing?.anchor;
    slotEditing = null;
    if (refocus) anchor?.focus();
  }

  async function saveSlot(caseId: number, changes: CaseChanges) {
    const write = async (values: CaseChanges) => {
      const before = await invoke<CaseChanges>('update_case_fields', { caseId, changes: values });
      notifyCasesChanged();
      return before;
    };
    const before = await write(changes);
    await load();
    actionFailed = '';
    // 離開時才存入的話，小視窗可能已經換成另一位個案
    if (slotEditing?.item.id === caseId) slotEditing = null;
    offerUndo(t('case.fieldUpdated', { label: t('caseField.schedule') }), () => write(before));
  }

  function markLeave(block: SessionBlock) {
    const item = byId.get(block.caseId);
    if (!item) return;
    void apply(item.id, leaveRows(item, block), t('calendar.toast.leave', { name: item.name }));
  }

  function restore(caseId: number, hasSlot: boolean) {
    const item = byId.get(caseId);
    if (!item) return;
    void apply(
      caseId,
      [],
      hasSlot
        ? t('calendar.toast.restored', { name: item.name })
        : t('calendar.toast.unscheduled', { name: item.name })
    );
  }

  function scheduleAt(item: Case, slot: Slot & { duration: number }) {
    const message = item.is_flexible_time
      ? t('calendar.toast.scheduled', { name: item.name, slot: slotText(slot.date, slot.time) })
      : t('calendar.toast.moved', { name: item.name, slot: slotText(slot.date, slot.time) });
    return apply(item.id, rescheduleRows(item, slot), message);
  }

  // ---- 改期視窗 ----

  let rescheduling = $state(false);
  let rescheduleCase = $state<Case | null>(null);
  let rescheduleCurrent = $state<(Slot & { duration: number }) | null>(null);

  function openReschedule(caseId: number, current: (Slot & { duration: number }) | null) {
    rescheduleCase = byId.get(caseId) ?? null;
    rescheduleCurrent = current;
    rescheduling = rescheduleCase !== null;
  }

  // ---- 選單：點選晤談，或在晤談、行程與空白處按右鍵 ----

  function restoreItem(caseId: number, hasSlot: boolean): MenuEntry {
    return {
      label: hasSlot ? t('calendar.restore') : t('calendar.menu.cancelSchedule'),
      run: () => restore(caseId, hasSlot)
    };
  }

  function sessionMenu(block: Placed & SessionBlock): MenuContent {
    const items: MenuEntry[] = [
      { label: t('calendar.menu.open'), run: () => openCase(block.caseId) }
    ];
    if (block.kind !== 'leave') {
      items.push(
        {
          label: t('calendar.menu.record'),
          run: () => startRecord(block.caseId, { date: block.date, time: block.time })
        },
        'separator',
        { label: t('calendar.menu.reschedule'), run: () => openReschedule(block.caseId, block) },
        { label: t('calendar.menu.leave'), run: () => markLeave(block) }
      );
      if (block.adjusted) items.push(restoreItem(block.caseId, block.hasSlot));
    } else {
      items.push('separator', restoreItem(block.caseId, block.hasSlot));
    }
    if (block.hasSlot) {
      items.push('separator', {
        label: t('calendar.menu.editSlot'),
        run: () => void openSlotEditor(block)
      });
    }
    return {
      heading: t('calendar.menu.heading', {
        name: block.name,
        slot: slotText(block.date, block.time)
      }),
      items
    };
  }

  function eventMenu(block: EventBlock): MenuContent {
    const { event } = block;
    const items: MenuEntry[] = [
      { label: t('calendar.menu.editEvent'), run: () => openEvent(block) },
      { label: t('calendar.menu.copyEvent'), run: () => copyEvent(block) }
    ];
    if (block.adjusted) {
      items.push({ label: t('calendar.menu.restoreEvent'), run: () => restoreEvent(block) });
    }
    items.push('separator', {
      label:
        event.repeat_rule === 'none'
          ? t('calendar.menu.deleteEvent')
          : t('calendar.menu.deleteSeries'),
      danger: true,
      run: () => removeEvent(event)
    });
    return {
      heading: t('calendar.menu.heading', {
        name: event.title,
        slot: slotText(block.date, block.time)
      }),
      items
    };
  }

  const blockMenu = (block: Placed) =>
    block.type === 'event' ? eventMenu(block) : sessionMenu(block);

  function flexibleMenu(entry: FlexibleItem): MenuContent {
    const block = model.days
      .flat()
      .find(
        (item): item is Placed & SessionBlock =>
          item.type === 'session' && item.caseId === entry.caseId
      );
    const items: MenuEntry[] = [
      { label: t('calendar.menu.open'), run: () => openCase(entry.caseId) },
      'separator'
    ];
    if (entry.state === 'unscheduled') {
      items.push({
        label: t('calendar.menu.schedule'),
        run: () => openReschedule(entry.caseId, null)
      });
    } else if (entry.state === 'scheduled' && block) {
      items.push(
        { label: t('calendar.menu.reschedule'), run: () => openReschedule(entry.caseId, block) },
        { label: t('calendar.menu.leave'), run: () => markLeave(block) },
        restoreItem(entry.caseId, false)
      );
    } else {
      items.push(restoreItem(entry.caseId, false));
    }
    const heading = entry.slot
      ? t('calendar.menu.heading', {
          name: entry.name,
          slot: slotText(entry.slot.date, entry.slot.time)
        })
      : entry.name;
    return { heading, items };
  }

  /** 空白處：按下的位置就是開始時間 */
  function emptyMenu(event: MouseEvent, date: string): MenuContent {
    const span = clickedSpan(date, pointer.minutesAt(event.clientY));
    const waiting = model.flexible.filter((entry) => entry.state === 'unscheduled');
    return {
      heading: slotText(span.date, span.time),
      items: [
        { label: t('calendar.menu.newHere'), run: () => newEventAt(span) },
        {
          label: t('calendar.menu.scheduleHere'),
          disabled: waiting.length === 0,
          items: waiting.map((entry) => ({
            label: entry.name,
            run: () => scheduleFlexible(entry.caseId, span)
          }))
        },
        'separator',
        { label: t('calendar.backToThisWeek'), disabled: isThisWeek, run: goToThisWeek }
      ]
    };
  }

  /** 這個元素的選單是否開著 */
  const menuFor = (key: string) => currentMenu()?.anchor?.dataset.key === key;

  function openBlock(event: MouseEvent, block: Placed) {
    if (block.type === 'event') openEvent(block);
    else toggleMenu(event.currentTarget as HTMLElement, sessionMenu(block));
  }

  // ---- 其他行程 ----

  let eventOpen = $state(false);
  let editing = $state<EventBlock | null>(null);
  let eventDefaults = $state({ title: '', notes: '', date: '', start: '09:00', end: '10:00' });

  function hourText(hour: number) {
    return `${String(hour).padStart(2, '0')}:00`;
  }

  function newEvent() {
    const date = isThisWeek ? today : toYmd(firstDay);
    const nextHour = Math.min(22, Math.max(8, now.getHours() + 1));
    const start = isThisWeek ? hourText(nextHour) : '09:00';
    openNew({ date, time: start, duration: 60 });
  }

  function openNew(span: Span, title = '', notes = '') {
    eventDefaults = { title, notes, date: span.date, start: span.time, end: spanEnd(span) };
    editing = null;
    eventOpen = true;
  }

  /** 在格線上選好的時間新增行程；視窗開著時，格線上仍標出這段時間 */
  function newEventAt(span: Span) {
    preview = { mode: 'create', key: '', span };
    openNew(span);
  }
  $effect(() => {
    if (!eventOpen && !creating && preview?.mode === 'create') preview = null;
  });

  function openEvent(block: EventBlock) {
    editing = block;
    eventOpen = true;
  }

  /** 副本只有這一次，要重複時可在視窗中選擇 */
  function copyEvent(block: EventBlock) {
    openNew(block, block.event.title, block.event.notes ?? '');
  }

  async function saveEvent(input: EventInput): Promise<unknown> {
    const before = editing?.event ?? null;
    try {
      const saved = before ? await updateEvent(before.id, input) : await addEvent(input);
      await load();
      // 行程可能在格線捲動範圍之外（例如晚上），捲到看得見的地方
      void tick().then(() =>
        scroller
          ?.querySelector(`[data-key^="event-${saved.id}-"]`)
          ?.scrollIntoView?.({ block: 'nearest' })
      );
      offerUndo(
        before
          ? t('calendar.toast.eventSaved', { title: saved.title })
          : t('calendar.toast.eventAdded', { title: saved.title }),
        () => (before ? updateEvent(before.id, inputOf(before)) : deleteEvent(saved.id))
      );
      return null;
    } catch (error) {
      console.error('儲存行程失敗:', error);
      return error ?? 'failed';
    }
  }

  function removeEvent(event: CalendarEvent) {
    eventOpen = false;
    return change(async () => {
      const removed = await deleteEvent(event.id);
      return {
        message:
          removed.repeat_rule === 'none'
            ? t('calendar.toast.eventDeleted', { title: removed.title })
            : t('calendar.toast.seriesDeleted', { title: removed.title }),
        undo: () => addEvent(inputOf(removed))
      };
    });
  }

  /** 改寫行程，附「復原」 */
  function rewriteEvent(event: CalendarEvent, input: EventInput, message: string) {
    return change(async () => {
      await updateEvent(event.id, input);
      return { message, undo: () => updateEvent(event.id, inputOf(event)) };
    });
  }

  /** 正在調整其中一次的重複行程 */
  let adjusting = $state.raw<{ block: EventBlock; rule: 'weekly' | 'monthly' } | null>(null);

  function openAdjust(block: EventBlock) {
    const rule = block.event.repeat_rule;
    if (rule === 'none') return;
    eventOpen = false;
    adjusting = { block, rule };
  }

  function adjustEvent(block: EventBlock, slot: EventSlot) {
    return rewriteEvent(
      block.event,
      adjustOnce(block.event, block.original, slot),
      t('calendar.toast.eventMoved', {
        title: block.event.title,
        slot: slotText(slot.date, normalizeTime(slot.start))
      })
    );
  }

  function restoreEvent(block: EventBlock) {
    eventOpen = false;
    return rewriteEvent(
      block.event,
      restoreOnce(block.event, block.original),
      t('calendar.toast.eventRestored', { title: block.event.title })
    );
  }

  // ---- 拖曳 ----

  /**
   * 格線上正在移動的一段時間。move：移動色塊；resize：調整上下緣；create：在空白處新增；
   * schedule：把時間不固定的個案排進這一週。key 是被拖曳的色塊。
   */
  type Preview = { mode: 'move' | 'resize' | 'create' | 'schedule'; key: string; span: Span };
  let preview = $state.raw<Preview | null>(null);
  /** 正在空白處拉出一段時間（還沒放開） */
  let creating = $state(false);
  /** 放開後正在寫入，或正在詢問套用範圍；這時不接受新的拖曳 */
  let settling = $state(false);
  let asking = $state.raw<{ block: EventBlock; span: Span; rule: 'weekly' | 'monthly' } | null>(
    null
  );
  let grid = $state<HTMLDivElement>();
  const pointer = gridPointer({
    grid: () => grid,
    // 視窗較窄時格線不自己捲動，由外層一起捲
    scroller: () =>
      scroller && scroller.scrollHeight > scroller.clientHeight ? scroller : (body ?? undefined),
    startHour: () => model.startHour
  });

  function spanOf(block: Placed | EventBlock): Span {
    const span = { date: block.date, time: block.time, duration: block.duration };
    return block.type === 'event' ? untilMidnight(span) : span;
  }
  const canDrag = (block: Placed) => block.type === 'event' || block.kind !== 'leave';

  function dragCursor(name: 'moving-event' | 'sizing-event', on: boolean) {
    document.documentElement.classList.toggle(name, on);
  }

  function onBlockDown(event: PointerEvent, block: Placed) {
    if (!startsDrag(event) || settling || !canDrag(block)) return;
    const target = event.target instanceof HTMLElement ? event.target : null;
    const edge = target?.closest<HTMLElement>('[data-edge]')?.dataset.edge as Edge | undefined;
    const cursor = edge ? 'sizing-event' : 'moving-event';
    const limits =
      block.type === 'session'
        ? { max: DURATION_MAX, usual: schedulePreferences.sessionMinutes }
        : {};
    const from = spanOf(block);
    const grabbed = pointer.minutesAt(event.clientY);
    let span = from;
    pointer.follow(event, event.currentTarget as HTMLElement, {
      start() {
        closeMenu();
        dragCursor(cursor, true);
      },
      move(x, y) {
        const delta = pointer.minutesAt(y) - grabbed;
        span = edge
          ? resizedSpan(from, edge, delta, limits)
          : movedSpan(from, pointer.dateAt(x) || from.date, delta);
        preview = { mode: edge ? 'resize' : 'move', key: block.key, span };
      },
      end() {
        dragCursor(cursor, false);
        preview = null;
      },
      drop() {
        if (!sameSpan(from, span)) void settle(edge ? 'resize' : 'move', block, span);
      }
    });
  }

  /** 放開後寫入。寫好以前色塊停在新的位置，不會先跳回去 */
  async function settle(mode: 'move' | 'resize', block: Placed, span: Span) {
    settling = true;
    preview = { mode, key: block.key, span };
    try {
      if (block.type === 'session') await moveSession(block, span);
      else if (block.event.repeat_rule === 'none') await moveEvent(block, span, 'once');
      else if (backToRepeat(block, span)) await restoreEvent(block);
      else {
        // 詢問期間維持在新的位置，由 answer() 或 stopAsking() 收尾
        asking = { block, span, rule: block.event.repeat_rule };
        return;
      }
    } finally {
      if (!asking) finishSettling();
    }
  }

  function finishSettling() {
    settling = false;
    asking = null;
    preview = null;
  }

  async function answer(scope: Scope) {
    if (!asking) return;
    const { block, span } = asking;
    await moveEvent(block, span, scope);
    finishSettling();
  }

  /** 單獨調整過的一次拖回原本的時間，不需要再問 */
  function backToRepeat(block: EventBlock, span: Span): boolean {
    const { event, original } = block;
    return (
      block.adjusted &&
      span.date === original &&
      span.time === normalizeTime(event.start_time) &&
      spanEnd(span) === normalizeTime(event.end_time)
    );
  }

  function moveSession(block: SessionBlock, span: Span) {
    const item = byId.get(block.caseId);
    if (!item) return Promise.resolve(false);
    const { sessionMinutes } = schedulePreferences;
    // 固定時段。from 是 null 時只改過長度，時間仍是原本的
    const adjustment = model.adjustments.find((entry) => entry.caseId === item.id);
    const home = adjustment && (adjustment.from ?? block);
    if (home?.date === span.date && home.time === span.time && span.duration === sessionMinutes) {
      // 拖回固定時段，等於還原
      return apply(item.id, [], t('calendar.toast.restored', { name: item.name }));
    }
    if (span.duration !== block.duration) {
      const slot = spanText(span, true);
      return apply(
        item.id,
        rescheduleRows(item, span),
        t('calendar.toast.resized', { name: item.name, slot })
      );
    }
    return scheduleAt(item, span);
  }

  function moveEvent(block: EventBlock, span: Span, scope: Scope) {
    const { event, original } = block;
    const slot = { date: span.date, start: span.time, end: spanEnd(span) };
    if (event.repeat_rule !== 'none' && scope === 'once') return adjustEvent(block, slot);
    return rewriteEvent(
      event,
      moveSeries(event, original, slot),
      event.repeat_rule === 'none'
        ? t('calendar.toast.eventMoved', {
            title: event.title,
            slot: spanText(span, span.duration !== spanOf(block).duration)
          })
        : t('calendar.toast.seriesMoved', { title: event.title })
    );
  }

  // 在空白處點按或拖曳。按下時若有選單開著，那一下只是關閉選單
  let menuWasOpen = false;
  let pressedEmpty = false;

  function onEmptyDown(event: PointerEvent, date: string) {
    pressedEmpty = event.target === event.currentTarget && !menuWasOpen && !settling;
    if (!pressedEmpty || !startsDrag(event)) return;
    const from = pointer.minutesAt(event.clientY);
    let span: Span | null = null;
    pointer.follow(event, event.currentTarget as HTMLElement, {
      start: () => (creating = true),
      move(_, y) {
        span = drawnSpan(date, from, pointer.minutesAt(y));
        preview = { mode: 'create', key: '', span };
      },
      end() {
        creating = false;
        pressedEmpty = false;
        preview = null;
      },
      drop: () => span && newEventAt(span)
    });
  }

  function onEmptyClick(event: MouseEvent, date: string) {
    if (!pressedEmpty || event.target !== event.currentTarget) return;
    pressedEmpty = false;
    newEventAt(clickedSpan(date, pointer.minutesAt(event.clientY)));
  }

  /** 讓一天的空白處可以點按、拖曳與按右鍵。鍵盤使用者用上方的「新增行程」按鈕 */
  function emptySpace(date: string): Attachment<HTMLElement> {
    return (column) => {
      const down = (event: PointerEvent) => onEmptyDown(event, date);
      const click = (event: MouseEvent) => onEmptyClick(event, date);
      const openMenu = contextMenu((event) => emptyMenu(event, date));
      // 色塊有自己的選單
      const menu = (event: MouseEvent) => event.target === column && openMenu(event);
      column.addEventListener('pointerdown', down);
      column.addEventListener('click', click);
      column.addEventListener('contextmenu', menu);
      return () => {
        column.removeEventListener('pointerdown', down);
        column.removeEventListener('click', click);
        column.removeEventListener('contextmenu', menu);
      };
    };
  }

  // 把時間不固定的個案拖到格子裡
  let dragged = $state.raw<{ caseId: number; name: string; x: number; y: number } | null>(null);

  function scheduleFlexible(caseId: number, slot: Slot) {
    const item = byId.get(caseId);
    if (item) void scheduleAt(item, { ...slot, duration: schedulePreferences.sessionMinutes });
  }

  function onFlexibleDown(event: PointerEvent, entry: FlexibleItem) {
    // 觸控也可以拖曳：這一列不捲動（touch-action: none）
    if (event.button !== 0 || event.ctrlKey || settling) return;
    const { sessionMinutes } = schedulePreferences;
    let span: Span | null = null;
    pointer.follow(event, event.currentTarget as HTMLElement, {
      start: closeMenu,
      move(x, y) {
        dragged = { caseId: entry.caseId, name: entry.name, x, y };
        const column = document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-date]');
        span = column
          ? movedSpan(
              { date: '', time: '00:00', duration: sessionMinutes },
              column.dataset.date ?? '',
              pointer.minutesAt(y)
            )
          : null;
        preview = span && { mode: 'schedule', key: '', span };
      },
      end() {
        dragged = null;
        preview = null;
      },
      drop: () => span && scheduleFlexible(entry.caseId, span)
    });
  }

  // ---- 快捷鍵：T、J、K、C 與復原 ----

  function goToThisWeek() {
    firstDay = startOfWeek(new Date());
  }

  const shortcuts = {
    thisWeek: goToThisWeek,
    nextWeek: () => goWeek(1),
    prevWeek: () => goWeek(-1),
    newEvent,
    undo: () => void undoLast()
  };

  function onKeydown(event: KeyboardEvent) {
    const shortcut = matchCalendarShortcut(event);
    if (!shortcut || event.repeat || event.defaultPrevented) return;
    if (
      preview ||
      settling ||
      slotEditing ||
      currentMenu() ||
      document.querySelector('dialog[open]')
    )
      return;
    event.preventDefault();
    shortcuts[shortcut]();
  }

  // ---- 顯示 ----

  /** 今天那一欄標出現在時間的橫線（px）；不在格線範圍內時不顯示 */
  let nowTop = $derived.by(() => {
    const minutes = now.getHours() * 60 + now.getMinutes() - model.startHour * 60;
    return minutes < 0 || minutes > (model.endHour - model.startHour) * 60
      ? null
      : Math.round((minutes * HOUR_HEIGHT) / 60);
  });

  const isSizing = (block: Placed) => preview?.mode === 'resize' && preview.key === block.key;

  /** 色塊目前畫出的時間：調整上下緣時是拖曳中的時間 */
  const spanShown = (block: Placed): Span => (preview && isSizing(block) ? preview.span : block);

  function blockStyle(block: Placed) {
    const box = blockBox(spanShown(block), model.startHour);
    const width = `(100% - 8px) / ${block.lanes}`;
    return `top: ${box.top}px; height: ${box.height}px; left: calc(4px + ${width} * ${block.lane}); width: calc(${width} - ${block.lanes > 1 ? 3 : 0}px);`;
  }

  /** 放得下兩行時，時間寫在姓名下方 */
  function isShort(span: { time: string; duration: number }) {
    return blockBox(span, model.startHour).height < 38;
  }

  /** 「週五 17:15」；withEnd 時連同結束時間「週五 17:15 – 18:05」 */
  function spanText(span: Span, withEnd: boolean) {
    const start = slotText(span.date, span.time);
    return withEnd ? `${start} – ${endTime(span.time, span.duration)}` : start;
  }

  /** 詢問套用範圍時的「原本的時間」與「新的時間」；長度有變時連同結束時間 */
  function scopeTexts(from: Span, to: Span, rule: 'weekly' | 'monthly') {
    const text = (span: Span) => {
      const start =
        rule === 'weekly' ? slotText(span.date, span.time) : `${formatYmd(span.date)} ${span.time}`;
      return from.duration === to.duration
        ? start
        : `${start} – ${endTime(span.time, span.duration)}`;
    };
    return { from: text(from), to: text(to) };
  }

  let previewStyle = $derived.by(() => {
    if (!preview) return '';
    const box = blockBox(preview.span, model.startHour);
    return `top: ${box.top}px; height: ${box.height}px;`;
  });
  /** 跟著拖曳顯示的時間 */
  let tip = $derived.by(() => {
    // 新增視窗開著時，時間已寫在視窗裡
    if (!preview || (preview.mode === 'create' && !creating)) return null;
    const { span, mode } = preview;
    const box = blockBox(span, model.startHour);
    return {
      date: span.date,
      top: box.top + box.height + 6,
      text:
        mode === 'move' || mode === 'schedule'
          ? slotText(span.date, span.time)
          : `${span.time} – ${endTime(span.time, span.duration)}`
    };
  });
  let moving = $derived(
    preview?.mode === 'move'
      ? (model.days.flat().find((block) => block.key === preview?.key) ?? null)
      : null
  );

  function blockLabel(block: Placed): string {
    // 開頭與畫面上的文字相同，用語音操作的人才能照著念
    const name = block.type === 'event' ? block.event.title : block.name;
    const text = [name, block.time, blockState(block)].filter(Boolean).join(' ');
    return t('calendar.block.label', {
      text,
      weekday: formatWeekday(block.date),
      end: endTime(block.time, block.duration)
    });
  }

  function blockState(block: Placed): string {
    if (block.type !== 'session') return '';
    if (block.kind === 'leave') return t('calendar.block.leave');
    if (block.kind === 'moved') return t('calendar.block.moved');
    if (block.next) return t('calendar.block.next');
    return '';
  }

  function blockTone(block: Placed): string {
    if (block.type === 'event') return 'ev-other';
    if (block.kind === 'leave') return 'ev-off';
    return block.kind === 'moved' ? 'ev-moved' : '';
  }

  function adjustmentTitle(entry: (typeof model.adjustments)[number]) {
    if (entry.kind === 'leave') return t('calendar.adjust.leave', { name: entry.name });
    if (entry.kind === 'moved') return t('calendar.adjust.moved', { name: entry.name });
    return t('calendar.adjust.length', { name: entry.name });
  }

  function adjustmentDetail(entry: (typeof model.adjustments)[number]) {
    if (entry.kind === 'leave' && entry.from) {
      return t('calendar.adjust.leaveFrom', { slot: slotText(entry.from.date, entry.from.time) });
    }
    if (entry.kind === 'moved' && entry.from && entry.to) {
      return t('calendar.adjust.movedDetail', {
        from: slotText(entry.from.date, entry.from.time),
        to: slotText(entry.to.date, entry.to.time)
      });
    }
    if (entry.to) {
      return t('calendar.adjust.lengthDetail', {
        slot: slotText(entry.to.date, entry.to.time),
        minutes: entry.to.duration
      });
    }
    return '';
  }

  function flexibleDetail(entry: FlexibleItem) {
    if (entry.state === 'scheduled' && entry.slot) {
      return t('calendar.flexible.scheduled', { slot: slotText(entry.slot.date, entry.slot.time) });
    }
    if (entry.state === 'leave') return t('calendar.flexible.leave');
    return t('calendar.flexible.unscheduled');
  }
</script>

<svelte:window
  onkeydown={onKeydown}
  onpointerdowncapture={() => (menuWasOpen = currentMenu() !== null)}
/>

{#snippet blockContent(block: Placed, span: Span)}
  <b>{block.type === 'event' ? block.event.title : block.name}</b>
  <span class="when">
    {#if blockState(block) && span === block}
      {span.time} {blockState(block)}
    {:else}
      {span.time}
      {#if !isShort(span)}
        <span class="until">– {endTime(span.time, span.duration)}</span>
      {/if}
    {/if}
  </span>
{/snippet}

<main class="calendar">
  <nav class="cp-crumb" aria-label={t('calendar.crumb')}>
    <span>{t('nav.calendar')}</span>
    <span>/</span>
    <span>
      {t('calendar.month', { year: crumbMonth.getFullYear(), month: formatMonth(crumbMonth) })}
    </span>
    <span>/</span>
    <b>{t('calendar.week', { week: week.week })}</b>
  </nav>

  <div class="cp-row head">
    <h1 class="cp-t2">{title}</h1>
    <span class="tn-tag">{t('calendar.week', { week: week.week })}</span>
    {#if isThisWeek}<span class="tn-tag tn-tag-brand">{t('calendar.thisWeek')}</span>{/if}
    <span class="cp-sp"></span>
    <div class="cp-row">
      <button
        type="button"
        class="tn-expand tn-expand-primary"
        aria-label={t('calendar.newEvent')}
        title={t('calendar.newEvent')}
        onclick={newEvent}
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
        <span class="tn-expand-label">{t('calendar.newEvent')}</span>
      </button>
      <button
        type="button"
        class="cp-ibtn"
        aria-label={t('calendar.prevWeek')}
        title={t('calendar.prevWeek')}
        onclick={() => goWeek(-1)}
      >
        <svg class="cp-i" viewBox="0 0 24 24" aria-hidden="true"><path d="M15 6l-6 6 6 6" /></svg>
      </button>
      <Button disabled={isThisWeek} onclick={goToThisWeek}>
        {t('calendar.backToThisWeek')}
      </Button>
      <button
        type="button"
        class="cp-ibtn"
        aria-label={t('calendar.nextWeek')}
        title={t('calendar.nextWeek')}
        onclick={() => goWeek(1)}
      >
        <svg class="cp-i" viewBox="0 0 24 24" aria-hidden="true"><path d="M9 6l6 6-6 6" /></svg>
      </button>
    </div>
  </div>

  {#if actionFailed}
    <div class="notice">
      <Alert tone="danger" title={t('calendar.failed')} onclose={() => (actionFailed = '')}>
        {actionFailed}
      </Alert>
    </div>
  {/if}

  {#if loadFailed}
    <div class="notice">
      <Alert tone="danger" title={t('calendar.loadFailed')}>
        {loadFailed}
        {#snippet actions()}
          <Button onclick={() => void load()}>{t('calendar.retry')}</Button>
        {/snippet}
      </Alert>
    </div>
  {:else if !loaded}
    <div class="waiting"><Loader label={t('calendar.loading')} /></div>
  {:else}
    <div class="body" bind:this={body}>
      <div class="cp-col grid-wrap" data-tour="calendar">
        <div class="days">
          <span></span>
          {#each model.dates as date (date)}
            <div class={['dh', date === today && 'today']}>
              {formatWeekdayBrief(date)}<b>{Number(date.slice(8))}</b>
            </div>
          {/each}
        </div>
        <div
          class="scroll"
          bind:this={scroller}
          role="region"
          aria-label={t('calendar.grid', {
            start: hourText(model.startHour),
            end: hourText(model.endHour - 1)
          })}
        >
          <div class="week-grid" style:height="{gridHeight}px" bind:this={grid}>
            <div class="hours" aria-hidden="true">
              {#each hours as hour (hour)}
                <div class="hr">{hourText(hour)}</div>
              {/each}
            </div>
            {#each columns as { date, blocks } (date)}
              <div
                class={['day', date === today && 'today']}
                data-date={date}
                {@attach emptySpace(date)}
              >
                {#each blocks as block (block.key)}
                  <button
                    type="button"
                    data-key={block.key}
                    class={[
                      'ev',
                      blockTone(block),
                      isShort(spanShown(block)) && 'short',
                      block.type === 'session' && block.next && 'ev-next',
                      moving?.key === block.key && 'lifted',
                      isSizing(block) && 'sizing'
                    ]}
                    style={blockStyle(block)}
                    aria-label={blockLabel(block)}
                    aria-haspopup={block.type === 'session' ? 'menu' : 'dialog'}
                    aria-expanded={block.type === 'session' ? menuFor(block.key) : undefined}
                    onpointerdown={(event) => onBlockDown(event, block)}
                    onclick={(event) => openBlock(event, block)}
                    oncontextmenu={contextMenu(() => blockMenu(block))}
                  >
                    {@render blockContent(block, spanShown(block))}
                    {#if canDrag(block)}
                      <span class="edge" data-edge="start"></span>
                      <span class="edge" data-edge="end"></span>
                    {/if}
                  </button>
                {/each}
                {#if preview?.span.date === date}
                  {#if moving}
                    <div
                      class={['ev', 'moving', blockTone(moving), isShort(preview.span) && 'short']}
                      style={previewStyle}
                      aria-hidden="true"
                    >
                      {@render blockContent(moving, preview.span)}
                    </div>
                  {:else if preview.mode === 'create' || preview.mode === 'schedule'}
                    <div
                      class={['drop', isShort(preview.span) && 'short']}
                      style={previewStyle}
                      aria-hidden="true"
                    >
                      <b>{preview.mode === 'create' ? t('calendar.newEvent') : dragged?.name}</b>
                      <span>
                        {preview.span.time} – {endTime(preview.span.time, preview.span.duration)}
                      </span>
                    </div>
                  {/if}
                {/if}
                {#if tip?.date === date}
                  <span class="tip" style:top="{tip.top}px" aria-hidden="true">{tip.text}</span>
                {/if}
                {#if date === today && nowTop !== null}
                  <div class="now" style:top="{nowTop}px" aria-hidden="true"></div>
                {/if}
              </div>
            {/each}
          </div>
        </div>
      </div>

      <ColumnResizer column="calendarSide" label={t('columns.calendarSide')} />
      <aside
        class="cp-col side"
        aria-label={t('calendar.summary')}
        style:--column-width={columnCss('calendarSide')}
      >
        <section class="cp-pane cp-col pane">
          <h2 class="cp-lbl">{t('calendar.adjustments')}</h2>
          {#each model.adjustments as entry (entry.caseId)}
            <div class="cp-col adjustment">
              <b>{adjustmentTitle(entry)}</b>
              <span class="cp-cap">{adjustmentDetail(entry)}</span>
              <Button class="restore" onclick={() => restore(entry.caseId, true)}>
                {t('calendar.restore')}
              </Button>
            </div>
          {:else}
            <p class="cp-cap">{t('calendar.adjustments.none')}</p>
          {/each}
        </section>

        {#if model.flexible.length > 0}
          <section class="cp-pane cp-col pane">
            <h2 class="cp-lbl">{t('calendar.flexible')}</h2>
            <p class="cp-cap">{t('calendar.flexible.hint')}</p>
            {#each model.flexible as entry (entry.caseId)}
              <button
                type="button"
                class={[
                  'item',
                  entry.state === 'unscheduled' && 'pending',
                  dragged?.caseId === entry.caseId && 'dragging'
                ]}
                data-key="flexible-{entry.caseId}"
                aria-haspopup="menu"
                aria-expanded={menuFor(`flexible-${entry.caseId}`)}
                onpointerdown={(event) => onFlexibleDown(event, entry)}
                onclick={(event) => toggleMenu(event.currentTarget, flexibleMenu(entry))}
                oncontextmenu={contextMenu(() => flexibleMenu(entry))}
              >
                <b>{entry.name}</b>
                <span class="cp-cap">{flexibleDetail(entry)}</span>
              </button>
            {/each}
          </section>
        {/if}

        <div class="legend cp-cap" role="list" aria-label={t('calendar.legend')}>
          <span class="cp-row" role="listitem">
            <span class="swatch swatch-fixed"></span>{t('calendar.legend.fixed')}
          </span>
          <span class="cp-row" role="listitem">
            <span class="swatch swatch-moved"></span>{t('calendar.legend.moved')}
          </span>
          <span class="cp-row" role="listitem">
            <span class="swatch swatch-leave"></span>{t('calendar.legend.leave')}
          </span>
          <span class="cp-row" role="listitem">
            <span class="swatch swatch-other"></span>{t('calendar.legend.other')}
          </span>
        </div>
      </aside>
    </div>
  {/if}
</main>

{#if dragged}
  <div class="ghost" style:left="{dragged.x + 12}px" style:top="{dragged.y + 8}px">
    {dragged.name}
  </div>
{/if}

{#if asking}
  <RepeatScopeDialog
    title={asking.block.event.title}
    rule={asking.rule}
    {...scopeTexts(spanOf(asking.block), asking.span, asking.rule)}
    onapply={(scope) => void answer(scope)}
    oncancel={finishSettling}
  />
{/if}

{#if adjusting}
  <AdjustOnceDialog
    title={adjusting.block.event.title}
    rule={adjusting.rule}
    slot={{
      date: adjusting.block.date,
      start: adjusting.block.time,
      end: spanEnd(adjusting.block)
    }}
    onapply={(slot) => (adjusting ? adjustEvent(adjusting.block, slot) : Promise.resolve(false))}
    onclose={() => (adjusting = null)}
  />
{/if}

{#if slotEditing}
  <!-- 換成另一位個案時重新開啟，不沿用上一位填到一半的內容 -->
  {#key slotEditing.item.id}
    <ScheduleEditor
      item={slotEditing.item}
      anchor={slotEditing.anchor}
      flexible={slotEditing.flexible}
      onsave={saveSlot}
      oncancel={closeSlotEditor}
    />
  {/key}
{/if}

<RescheduleDialog
  bind:open={rescheduling}
  item={rescheduleCase}
  current={rescheduleCurrent}
  dates={model.dates}
  days={model.days}
  defaultMinutes={schedulePreferences.sessionMinutes}
  onsave={(slot) => (rescheduleCase ? scheduleAt(rescheduleCase, slot) : Promise.resolve(false))}
/>

<EventDialog
  bind:open={eventOpen}
  event={editing?.event ?? null}
  defaults={eventDefaults}
  adjustedTo={editing?.adjusted ? spanText(editing, true) : null}
  onsave={saveEvent}
  ondelete={(event) => void removeEvent(event)}
  onadjust={() => editing && openAdjust(editing)}
  onrestore={() => editing && void restoreEvent(editing)}
/>

<style>
  .calendar {
    display: flex;
    flex-direction: column;
    gap: 10px;
    height: 100%;
    min-height: 0;
    padding: 16px 0 0 24px;
    box-sizing: border-box;
  }
  .head {
    flex-wrap: wrap;
    padding-right: 24px;
  }
  .head h1 {
    white-space: nowrap;
  }
  .notice {
    padding-right: 24px;
  }
  .waiting {
    display: grid;
    place-items: center;
    flex: 1;
  }
  .body {
    display: flex;
    align-items: stretch;
    flex: 1;
    min-height: 0;
  }
  .grid-wrap {
    flex: 1;
    min-height: 0;
  }
  .days,
  .week-grid {
    display: grid;
    grid-template-columns: 52px repeat(7, minmax(0, 1fr));
  }
  .dh {
    height: 44px;
    display: flex;
    align-items: baseline;
    justify-content: center;
    gap: 6px;
    padding-top: 12px;
    box-sizing: border-box;
    font-size: 13px;
    color: var(--ink-muted);
    border-left: 1px solid var(--line);
  }
  .dh b {
    font-size: 16px;
    color: var(--ink);
  }
  .dh.today,
  .dh.today b {
    color: var(--brand-strong);
    font-weight: 700;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    border-top: 1px solid var(--line);
    padding-bottom: 16px;
  }
  .scroll:focus-visible {
    outline: 2px solid var(--brand);
    outline-offset: -2px;
  }
  .hr {
    height: 58px;
    box-sizing: border-box;
    padding-right: 8px;
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--ink-muted);
    text-align: right;
  }
  .day {
    position: relative;
    border-left: 1px solid var(--line);
    background: repeating-linear-gradient(
      to bottom,
      transparent 0,
      transparent 57px,
      var(--line) 57px,
      var(--line) 58px
    );
  }
  .day.today {
    background-color: var(--bg-subtle);
  }
  .week-grid {
    user-select: none;
  }
  .ev {
    --tone: var(--brand);
    position: absolute;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    justify-content: flex-start;
    box-sizing: border-box;
    padding: 5px 8px 4px 9px;
    border: 1px solid color-mix(in srgb, var(--tone) 34%, var(--surface));
    border-radius: 8px;
    background: var(--brand-soft);
    color: var(--ink);
    font: inherit;
    font-size: 13px;
    line-height: 1.35;
    word-break: keep-all;
    text-align: left;
    overflow: hidden;
    cursor: pointer;
    container-type: inline-size;
  }
  .ev b,
  .ev .when {
    max-width: 100%;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ev b {
    font-weight: 700;
  }
  /* 放不下起訖時間時，只寫開始時間 */
  .until {
    display: none;
  }
  @container (min-width: 88px) {
    .until {
      display: inline;
    }
  }
  /* 時間短、放不下兩行：姓名與開始時間寫在同一行 */
  .ev.short {
    flex-direction: row;
    align-items: center;
    gap: 6px;
    padding-top: 0;
    padding-bottom: 0;
  }
  .ev.short .when {
    flex: 1 0 auto;
  }
  .ev:hover {
    filter: brightness(0.97);
  }
  .ev:focus-visible {
    outline: 2px solid var(--brand);
    outline-offset: 1px;
  }
  .ev-moved {
    --tone: var(--warning);
    background: var(--warning-soft);
  }
  .ev-other {
    --tone: var(--info);
    background: var(--info-soft);
  }
  .ev-off {
    background: var(--bg-subtle);
    color: var(--ink-muted);
    border: 1px dashed var(--line-strong);
  }
  .ev-next {
    box-shadow: 0 0 0 2px var(--brand-strong);
  }
  /* 拖曳中：原位置留下淡色，移動的色塊浮在上面 */
  .ev.lifted {
    opacity: 0.4;
  }
  .ev.moving {
    z-index: 4;
    left: 4px;
    right: 4px;
    padding: 4px 7px 3px 8px;
    border: 2px solid var(--tone);
    box-shadow: var(--shadow-lg);
    pointer-events: none;
  }
  .ev.moving.short {
    padding-top: 0;
    padding-bottom: 0;
  }
  .ev.sizing {
    z-index: 4;
    box-shadow: 0 0 0 2px var(--tone);
  }
  /* 上下緣可以拖曳；滑鼠移到色塊上時顯示握把 */
  .edge {
    position: absolute;
    left: 0;
    right: 0;
    height: min(8px, 25%);
    cursor: ns-resize;
  }
  .edge[data-edge='start'] {
    top: 0;
  }
  .edge[data-edge='end'] {
    bottom: 0;
  }
  .edge::after {
    content: '';
    position: absolute;
    left: 50%;
    width: 28px;
    height: 4px;
    margin-left: -14px;
    border-radius: 2px;
    background: var(--tone);
    opacity: 0;
  }
  .edge[data-edge='start']::after {
    top: 2px;
  }
  .edge[data-edge='end']::after {
    bottom: 2px;
  }
  .edge:hover::after,
  .ev.sizing .edge::after {
    opacity: 1;
  }
  .tip {
    position: absolute;
    left: 8px;
    z-index: 6;
    padding: 3px 9px;
    border-radius: 7px;
    background: var(--ink);
    color: var(--bg);
    font-family: var(--font-mono);
    font-size: 12px;
    white-space: nowrap;
    pointer-events: none;
  }
  .drop {
    position: absolute;
    left: 4px;
    right: 4px;
    z-index: 3;
    padding: 5px 8px;
    box-sizing: border-box;
    border: 2px dashed var(--brand);
    border-radius: 8px;
    background: color-mix(in srgb, var(--brand-soft) 60%, transparent);
    font-size: 13px;
    line-height: 1.35;
    color: var(--brand-strong);
    word-break: keep-all;
    overflow: hidden;
    pointer-events: none;
  }
  .drop b {
    display: block;
  }
  .drop.short {
    display: flex;
    white-space: nowrap;
    align-items: center;
    gap: 6px;
    padding-top: 0;
    padding-bottom: 0;
  }
  /* 現在時間 */
  .now {
    position: absolute;
    left: -4px;
    right: 0;
    z-index: 3;
    height: 2px;
    margin-top: -1px;
    background: var(--brand-strong);
    pointer-events: none;
  }
  .now::before {
    content: '';
    position: absolute;
    left: 0;
    top: -4px;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--brand-strong);
  }
  :global(html.moving-event),
  :global(html.moving-event *) {
    cursor: grabbing !important;
  }
  :global(html.sizing-event),
  :global(html.sizing-event *) {
    cursor: ns-resize !important;
  }
  .side {
    width: var(--column-width);
    flex: none;
    gap: 12px;
    padding: 0 24px 16px 20px;
    box-sizing: border-box;
    overflow-y: auto;
  }
  .pane {
    gap: 10px;
    padding: 16px 18px;
  }
  .pane h2 {
    margin: 0;
  }
  .adjustment {
    gap: 2px;
  }
  .adjustment b {
    font-size: 14px;
  }
  .adjustment :global(.restore) {
    align-self: flex-start;
    margin-top: 6px;
  }
  .item {
    display: flex;
    flex-direction: column;
    gap: 4px;
    width: 100%;
    padding: 10px 12px;
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
    background: transparent;
    font: inherit;
    color: inherit;
    text-align: left;
    cursor: grab;
    touch-action: none;
    user-select: none;
  }
  .item.pending {
    border: 1px dashed var(--line-strong);
  }
  .item:hover,
  .item[aria-expanded='true'] {
    background: var(--surface-hover);
  }
  .item:focus-visible {
    outline: 2px solid var(--brand);
    outline-offset: 1px;
  }
  .item.dragging {
    opacity: 0.5;
  }
  .item b {
    font-weight: 700;
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
  }
  .legend .cp-row {
    gap: 6px;
    white-space: nowrap;
  }
  .swatch {
    flex: none;
    width: 12px;
    height: 12px;
    border-radius: 3px;
    box-sizing: border-box;
  }
  .swatch-fixed {
    background: var(--brand-soft);
  }
  .swatch-moved {
    background: var(--warning-soft);
  }
  .swatch-leave {
    border: 1px dashed var(--line-strong);
  }
  .swatch-other {
    background: var(--info-soft);
  }
  .ghost {
    position: fixed;
    z-index: 40;
    padding: 6px 10px;
    border-radius: 8px;
    background: var(--brand-soft);
    box-shadow: var(--shadow-md);
    font-size: 13px;
    font-weight: 700;
    pointer-events: none;
  }
  /* 欄寬變小時縮小留白，「改期」「請假」才放得下 */
  @media (max-width: 1240px) {
    .ev {
      padding: 5px 6px;
      font-size: 12px;
    }
  }
  /* 視窗較窄或介面放大時，右邊的欄位移到格線下方，兩者一起捲動 */
  @media (max-width: 1040px) {
    .body {
      flex-direction: column;
      gap: 16px;
      overflow: auto;
    }
    .days,
    .week-grid {
      min-width: 472px;
    }
    .hours {
      position: sticky;
      left: 0;
      z-index: 1;
      background: var(--bg);
    }
    .grid-wrap {
      flex: none;
    }
    .days {
      position: sticky;
      top: 0;
      z-index: 2;
      background: var(--bg);
      border-bottom: 1px solid var(--line);
    }
    .scroll {
      flex: none;
      overflow: visible;
      border-top: 0;
      padding-bottom: 0;
    }
    .ev {
      padding: 2px 5px;
      line-height: 1.25;
    }
    .ev b,
    .ev .when {
      white-space: normal;
      overflow-wrap: anywhere;
    }
    .side {
      width: auto;
      padding: 0 24px 24px 0;
      overflow-y: visible;
    }
  }
</style>
