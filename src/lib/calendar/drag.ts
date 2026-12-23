// 在行事曆上拖曳：移動色塊、調整上下緣、在空白處拉出一段時間，各會得到什麼時間。
// 只做計算；跟著滑鼠的部分在 gridPointer.ts。

import { minutesOfDay } from '#lib/today/schedule.ts';
import { HOUR_HEIGHT, timeText } from './week.ts';

/** 拖曳時對齊的間隔（分鐘），也是拉出或縮短後最短的長度 */
export const SNAP_MINUTES = 15;
const DAY_MINUTES = 24 * 60;
/** 點按空白處時預設的長度（分鐘） */
const CLICK_MINUTES = 60;

/** 一段時間：哪一天、幾點開始、多久 */
export type Span = { date: string; time: string; duration: number };
export type Edge = 'start' | 'end';

const clamp = (value: number, low: number, high: number) => Math.max(low, Math.min(high, value));
const snap = (minutes: number) => Math.round(minutes / SNAP_MINUTES) * SNAP_MINUTES;
const startOf = (span: Span) => minutesOfDay(span.time) ?? 0;

export function sameSpan(a: Span, b: Span): boolean {
  return a.date === b.date && startOf(a) === startOf(b) && a.duration === b.duration;
}

/** 其他行程最晚記到 23:59。拖曳時當作到 24:00，移到別的時間才不會少一分鐘 */
export function untilMidnight(span: Span): Span {
  const lastMinute = startOf(span) + span.duration === DAY_MINUTES - 1;
  return lastMinute ? { ...span, duration: span.duration + 1 } : span;
}

/** 格線上的位置（px）是從午夜起算的第幾分鐘，沒有對齊 */
export function minutesAt(offset: number, startHour: number): number {
  return startHour * 60 + (offset * 60) / HOUR_HEIGHT;
}

/** 移到 date 那天、上下移動 delta 分鐘。只換日期時保留原本的時間（例如 09:10） */
export function movedSpan(span: Span, date: string, delta: number): Span {
  const start = startOf(span);
  if (Math.abs(delta) < SNAP_MINUTES / 2) return { ...span, date };
  const latest = Math.floor((DAY_MINUTES - span.duration) / SNAP_MINUTES) * SNAP_MINUTES;
  return { ...span, date, time: timeText(clamp(snap(start + delta), 0, Math.max(0, latest))) };
}

/**
 * 上緣或下緣移動 delta 分鐘。最長 max 分鐘。
 * usual 是平常的長度（例如一場 50 分鐘），不在 15 分鐘的格子上，接近時也會對齊。
 */
export function resizedSpan(
  span: Span,
  edge: Edge,
  delta: number,
  { max = DAY_MINUTES, usual }: { max?: number; usual?: number } = {}
): Span {
  if (Math.abs(delta) < SNAP_MINUTES / 2) return span;
  const start = startOf(span);
  const end = start + span.duration;
  const near = (minutes: number, usualAt: number) =>
    Math.abs(minutes - usualAt) < Math.abs(minutes - snap(minutes)) ? usualAt : snap(minutes);
  if (edge === 'start') {
    const from = clamp(
      near(start + delta, usual ? end - usual : NaN),
      Math.max(0, end - max),
      Math.min(end, DAY_MINUTES) - SNAP_MINUTES
    );
    return { ...span, time: timeText(from), duration: end - from };
  }
  // 原本就跨過午夜的（23:30 起 50 分鐘）可以維持，不能再往後延長
  const to = clamp(
    near(end + delta, usual ? start + usual : NaN),
    start + SNAP_MINUTES,
    Math.max(end, Math.min(DAY_MINUTES, start + max))
  );
  return { ...span, duration: to - start };
}

/** 在空白處從 from 拉到 to（分鐘） */
export function drawnSpan(date: string, from: number, to: number): Span {
  const low = Math.floor(Math.min(from, to) / SNAP_MINUTES) * SNAP_MINUTES;
  const high = Math.ceil(Math.max(from, to) / SNAP_MINUTES) * SNAP_MINUTES;
  const start = clamp(low, 0, DAY_MINUTES - SNAP_MINUTES);
  const end = clamp(high, start + SNAP_MINUTES, DAY_MINUTES);
  return { date, time: timeText(start), duration: end - start };
}

/** 在空白處點按：從點到的那一刻鐘開始，預設一小時 */
export function clickedSpan(date: string, minutes: number): Span {
  const span = drawnSpan(date, minutes, minutes);
  return { ...span, duration: Math.min(CLICK_MINUTES, DAY_MINUTES - startOf(span)) };
}

/** 結束時間。其他行程要在當天結束，24:00 寫成 23:59 */
export function spanEnd(span: Span): string {
  return timeText(Math.min(DAY_MINUTES - 1, startOf(span) + span.duration));
}
