// 行事曆（畫布 A2）的一週：哪一天幾點有哪些晤談與其他行程、本週調整、時間不固定的個案，
// 以及改期、請假、還原時要寫入的資料。只做計算，不讀資料、不碰畫面，方便測試。
//
// 哪一場晤談算數沿用今日頁的規則（#lib/today/schedule.ts 的 planWeek、weekAdjustments）：
// 一位個案一週一筆調整，cancelled 是請假，scheduled 是改期或不固定時段的排定。

import type { Appointment, Case } from '#lib/types.ts';
import {
  addDays,
  DEFAULT_DURATION,
  fixedSlotDate,
  hasFixedSlot,
  isActiveCase,
  minutesOfDay,
  normalizeTime,
  parseYmd,
  planWeek,
  toYmd,
  weekAdjustments
} from '#lib/today/schedule.ts';

/** 時間格線預設從 08:00 到 24:00（最後一列是 23:00）。有更早或更晚的行程時會往外延伸 */
export const GRID_START_HOUR = 8;
export const GRID_END_HOUR = 24;
/** 每小時的高度（px），與畫布相同 */
export const HOUR_HEIGHT = 58;
/** 一場晤談可以設定的長度（分鐘），與設定裡的預設長度相同 */
export const DURATION_MIN = 10;
export const DURATION_MAX = 240;
/** 拖曳排定時間時對齊的間隔（分鐘） */
export const SNAP_MINUTES = 15;

export type RepeatRule = 'none' | 'weekly' | 'monthly';

/** 其他行程（events 資料表） */
export type CalendarEvent = {
  id: number;
  title: string;
  event_date: string;
  start_time: string;
  end_time: string;
  repeat_rule: RepeatRule;
  repeat_until: string | null;
  notes: string | null;
};

/** 送給 replace_week_appointments 的一筆調整 */
export type AppointmentInput = {
  appointment_date: string;
  appointment_time: string;
  duration: number;
  status: 'scheduled' | 'cancelled' | 'completed';
  is_from_recurring: boolean;
  notes: string | null;
};

/**
 * fixed：固定時段（可能只調整了長度）。moved：固定時段改到別的時間。
 * flexible：時間不固定的個案這週排定的時間。leave：請假（留在原本的位置，以虛線顯示）。
 */
export type SessionKind = 'fixed' | 'moved' | 'flexible' | 'leave';

export type SessionBlock = {
  type: 'session';
  key: string;
  caseId: number;
  name: string;
  clientId: string;
  /** YYYY-MM-DD */
  date: string;
  /** HH:MM */
  time: string;
  duration: number;
  kind: SessionKind;
  /** 個案是否有固定時段（決定選單是「還原成固定時段」還是「取消本週排程」） */
  hasSlot: boolean;
  /** 這一週有沒有調整（改期、請假、排定或長度） */
  adjusted: boolean;
  /** 本週接下來的第一場 */
  next: boolean;
};

export type EventBlock = {
  type: 'event';
  key: string;
  event: CalendarEvent;
  date: string;
  time: string;
  duration: number;
};

export type Block = SessionBlock | EventBlock;

/** 同一時間重疊的行程並排：lane 是第幾欄，lanes 是共幾欄 */
export type Placed = Block & { lane: number; lanes: number };

export type Slot = { date: string; time: string };

/**
 * 本週調整（只列有固定時段的個案）。
 * leave：請假，from 是原本那一場的時間。moved：改期，from 是固定時段、to 是改到的時間。
 * length：時間沒變、只改了這一場的長度。
 */
export type Adjustment = {
  caseId: number;
  name: string;
  kind: 'leave' | 'moved' | 'length';
  from: Slot | null;
  to: (Slot & { duration: number }) | null;
};

/** 時間不固定的個案這一週的狀態 */
export type FlexibleItem = {
  caseId: number;
  name: string;
  clientId: string;
  state: 'scheduled' | 'leave' | 'unscheduled';
  slot: Slot | null;
};

