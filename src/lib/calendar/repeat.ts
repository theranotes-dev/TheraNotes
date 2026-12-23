// 重複的行程：某一天是不是其中一次、「僅這一次」改到哪裡、整個系列一起移動。
// 只做計算，不讀資料、不碰畫面，方便測試。
//
// 「僅這一次」的調整存在行程的 exceptions：原本是哪一天（original_date）、改到哪一天幾點。

import { addDays, minutesOfDay, normalizeTime, parseYmd, toYmd } from '#lib/today/schedule.ts';
import type { EventInput } from './calendarData.ts';
import type { CalendarEvent, EventException } from './week.ts';

/** 一次行程的時間 */
export type EventSlot = { date: string; start: string; end: string };
/** 行程落在某一天的那一次；original 是依重複規則原本的日期 */
export type Occurrence = EventSlot & { original: string; adjusted: boolean };

type Series = Pick<CalendarEvent, 'event_date' | 'repeat_rule' | 'repeat_until'>;

/** 這一天是不是依重複規則會發生的日期（不看單次調整） */
export function isRepeatDate(event: Series, date: string): boolean {
  if (event.repeat_rule === 'none') return date === event.event_date;
  if (date < event.event_date) return false;
  if (event.repeat_until && date > event.repeat_until) return false;
  const start = parseYmd(event.event_date);
  const day = parseYmd(date);
  if (!start || !day) return false;
  if (event.repeat_rule === 'weekly') return day.getDay() === start.getDay();
  // 每月：同一個日期；該月沒有這一天（例如 31 日）就略過
  return day.getDate() === start.getDate();
}

/** 行程在這幾天裡的每一次，單次調整過的放在調整後的日期 */
export function occurrencesOn(event: CalendarEvent, dates: string[]): Occurrence[] {
  const adjusted = new Set(event.exceptions.map((item) => item.original_date));
  const regular = dates
    .filter((date) => !adjusted.has(date) && isRepeatDate(event, date))
    .map((date) => ({
      original: date,
      date,
      start: event.start_time,
      end: event.end_time,
      adjusted: false
    }));
  const moved = event.exceptions
    .filter((item) => dates.includes(item.event_date) && isRepeatDate(event, item.original_date))
    .map((item) => ({
      original: item.original_date,
      date: item.event_date,
      start: item.start_time,
      end: item.end_time,
      adjusted: true
    }));
  return [...regular, ...moved];
}

/** 連續幾天一定會有一次：每月 31 日的行程最多隔 62 天 */
const SEARCH_DAYS = 70;

/**
 * 行程在今天以後最近的一次；都結束了就是最後一次。一次也沒有（結束日期早於開始）時是 null。
 * 給了 wanted 就只看符合的那幾次
 */
export function nearestOccurrence(
  event: CalendarEvent,
  today: string,
  wanted: (item: Occurrence) => boolean = () => true
): Occurrence | null {
  const at = (item: Occurrence) => `${item.date} ${item.start}`;
  const around = (from: string, step: 1 | -1) => {
    const day = parseYmd(from);
    if (!day) return [];
    const days = Array.from({ length: SEARCH_DAYS }, (_, i) => toYmd(addDays(day, i * step)));
    // 單獨調整過的可能落在這段時間以外
    const adjusted = event.exceptions.map((item) => item.event_date);
    return occurrencesOn(event, [...new Set([...days, ...adjusted])])
      .filter(wanted)
      .sort((a, b) => at(a).localeCompare(at(b)));
  };
  const next = around(event.event_date > today ? event.event_date : today, 1).find(
    (item) => item.date >= today
  );
  if (next) return next;
  const last = event.repeat_rule === 'none' ? event.event_date : (event.repeat_until ?? today);
  return around(last < today ? last : today, -1).at(-1) ?? null;
}

/** 行程目前的內容，寫回後端的格式 */
export function inputOf(event: CalendarEvent): EventInput {
  const { title, event_date, start_time, end_time, repeat_rule, repeat_until, notes, exceptions } =
    event;
  return {
    title,
    event_date,
    start_time,
    end_time,
    repeat_rule,
    repeat_until,
    notes,
    exceptions: exceptions.map((item) => ({ ...item }))
  };
}

/** 只留下仍對得上重複規則的單次調整 */
function keptExceptions(exceptions: EventException[], next: Series): EventException[] {
  if (next.repeat_rule === 'none') return [];
  return exceptions.filter((item) => isRepeatDate(next, item.original_date));
}

/** 僅調整這一次；改回原本的時間時，等於沒有調整 */
export function adjustOnce(event: CalendarEvent, original: string, slot: EventSlot): EventInput {
  const input = inputOf(event);
  const others = input.exceptions.filter((item) => item.original_date !== original);
  const unchanged =
    slot.date === original &&
    minutesOfDay(slot.start) === minutesOfDay(event.start_time) &&
    minutesOfDay(slot.end) === minutesOfDay(event.end_time);
  if (!unchanged) {
    others.push({
      original_date: original,
      event_date: slot.date,
      start_time: normalizeTime(slot.start),
      end_time: normalizeTime(slot.end)
    });
  }
  return { ...input, exceptions: others };
}

/** 把這一次還原成依重複規則的時間 */
export function restoreOnce(event: CalendarEvent, original: string): EventInput {
  const input = inputOf(event);
  return {
    ...input,
    exceptions: input.exceptions.filter((item) => item.original_date !== original)
  };
}

