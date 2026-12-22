<!--
  行事曆（畫布 A2、A37）：一週的晤談與其他行程，點選晤談可開啟個案、寫紀錄、本週改期、本週請假。
  右側是本週調整、時間不固定的個案（拖到格子裡排進這一週）與圖例。
  一週的內容由 ./week.ts 推算；這裡負責讀資料、畫面與寫入。
  畫布上的「外部行事曆」一區等 Google／Apple 行事曆連結做好才放。
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { errorText } from '#lib/errors.ts';
  import { t } from '#lib/i18n/index.svelte.ts';
  import { formatMonth, formatWeekday, formatWeekdayBrief } from '#lib/i18n/format.ts';
  import { openCase, startRecord } from '#lib/navigation.ts';
  import { loadSchedulePreferences, schedulePreferences } from '#lib/preferences.svelte.ts';
  import { addDays, startOfWeek, toYmd } from '#lib/today/schedule.ts';
  import type { Appointment, Case } from '#lib/types.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import { showToast } from '#lib/ui/toast.svelte.ts';
  import '#lib/case/case.css';
  import {
    addEvent,
    deleteEvent,
    listEvents,
    replaceWeek,
    updateEvent,
    type EventInput
  } from './calendarData.ts';
  import EventDialog from './EventDialog.svelte';
  import PopupMenu, { type MenuItem } from './PopupMenu.svelte';
  import RescheduleDialog from './RescheduleDialog.svelte';
  import {
    blockBox,
    buildWeek,
    endTime,
    HOUR_HEIGHT,
    isoWeek,
    leaveRows,
    rescheduleRows,
    timeAt,
    type AppointmentInput,
    type CalendarEvent,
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

  onMount(() => {
    const timer = setInterval(() => (now = new Date()), 30_000);
    const reload = () => void load();
    window.addEventListener('focus', reload);
    window.addEventListener('cases-changed', reload);
    window.addEventListener('case-updated', reload);
    window.addEventListener('case-deleted', reload);
    return () => {
      clearInterval(timer);
      window.removeEventListener('focus', reload);
      window.removeEventListener('cases-changed', reload);
      window.removeEventListener('case-updated', reload);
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

  function goWeek(offset: number) {
    firstDay = addDays(firstDay, offset * 7);
  }

  function slotText(date: string, time: string) {
    return t('calendar.slot', { weekday: formatWeekday(date), time });
  }

  // ---- 寫入與復原 ----

  /** 把個案這一週的調整換成 rows；成功後顯示訊息，並附「復原」 */
  async function apply(caseId: number, rows: AppointmentInput[], message: string) {
    const from = toYmd(firstDay);
    const to = toYmd(addDays(firstDay, 6));
    try {
      const previous = await replaceWeek(caseId, from, to, rows);
      await load();
      actionFailed = '';
      showToast(message, {
        action: {
          label: t('common.undo'),
          run: async () => {
            try {
              await replaceWeek(caseId, from, to, previous);
              await load();
            } catch (error) {
              console.error('復原失敗:', error);
              actionFailed = errorText(error);
            }
          }
        }
      });
      return true;
    } catch (error) {
      console.error('更新行事曆失敗:', error);
      actionFailed = errorText(error);
      return false;
    }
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

  // ---- 點選晤談的選單 ----

  let menuOpen = $state(false);
  let menuAnchor = $state<HTMLElement | null>(null);
  let menuHeading = $state('');
  let menuItems = $state<MenuItem[]>([]);
  let menuKey = $state('');

  function showMenu(anchor: HTMLElement, key: string, heading: string, items: MenuItem[]) {
    if (menuOpen && menuKey === key) {
      menuOpen = false;
      return;
    }
    menuAnchor = anchor;
    menuKey = key;
    menuHeading = heading;
    menuItems = items;
    menuOpen = true;
  }

  function restoreItem(caseId: number, hasSlot: boolean): MenuItem {
    return {
      label: hasSlot ? t('calendar.restore') : t('calendar.menu.cancelSchedule'),
      run: () => restore(caseId, hasSlot)
    };
  }

  function sessionMenu(anchor: HTMLElement, block: SessionBlock) {
    const items: MenuItem[] = [
      { label: t('calendar.menu.open'), run: () => void openCase(block.caseId) }
    ];
    if (block.kind !== 'leave') {
      items.push(
        {
          label: t('calendar.menu.record'),
          run: () => void startRecord(block.caseId, { date: block.date, time: block.time })
        },
        'separator',
        {
          label: t('calendar.menu.reschedule'),
          run: () => openReschedule(block.caseId, block)
        },
        { label: t('calendar.menu.leave'), run: () => markLeave(block) }
      );
      if (block.adjusted) items.push(restoreItem(block.caseId, block.hasSlot));
    } else {
      items.push('separator', restoreItem(block.caseId, block.hasSlot));
    }
    showMenu(
      anchor,
      block.key,
      t('calendar.menu.heading', { name: block.name, slot: slotText(block.date, block.time) }),
      items
    );
  }

  function flexibleMenu(anchor: HTMLElement, entry: FlexibleItem) {
    const block = model.days
      .flat()
      .find(
        (item): item is Placed & SessionBlock =>
          item.type === 'session' && item.caseId === entry.caseId
      );
    const items: MenuItem[] = [
      { label: t('calendar.menu.open'), run: () => void openCase(entry.caseId) },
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
    showMenu(anchor, `flexible-${entry.caseId}`, heading, items);
  }

  function openBlock(event: MouseEvent, block: Placed) {
    const anchor = event.currentTarget as HTMLElement;
    if (block.type === 'event') {
      openEvent(block.event);
      return;
    }
    sessionMenu(anchor, block);
  }

  // ---- 其他行程 ----

  let eventOpen = $state(false);
  let editingEvent = $state<CalendarEvent | null>(null);
  let eventDefaults = $state({ date: '', start: '09:00', end: '10:00' });

  function hourText(hour: number) {
    return `${String(hour).padStart(2, '0')}:00`;
  }

  function newEvent() {
    const date = isThisWeek ? today : toYmd(firstDay);
    const nextHour = Math.min(22, Math.max(8, now.getHours() + 1));
    const start = isThisWeek ? hourText(nextHour) : '09:00';
    eventDefaults = { date, start, end: endTime(start, 60) };
    editingEvent = null;
    eventOpen = true;
  }

  function openEvent(event: CalendarEvent) {
    editingEvent = event;
    eventOpen = true;
  }

  async function saveEvent(input: EventInput): Promise<unknown> {
    try {
      const saved = editingEvent
        ? await updateEvent(editingEvent.id, input)
        : await addEvent(input);
      await load();
      showToast(
        editingEvent
          ? t('calendar.toast.eventSaved', { title: saved.title })
          : t('calendar.toast.eventAdded', { title: saved.title })
      );
      return null;
    } catch (error) {
      console.error('儲存行程失敗:', error);
      return error ?? 'failed';
    }
  }

  async function removeEvent(event: CalendarEvent) {
    eventOpen = false;
    try {
      const removed = await deleteEvent(event.id);
      await load();
      actionFailed = '';
      showToast(t('calendar.toast.eventDeleted', { title: removed.title }), {
        action: {
          label: t('common.undo'),
          run: async () => {
            try {
              await addEvent({
                title: removed.title,
                event_date: removed.event_date,
                start_time: removed.start_time,
                end_time: removed.end_time,
                repeat_rule: removed.repeat_rule,
                repeat_until: removed.repeat_until,
                notes: removed.notes
              });
              await load();
            } catch (error) {
              console.error('復原行程失敗:', error);
              actionFailed = errorText(error);
            }
          }
        }
      });
    } catch (error) {
      console.error('刪除行程失敗:', error);
      actionFailed = errorText(error);
    }
  }

  // ---- 把時間不固定的個案拖到格子裡 ----

  type Drag = { caseId: number; name: string; startX: number; startY: number; moved: boolean };
  let drag = $state<Drag | null>(null);
  let pointer = $state({ x: 0, y: 0 });
  let dropTarget = $state<Slot | null>(null);

  function dropAt(x: number, y: number): Slot | null {
    const column = document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-date]');
    if (!column) return null;
    const offset = y - column.getBoundingClientRect().top;
    return { date: column.dataset.date ?? '', time: timeAt(offset, model.startHour) };
  }

  // 拖曳時，放開後會排進的位置
  let dropBox = $derived(
    dropTarget
      ? blockBox(
          {
            type: 'event',
            key: 'drop',
            event: {} as CalendarEvent,
            date: dropTarget.date,
            time: dropTarget.time,
            duration: schedulePreferences.sessionMinutes
          },
          model.startHour
        )
      : null
  );

  function onDragStart(event: PointerEvent, entry: FlexibleItem) {
    if (event.button !== 0) return;
    drag = {
      caseId: entry.caseId,
      name: entry.name,
      startX: event.clientX,
      startY: event.clientY,
      moved: false
    };
    pointer = { x: event.clientX, y: event.clientY };
    (event.currentTarget as HTMLElement).setPointerCapture?.(event.pointerId);
  }

  function onDragMove(event: PointerEvent) {
    if (!drag) return;
    pointer = { x: event.clientX, y: event.clientY };
    if (!drag.moved && Math.hypot(event.clientX - drag.startX, event.clientY - drag.startY) > 4) {
      drag.moved = true;
      menuOpen = false;
    }
    if (drag.moved) dropTarget = dropAt(event.clientX, event.clientY);
  }

  function onDragEnd(event: PointerEvent, entry: FlexibleItem) {
    const current = drag;
    drag = null;
    const target = dropTarget;
    dropTarget = null;
    if (!current) return;
    if (!current.moved) {
      flexibleMenu(event.currentTarget as HTMLElement, entry);
      return;
    }
    const item = byId.get(current.caseId);
    if (item && target?.date) {
      void scheduleAt(item, { ...target, duration: schedulePreferences.sessionMinutes });
    }
  }

  function onDragCancel() {
    drag = null;
    dropTarget = null;
  }

  // ---- 顯示 ----

  function blockStyle(block: Placed) {
    const box = blockBox(block, model.startHour);
    const width = `(100% - 8px) / ${block.lanes}`;
    return `top: ${box.top}px; height: ${box.height}px; left: calc(4px + ${width} * ${block.lane}); width: calc(${width} - 2px);`;
  }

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
      <Button disabled={isThisWeek} onclick={() => (firstDay = startOfWeek(new Date()))}>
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
          <div class="week-grid" style:height="{gridHeight}px">
            <div class="hours" aria-hidden="true">
              {#each hours as hour (hour)}
                <div class="hr">{hourText(hour)}</div>
              {/each}
            </div>
            {#each columns as { date, blocks } (date)}
              <div class={['day', date === today && 'today']} data-date={date}>
                {#each blocks as block (block.key)}
                  <button
                    type="button"
                    class={[
                      'ev',
                      block.type === 'event' && 'ev-other',
                      block.type === 'session' && block.kind === 'leave' && 'ev-off',
                      block.type === 'session' && block.kind === 'moved' && 'ev-moved',
                      block.type === 'session' && block.next && 'ev-next'
                    ]}
                    style={blockStyle(block)}
                    aria-label={blockLabel(block)}
                    aria-haspopup={block.type === 'session' ? 'menu' : 'dialog'}
                    aria-expanded={block.type === 'session'
                      ? menuOpen && menuKey === block.key
                      : undefined}
                    onclick={(event) => openBlock(event, block)}
                    oncontextmenu={(event) => {
                      event.preventDefault();
                      openBlock(event, block);
                    }}
                  >
                    <b>{block.type === 'event' ? block.event.title : block.name}</b>
                    <span class="when">
                      {blockState(block) ? `${block.time} ${blockState(block)}` : block.time}
                    </span>
                  </button>
                {/each}
                {#if dropTarget?.date === date && dropBox}
                  <div class="drop" style:top="{dropBox.top}px" style:height="{dropBox.height}px">
                    {dropTarget.time}
                  </div>
                {/if}
              </div>
            {/each}
          </div>
        </div>
      </div>

      <aside class="cp-col side" aria-label={t('calendar.summary')}>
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
                  drag?.caseId === entry.caseId && drag.moved && 'dragging'
                ]}
                aria-haspopup="menu"
                aria-expanded={menuOpen && menuKey === `flexible-${entry.caseId}`}
                onpointerdown={(event) => onDragStart(event, entry)}
                onpointermove={onDragMove}
                onpointerup={(event) => onDragEnd(event, entry)}
                onpointercancel={onDragCancel}
                onclick={(event) => {
                  // 鍵盤與螢幕閱讀器觸發的 click 沒有點擊次數；滑鼠由 onDragEnd 處理
                  if (event.detail === 0) flexibleMenu(event.currentTarget, entry);
                }}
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

{#if drag?.moved}
  <div class="ghost" style:left="{pointer.x + 12}px" style:top="{pointer.y + 8}px">
    {drag.name}
  </div>
{/if}

<PopupMenu bind:open={menuOpen} anchor={menuAnchor} heading={menuHeading} items={menuItems} />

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
  event={editingEvent}
  defaults={eventDefaults}
  onsave={saveEvent}
  ondelete={(event) => void removeEvent(event)}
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
  .ev {
    position: absolute;
    box-sizing: border-box;
    padding: 6px 8px;
    border: 0;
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
  }
  .ev b,
  .ev .when {
    display: block;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ev b {
    font-weight: 700;
  }
  .ev:hover {
    filter: brightness(0.97);
  }
  .ev:focus-visible {
    outline: 2px solid var(--brand);
    outline-offset: 1px;
  }
  .ev-off {
    background: var(--bg-subtle);
    color: var(--ink-muted);
    border: 1px dashed var(--line-strong);
  }
  .ev-moved {
    background: var(--warning-soft);
  }
  .ev-other {
    background: var(--info-soft);
  }
  .ev-next {
    box-shadow: 0 0 0 2px var(--brand-strong);
  }
  .drop {
    position: absolute;
    left: 4px;
    right: 4px;
    padding: 4px 8px;
    box-sizing: border-box;
    border: 2px dashed var(--brand);
    border-radius: 8px;
    background: color-mix(in srgb, var(--brand-soft) 60%, transparent);
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--brand-strong);
    pointer-events: none;
  }
  .side {
    width: 280px;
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