export type WeekModel = {
  /** 這一週的七天（從設定的每週起始日開始），YYYY-MM-DD */
  dates: string[];
  /** 這七天各自的行程，已排好並排的位置 */
  days: Placed[][];
  adjustments: Adjustment[];
  flexible: FlexibleItem[];
  /** 時間格線的範圍（整點） */
  startHour: number;
  endHour: number;
};

/** 星期幾，1 是週一、7 是週日 */
export function weekdayOf(date: string): number {
  const day = parseYmd(date);
  return day ? day.getDay() || 7 : 1;
}

/** 這一週的七天裡，某個星期幾（1 是週一、7 是週日）是哪一天 */
export function dateOfWeekday(dates: string[], weekday: number): string {
  return dates.find((date) => weekdayOf(date) === weekday) ?? dates[0];
}

function timeText(minutes: number): string {
  return `${String(Math.floor(minutes / 60)).padStart(2, '0')}:${String(minutes % 60).padStart(2, '0')}`;
}

/** 開始時間加上長度，回傳結束時間 HH:MM（超過午夜時停在 24:00） */
export function endTime(time: string, duration: number): string {
  const start = minutesOfDay(time) ?? 0;
  return timeText(Math.min(24 * 60, start + duration));
}

/** ISO 週次：週一開始，含該年第一個星期四的那一週是第 1 週 */
export function isoWeek(date: Date): { year: number; week: number } {
  const thursday = addDays(date, 4 - (date.getDay() || 7));
  const yearStart = new Date(thursday.getFullYear(), 0, 1);
  const week = Math.floor((thursday.getTime() - yearStart.getTime()) / 86_400_000 / 7) + 1;
  return { year: thursday.getFullYear(), week };
}

/** 某個行程在這一週落在哪幾天 */
export function eventDates(event: CalendarEvent, dates: string[]): string[] {
  const start = parseYmd(event.event_date);
  if (!start) return [];
  return dates.filter((date) => {
    if (date < event.event_date) return false;
    if (event.repeat_rule === 'none') return date === event.event_date;
    if (event.repeat_until && date > event.repeat_until) return false;
    const day = parseYmd(date);
    if (!day) return false;
    if (event.repeat_rule === 'weekly') return day.getDay() === start.getDay();
    // 每月：同一個日期；該月沒有這一天（例如 31 日）就略過
    return day.getDate() === start.getDate();
  });
}

function eventDuration(event: CalendarEvent): number {
  const start = minutesOfDay(event.start_time);
  const end = minutesOfDay(event.end_time);
  return start !== null && end !== null && end > start ? end - start : 60;
}

function startOf(block: Block): number {
  return minutesOfDay(block.time) ?? 0;
}

/** 同一天重疊的行程並排：依開始時間排好，重疊的放在不同欄 */
export function placeDay(blocks: Block[]): Placed[] {
  const sorted = [...blocks].sort(
    (a, b) => startOf(a) - startOf(b) || b.duration - a.duration || a.key.localeCompare(b.key, 'en')
  );
  const placed: Placed[] = [];
  let cluster: Placed[] = [];
  let laneEnds: number[] = [];
  let clusterEnd = -1;

  const closeCluster = () => {
    for (const item of cluster) item.lanes = laneEnds.length;
    cluster = [];
    laneEnds = [];
  };

  for (const block of sorted) {
    const start = startOf(block);
    const end = start + Math.max(1, block.duration);
    if (start >= clusterEnd) closeCluster();
    let lane = laneEnds.findIndex((laneEnd) => laneEnd <= start);
    if (lane === -1) {
      lane = laneEnds.length;
      laneEnds.push(end);
    } else {
      laneEnds[lane] = end;
    }
    const item = { ...block, lane, lanes: 1 } as Placed;
    cluster.push(item);
    placed.push(item);
    clusterEnd = Math.max(clusterEnd, end);
  }
  closeCluster();
  return placed;
}