/** 兩個日期相差幾天。用 UTC 計算，不受日光節約時間影響 */
function dayNumber(date: string): number {
  const day = parseYmd(date) ?? new Date(NaN);
  return Date.UTC(day.getFullYear(), day.getMonth(), day.getDate()) / 86_400_000;
}

/** 某一年某個月的這一天；該月沒有這一天時是 null。month 可以超出 0 到 11 */
function monthDate(year: number, month: number, day: number): string | null {
  const date = new Date(year, month, day);
  return date.getDate() === day ? toYmd(date) : null;
}

/** 系列中的一次移動後在哪一天；該月沒有這一天時是 null */
type Shift = (date: string) => string | null;

function shiftOf(rule: CalendarEvent['repeat_rule'], from: string, to: string): Shift {
  const start = parseYmd(from);
  const target = parseYmd(to);
  if (!start || !target) return (date) => date;
  if (rule === 'monthly') {
    const months =
      (target.getFullYear() - start.getFullYear()) * 12 + target.getMonth() - start.getMonth();
    return (date) => {
      const day = parseYmd(date);
      if (!day) return null;
      return monthDate(day.getFullYear(), day.getMonth() + months, target.getDate());
    };
  }
  const days = dayNumber(to) - dayNumber(from);
  return (date) => {
    const day = parseYmd(date);
    return day ? toYmd(addDays(day, days)) : null;
  };
}

/**
 * 在視窗裡改過系列的日期或重複規則後，要留下的單次調整。
 * 只改日期時（例如週五改成週四），每一次的調整跟到同一週或同一個月的新日期。
 */
export function realignExceptions(event: CalendarEvent, next: Series): EventException[] {
  if (next.repeat_rule !== event.repeat_rule || next.event_date === event.event_date) {
    return keptExceptions(event.exceptions, next);
  }
  let shift: Shift;
  if (next.repeat_rule === 'monthly') {
    const target = parseYmd(next.event_date)?.getDate() ?? 0;
    shift = (date) => {
      const day = parseYmd(date);
      return day && monthDate(day.getFullYear(), day.getMonth(), target);
    };
  } else {
    // 相差幾天，換算成 -3 到 3：系列延後一週開始時，已調整的那幾次仍在原本的日期
    const days = dayNumber(next.event_date) - dayNumber(event.event_date);
    const nearest = ((((days + 3) % 7) + 7) % 7) - 3;
    shift = (date) => {
      const day = parseYmd(date);
      return day && toYmd(addDays(day, nearest));
    };
  }
  const moved = event.exceptions.flatMap((item) => {
    const date = shift(item.original_date);
    return date ? [{ ...item, original_date: date }] : [];
  });
  return keptExceptions(moved, next);
}

/** 系列的下一次（不看結束日期） */
function following(event: Series, date: string): string | null {
  const day = parseYmd(date);
  if (!day) return null;
  if (event.repeat_rule === 'weekly') return toYmd(addDays(day, 7));
  const start = parseYmd(event.event_date);
  if (!start) return null;
  // 31 日最多隔兩個月一定有；2 月 29 日最多隔 1 個月就有別的月份
  for (let months = 1; months <= 3; months += 1) {
    const next = monthDate(day.getFullYear(), day.getMonth() + months, start.getDate());
    if (next) return next;
  }
  return null;
}

/** 有結束日期的系列，最後一次是哪一天 */
function lastDate(event: Series): string | null {
  if (!event.repeat_until || event.repeat_until < event.event_date) return null;
  let last = event.event_date;
  for (;;) {
    const next = following(event, last);
    if (!next || next > event.repeat_until) return last;
    last = next;
  }
}

/**
 * 整個系列照這一次的移動一起改：original 是被移動的那一次原本的日期。
 * 其他已經單獨調整過的，維持在調整後的時間；被移動的這一次不再是例外。
 * 結束日期只在會多出或少掉一次時才跟著移動。
 */
export function moveSeries(event: CalendarEvent, original: string, slot: EventSlot): EventInput {
  const input = inputOf(event);
  const shift = shiftOf(event.repeat_rule, original, slot.date);
  // 第一次所在的月份沒有這一天時，從下一個有這一天的月份開始
  let from: string | null = event.event_date;
  let first = shift(from);
  while (first === null && (from = following(event, from))) first = shift(from);
  const moved: Series = {
    event_date: first ?? slot.date,
    repeat_rule: event.repeat_rule,
    repeat_until: event.repeat_until
  };
  const last = lastDate(event);
  if (last !== null) {
    const newLast = shift(last);
    const afterLast = newLast === null ? null : following(moved, newLast);
    if (
      newLast !== null &&
      (newLast > event.repeat_until! || (afterLast !== null && afterLast <= event.repeat_until!))
    ) {
      moved.repeat_until = newLast;
    }
  }
  const exceptions = input.exceptions.flatMap((item) => {
    if (item.original_date === original) return [];
    const date = shift(item.original_date);
    return date === null ? [] : [{ ...item, original_date: date }];
  });
  return {
    ...input,
    ...moved,
    start_time: normalizeTime(slot.start),
    end_time: normalizeTime(slot.end),
    exceptions: keptExceptions(exceptions, moved)
  };
}