export function buildWeek(input: {
  cases: Case[];
  appointments: Appointment[];
  events: CalendarEvent[];
  /** 這一週的第一天 */
  firstDay: Date;
  now: Date;
  /** 固定時段的晤談長度（分鐘），預設 50 */
  sessionMinutes?: number;
}): WeekModel {
  const { cases, appointments, events, firstDay, now } = input;
  const sessionMinutes = input.sessionMinutes ?? DEFAULT_DURATION;
  const dates = Array.from({ length: 7 }, (_, index) => toYmd(addDays(firstDay, index)));
  const byId = new Map(cases.map((item) => [item.id, item]));
  const adjustmentOf = weekAdjustments(appointments, firstDay);
  const plan = planWeek(cases, appointments, firstDay, sessionMinutes);

  const blocks: Block[] = [];
  const adjustments: Adjustment[] = [];

  for (const occurrence of plan.occurrences) {
    const item = byId.get(occurrence.caseId);
    if (!item) continue;
    // 隔週沒輪到的那一週，另外排定的晤談與時間不固定的個案相同
    const slotDate = fixedSlotDate(item, firstDay);
    const slot = slotDate !== null;
    const adjusted = adjustmentOf.has(item.id);
    const kind: SessionKind = !slot ? 'flexible' : occurrence.moved ? 'moved' : 'fixed';
    blocks.push({
      type: 'session',
      key: `case-${item.id}`,
      caseId: item.id,
      name: item.name,
      clientId: item.client_id,
      date: occurrence.date,
      time: occurrence.time,
      duration: occurrence.duration,
      kind,
      hasSlot: slot,
      adjusted,
      next: false
    });
    if (slotDate !== null && adjusted) {
      const original = {
        date: slotDate,
        time: normalizeTime(item.recurr_start_time ?? '')
      };
      const to = { date: occurrence.date, time: occurrence.time, duration: occurrence.duration };
      adjustments.push({
        caseId: item.id,
        name: item.name,
        kind: occurrence.moved ? 'moved' : 'length',
        from: occurrence.moved ? original : null,
        to
      });
    }
  }

  // 請假：留在原本那一場的位置
  for (const item of cases) {
    const adjustment = adjustmentOf.get(item.id);
    if (!isActiveCase(item) || adjustment?.status !== 'cancelled') continue;
    if (minutesOfDay(adjustment.appointment_time) === null) continue;
    if (hasFixedSlot(item) && fixedSlotDate(item, firstDay) === null) continue;
    const slot = {
      date: adjustment.appointment_date,
      time: normalizeTime(adjustment.appointment_time)
    };
    blocks.push({
      type: 'session',
      key: `case-${item.id}`,
      caseId: item.id,
      name: item.name,
      clientId: item.client_id,
      ...slot,
      duration: adjustment.duration > 0 ? adjustment.duration : sessionMinutes,
      kind: 'leave',
      hasSlot: hasFixedSlot(item),
      adjusted: true,
      next: false
    });
    if (hasFixedSlot(item)) {
      adjustments.push({ caseId: item.id, name: item.name, kind: 'leave', from: slot, to: null });
    }
  }

  // 本週接下來的第一場（還沒結束的晤談，不含請假）
  const nowMinutes = now.getHours() * 60 + now.getMinutes();
  const today = toYmd(now);
  const upcoming = blocks
    .filter((block): block is SessionBlock => block.type === 'session' && block.kind !== 'leave')
    .filter((block) => {
      if (block.date !== today) return block.date > today;
      return startOf(block) + block.duration > nowMinutes;
    })
    .sort((a, b) => a.date.localeCompare(b.date) || startOf(a) - startOf(b));
  if (upcoming[0] && dates.includes(today)) upcoming[0].next = true;

  for (const event of events) {
    for (const date of eventDates(event, dates)) {
      if (minutesOfDay(event.start_time) === null) continue;
      blocks.push({
        type: 'event',
        key: `event-${event.id}-${date}`,
        event,
        date,
        time: normalizeTime(event.start_time),
        duration: eventDuration(event)
      });
    }
  }

  // 時間不固定的個案
  const flexible: FlexibleItem[] = cases
    .filter((item) => isActiveCase(item) && item.is_flexible_time === 1 && !hasFixedSlot(item))
    .map((item) => {
      const block = blocks.find(
        (entry): entry is SessionBlock => entry.type === 'session' && entry.caseId === item.id
      );
      return {
        caseId: item.id,
        name: item.name,
        clientId: item.client_id,
        state: !block ? 'unscheduled' : block.kind === 'leave' ? 'leave' : 'scheduled',
        slot: block ? { date: block.date, time: block.time } : null
      } satisfies FlexibleItem;
    })
    .sort(
      (a, b) =>
        (a.state === 'unscheduled' ? 0 : 1) - (b.state === 'unscheduled' ? 0 : 1) ||
        a.clientId.localeCompare(b.clientId, 'zh-Hant')
    );

  adjustments.sort((a, b) => {
    const left = a.from ?? a.to;
    const right = b.from ?? b.to;
    return (
      (left?.date ?? '').localeCompare(right?.date ?? '') ||
      (left?.time ?? '').localeCompare(right?.time ?? '')
    );
  });

  let startHour = GRID_START_HOUR;
  let endHour = GRID_END_HOUR;
  for (const block of blocks) {
    const start = startOf(block);
    startHour = Math.min(startHour, Math.floor(start / 60));
    endHour = Math.max(endHour, Math.min(24, Math.ceil((start + block.duration) / 60)));
  }

  return {
    dates,
    days: dates.map((date) => placeDay(blocks.filter((block) => block.date === date))),
    adjustments,
    flexible,
    startHour,
    endHour
  };
}

/** 行程在格線上的位置（px） */
export function blockBox(block: Block, startHour: number): { top: number; height: number } {
  const top = ((startOf(block) - startHour * 60) * HOUR_HEIGHT) / 60;
  const height = Math.max(24, Math.round((block.duration * HOUR_HEIGHT) / 60));
  return { top: Math.round(top), height };
}

/** 格線上的位置（px）換成時間，對齊 SNAP_MINUTES */
export function timeAt(offset: number, startHour: number): string {
  const raw = startHour * 60 + (offset * 60) / HOUR_HEIGHT;
  const snapped = Math.round(raw / SNAP_MINUTES) * SNAP_MINUTES;
  return timeText(Math.max(0, Math.min(24 * 60 - SNAP_MINUTES, snapped)));
}

/**
 * 這一週與指定時段重疊的行程（不含同一位個案自己，也不含請假）。
 * 給改期與排定時提醒用。
 */
export function overlapping(
  days: Placed[][],
  slot: Slot & { duration: number },
  caseId: number | null
): Block[] {
  const start = minutesOfDay(slot.time);
  if (start === null) return [];
  const end = start + slot.duration;
  return days
    .flat()
    .filter((block) => block.date === slot.date)
    .filter(
      (block) => block.type === 'event' || (block.caseId !== caseId && block.kind !== 'leave')
    )
    .filter((block) => startOf(block) < end && start < startOf(block) + block.duration);
}

/** 改期或排定時要寫入的資料。固定時段的個案附上原時段的註記（與 1.x 相同的寫法） */
export function rescheduleRows(item: Case, slot: Slot & { duration: number }): AppointmentInput[] {
  const time = normalizeTime(slot.time);
  const weekday = weekdayOf(slot.date);
  const fixed = hasFixedSlot(item);
  return [
    {
      appointment_date: slot.date,
      appointment_time: time,
      duration: slot.duration,
      status: 'scheduled',
      is_from_recurring: fixed,
      notes: fixed
        ? `調整時間：從週${item.recurr_day_of_week} ${normalizeTime(item.recurr_start_time ?? '')} 調整至週${weekday} ${time}`
        : `排定時間：週${weekday} ${time}`
    }
  ];
}

/** 請假時要寫入的資料：記在這一場原本的位置 */
export function leaveRows(item: Case, block: SessionBlock): AppointmentInput[] {
  return [
    {
      appointment_date: block.date,
      appointment_time: normalizeTime(block.time),
      duration: block.duration,
      status: 'cancelled',
      is_from_recurring: hasFixedSlot(item),
      notes: '標記請假'
    }
  ];
}
