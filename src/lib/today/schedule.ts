// 今日頁的排程推算：由個案的固定時段與行事曆上的調整，算出某一天有哪些晤談、
// 哪些紀錄待補、這一週共有幾場。只做計算，不讀資料、不碰畫面，方便測試。
//
// 行事曆的調整沿用 1.x 的資料：appointments 資料表裡，一位個案一週一筆。
// 「一週」從設定的每週起始日（週一或週日，預設週一）算起。
// status 是 cancelled 表示該週請假；scheduled 表示該週改到這一天這個時間
// （固定時段的個案是改期，不固定時段的個案是當週排定的時間）。
// 隔週的固定時段由起算日推算，沒有輪到的那一週不產生晤談；該週若另外排定了時間，照排定的顯示。

import { dateDisplay, type WeekStart } from '#lib/i18n/dateFormat.svelte.ts';
import type { Appointment, Case } from '#lib/types.ts';

/** 晤談預設的長度（分鐘）。使用者可以在設定調整，這是還沒設定時的值 */
export const DEFAULT_DURATION = 50;
/** 待補紀錄預設看今天與過去幾天。使用者可以在設定調整 */
export const DEFAULT_PENDING_DAYS = 14;
/** 找下一場時看幾週（含本週）。隔週的個案請假一次後，下一場在四週之後 */
const WEEKS_AHEAD = 5;

const INACTIVE_STATUSES = new Set(['結案', '取消', '轉介']);

export type Occurrence = {
  caseId: number;
  /** YYYY-MM-DD */
  date: string;
  /** HH:MM */
  time: string;
  duration: number;
  /** 是否由固定時段改到別的時間 */
  moved: boolean;
};

export type WeekPlan = {
  occurrences: Occurrence[];
  /** 這一週請假的場數 */
  leaves: number;
};

export type SessionRef = {
  id: number;
  case_id: number;
  session_date: string;
  session_time: string | null;
};

export type Dismissal = {
  case_id: number;
  session_date: string;
  /** 本地時間 YYYY-MM-DDTHH:MM；null 表示一直隱藏 */
  hidden_until: string | null;
};

export type TodayData = {
  sessions: SessionRef[];
  counts_before_today: { case_id: number; count: number }[];
  dismissals: Dismissal[];
};

export type SlotState = 'done' | 'pending' | 'hidden' | 'next' | 'later';

export type Slot = {
  caseId: number;
  name: string;
  clientId: string;
  time: string;
  /**
   * done：已有紀錄。pending：已結束、紀錄待補。hidden：已結束、待補的提醒被隱藏。
   * next：下一場（或進行中）。later：更晚的場次。
   */
  state: SlotState;
  /** 距離開始還有幾分鐘；0 或負數表示已經開始（只有 next 會用到） */
  minutesUntil: number;
  /** 危機程度為中或高時才有 */
  risk: '中' | '高' | null;
  /** 第幾次晤談 */
  number: number;
  location: string | null;
};

export type PendingItem = {
  caseId: number;
  name: string;
  date: string;
  time: string;
  risk: '中' | '高' | null;
};

export type TodayModel = {
  /** 今天，YYYY-MM-DD */
  date: string;
  slots: Slot[];
  /** 今天已結束（或已有紀錄）的場數 */
  doneCount: number;
  /** 今天與過去幾天（依設定）已結束、還沒有紀錄的晤談，新的在前 */
  pending: PendingItem[];
  week: {
    /** 這一週從第一天起，每天各有幾場 */
    perDay: number[];
    /** 今天是這一週的第幾天（0 是第一天） */
    todayIndex: number;
    /** 含請假的總場數 */
    total: number;
    leaves: number;
    moved: number;
  };
  /** 今天之後最近的一場（今天沒有晤談時顯示） */
  next: { caseId: number; name: string; date: string; time: string } | null;
};

/** 本地時間的 YYYY-MM-DD */
export function toYmd(date: Date): string {
  const y = date.getFullYear();
  const m = String(date.getMonth() + 1).padStart(2, '0');
  const d = String(date.getDate()).padStart(2, '0');
  return `${y}-${m}-${d}`;
}

/** 本地時間的 YYYY-MM-DDTHH:MM，可以直接用字串比較先後 */
export function toLocalStamp(date: Date): string {
  const h = String(date.getHours()).padStart(2, '0');
  const min = String(date.getMinutes()).padStart(2, '0');
  return `${toYmd(date)}T${h}:${min}`;
}

export function addDays(date: Date, days: number): Date {
  return new Date(date.getFullYear(), date.getMonth(), date.getDate() + days);
}

/** 該日期所在那一週的第一天。weekStart 預設為設定的每週起始日（1 是週一，0 是週日） */
export function startOfWeek(date: Date, weekStart: WeekStart = dateDisplay.weekStart): Date {
  return addDays(date, -((date.getDay() - weekStart + 7) % 7));
}

/** 該日期所在那一週的週一 */
export function mondayOf(date: Date): Date {
  return startOfWeek(date, 1);
}

/** date 是 first 那一週的第幾天（0 是 first 當天） */
export function dayIndex(date: Date, first: Date): number {
  return (date.getDay() - first.getDay() + 7) % 7;
}

/** 某個星期幾（1 是週一、7 是週日，與 recurr_day_of_week 相同）在 first 那一週的日期 */
export function weekdayDate(weekday: number, first: Date): Date {
  return addDays(first, ((weekday % 7) - first.getDay() + 7) % 7);
}

/** 一到日（1 是週一、7 是週日）依每週起始日排列 */
export function weekdaysInOrder(weekStart: WeekStart = dateDisplay.weekStart): number[] {
  return weekStart === 0 ? [7, 1, 2, 3, 4, 5, 6] : [1, 2, 3, 4, 5, 6, 7];
}

export function parseYmd(value: string): Date | null {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(value);
  if (!match) return null;
  return new Date(Number(match[1]), Number(match[2]) - 1, Number(match[3]));
}

/** 「HH:MM」換成從零點起算的分鐘數；格式不對時回傳 null */
export function minutesOfDay(time: string | null | undefined): number | null {
  const match = /^(\d{1,2}):(\d{2})/.exec(time ?? '');
  if (!match) return null;
  const hours = Number(match[1]);
  const minutes = Number(match[2]);
  return hours < 24 && minutes < 60 ? hours * 60 + minutes : null;
}

/** 「9:05」「09:05:00」之類的寫法統一成「09:05」；格式不對時原樣回傳 */
export function normalizeTime(time: string): string {
  const minutes = minutesOfDay(time);
  if (minutes === null) return time;
  return `${String(Math.floor(minutes / 60)).padStart(2, '0')}:${String(minutes % 60).padStart(2, '0')}`;
}

export function isActiveCase(item: Case): boolean {
  return !INACTIVE_STATUSES.has(item.case_status);
}

/** 個案有沒有固定時段（不是時間不固定，且有星期與開始時間） */
export function hasFixedSlot(item: Case): boolean {
  return (
    !item.is_flexible_time &&
    !!item.recurr_day_of_week &&
    minutesOfDay(item.recurr_start_time) !== null
  );
}

/** 隔週的個案，date 是不是輪到的那一週。anchor 是其中一次有晤談的日期，兩者要是同一個星期幾 */
export function isOnWeek(anchor: string, date: Date): boolean {
  const start = parseYmd(anchor);
  if (!start) return true;
  const days = Math.round(
    (Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()) -
      Date.UTC(start.getFullYear(), start.getMonth(), start.getDate())) /
      86_400_000
  );
  return Math.abs(Math.floor(days / 7)) % 2 === 0;
}

export function isFortnightly(item: Case): boolean {
  return item.recurr_interval_weeks === 2 && parseYmd(item.recurr_anchor_date ?? '') !== null;
}

/** 固定時段在 firstDay 那一週是哪一天；沒有固定時段，或隔週沒輪到時回傳 null */
export function fixedSlotDate(item: Case, firstDay: Date): string | null {
  if (!hasFixedSlot(item)) return null;
  const date = weekdayDate(item.recurr_day_of_week ?? 1, firstDay);
  if (isFortnightly(item) && !isOnWeek(item.recurr_anchor_date ?? '', date)) return null;
  return toYmd(date);
}

/**
 * 固定時段改到週日、或從週日改到別天的改期。換每週起始日時，週日會換到另一週，
 * 這類改期的原時段與新時段就不在同一週了（一位個案一週一筆的資料表達不了），需要使用者確認。
 */
export function crossesSunday(appointment: Appointment): boolean {
  if (appointment.status !== 'scheduled' || !appointment.is_from_recurring) return false;
  const match = /從週(\d+) \d{2}:\d{2}/.exec(appointment.notes ?? '');
  const day = parseYmd(appointment.appointment_date);
  if (!match || !day) return false;
  return (Number(match[1]) === 7) !== (day.getDay() === 0);
}

/**
 * 某一週（由第一天指定）每位個案算數的那一筆調整。
 * 一位個案一週一筆；同一週有多筆時以後面的為準（與 1.x 行事曆相同）。
 */
export function weekAdjustments(
  appointments: Appointment[],
  firstDay: Date
): Map<number, Appointment> {
  const first = toYmd(firstDay);
  const last = toYmd(addDays(firstDay, 6));
  const adjustments = new Map<number, Appointment>();
  for (const appointment of appointments) {
    if (appointment.appointment_date < first || appointment.appointment_date > last) continue;
    if (appointment.status === 'cancelled') {
      adjustments.set(appointment.case_id, appointment);
    } else if (appointment.status === 'scheduled') {
      const fromFixedSlot = /從週(\d+) (\d{2}:\d{2})/.test(appointment.notes ?? '');
      // 固定時段的改期要帶有原時段的註記；不固定時段的排定則不需要
      if (!appointment.is_from_recurring || fromFixedSlot) {
        adjustments.set(appointment.case_id, appointment);
      }
    }
  }
  return adjustments;
}

/**
 * 算出某一週（由第一天指定）實際會進行的晤談。
 * appointments 可以包含其他週的資料，這裡只取這一週的。
 * sessionMinutes 是固定時段的晤談長度（設定裡的預設長度）；改期與排定的晤談用它自己記錄的長度。
 */
export function planWeek(
  cases: Case[],
  appointments: Appointment[],
  firstDay: Date,
  sessionMinutes: number = DEFAULT_DURATION
): WeekPlan {
  const adjustments = weekAdjustments(appointments, firstDay);

  const occurrences: Occurrence[] = [];
  let leaves = 0;
  for (const item of cases) {
    if (!isActiveCase(item)) continue;
    const adjustment = adjustments.get(item.id);
    const slotDate = fixedSlotDate(item, firstDay);
    if (adjustment?.status === 'cancelled') {
      // 隔週沒輪到的那一週本來就沒有晤談，改成隔週之前留下的請假不算
      if (slotDate !== null || !hasFixedSlot(item)) leaves += 1;
      continue;
    }
    if (adjustment && minutesOfDay(adjustment.appointment_time) !== null) {
      const time = normalizeTime(adjustment.appointment_time);
      const slotTime = normalizeTime(item.recurr_start_time ?? '');
      occurrences.push({
        caseId: item.id,
        date: adjustment.appointment_date,
        time,
        duration: adjustment.duration > 0 ? adjustment.duration : sessionMinutes,
        moved: slotDate !== null && (slotDate !== adjustment.appointment_date || slotTime !== time)
      });
      continue;
    }
    if (slotDate !== null) {
      occurrences.push({
        caseId: item.id,
        date: slotDate,
        time: normalizeTime(item.recurr_start_time ?? ''),
        duration: sessionMinutes,
        moved: false
      });
    }
  }

  occurrences.sort(
    (a, b) => a.date.localeCompare(b.date) || a.time.localeCompare(b.time) || a.caseId - b.caseId
  );
  return { occurrences, leaves };
}

function riskOf(item: Case): '中' | '高' | null {
  return item.risk_level === '中' || item.risk_level === '高' ? item.risk_level : null;
}

/** 這一場是否已經結束 */
function hasEnded(occurrence: Occurrence, now: Date): boolean {
  const day = parseYmd(occurrence.date);
  const start = minutesOfDay(occurrence.time);
  if (!day || start === null) return false;
  const end = new Date(day.getTime());
  end.setMinutes(start + occurrence.duration);
  return now.getTime() >= end.getTime();
}

/** 找下一場時要讀取到哪一天 */
export function lookaheadEnd(now: Date): Date {
  return addDays(startOfWeek(now), WEEKS_AHEAD * 7 - 1);
}

/**
 * 今日頁要讀取的日期範圍：從待補紀錄範圍最早那一天所在那一週的第一天，到找下一場的最後一天。
 * pendingDays 是待補紀錄往回看的天數（0 表示只看今天）。
 */
export function todayRange(
  now: Date,
  pendingDays: number = DEFAULT_PENDING_DAYS
): { from: string; to: string; today: string } {
  return {
    from: toYmd(startOfWeek(addDays(now, -pendingDays))),
    to: toYmd(lookaheadEnd(now)),
    today: toYmd(now)
  };
}

export function buildToday(input: {
  cases: Case[];
  appointments: Appointment[];
  data: TodayData;
  now: Date;
  /** 待補紀錄往回看的天數，預設 14 */
  pendingDays?: number;
  /** 固定時段的晤談長度（分鐘），預設 50 */
  sessionMinutes?: number;
}): TodayModel {
  const { cases, appointments, data, now } = input;
  const pendingDays = input.pendingDays ?? DEFAULT_PENDING_DAYS;
  const sessionMinutes = input.sessionMinutes ?? DEFAULT_DURATION;
  const plan = (firstDay: Date) => planWeek(cases, appointments, firstDay, sessionMinutes);
  const today = toYmd(now);
  const nowStamp = toLocalStamp(now);
  const first = startOfWeek(now);
  const byId = new Map(cases.map((item) => [item.id, item]));

  const recorded = new Set(data.sessions.map((s) => `${s.case_id}|${s.session_date}`));
  const hidden = new Set(
    data.dismissals
      .filter((d) => d.hidden_until === null || d.hidden_until > nowStamp)
      .map((d) => `${d.case_id}|${d.session_date}`)
  );
  const countsBefore = new Map(data.counts_before_today.map((c) => [c.case_id, c.count]));

  const thisWeek = plan(first);
  const upcoming = [...thisWeek.occurrences];
  for (let week = 1; week < WEEKS_AHEAD; week += 1) {
    upcoming.push(...plan(addDays(first, week * 7)).occurrences);
  }
  // 待補紀錄範圍內的每一週（最早那一天所在的週到本週）
  const earliest = toYmd(addDays(now, -pendingDays));
  const past: Occurrence[] = [];
  for (
    let week = startOfWeek(addDays(now, -pendingDays));
    week.getTime() < first.getTime();
    week = addDays(week, 7)
  ) {
    past.push(...plan(week).occurrences);
  }

  // 今天的場次
  let nextTaken = false;
  let doneCount = 0;
  const slots: Slot[] = [];
  for (const occurrence of thisWeek.occurrences) {
    if (occurrence.date !== today) continue;
    const item = byId.get(occurrence.caseId);
    if (!item) continue;
    const key = `${occurrence.caseId}|${occurrence.date}`;
    const ended = hasEnded(occurrence, now);
    let state: SlotState;
    if (recorded.has(key)) state = 'done';
    else if (ended) state = hidden.has(key) ? 'hidden' : 'pending';
    else if (!nextTaken) {
      state = 'next';
      nextTaken = true;
    } else state = 'later';
    if (ended || state === 'done') doneCount += 1;
    const start = minutesOfDay(occurrence.time) ?? 0;
    slots.push({
      caseId: item.id,
      name: item.name,
      clientId: item.client_id,
      time: occurrence.time,
      state,
      minutesUntil: start - (now.getHours() * 60 + now.getMinutes()),
      risk: riskOf(item),
      number: (countsBefore.get(item.id) ?? 0) + 1,
      location: item.counseling_location?.trim() || null
    });
  }

  // 待補紀錄：今天與過去幾天內已結束、沒有紀錄、沒有被隱藏的場次
  const pending: PendingItem[] = [];
  for (const occurrence of [...past, ...thisWeek.occurrences]) {
    const item = byId.get(occurrence.caseId);
    if (!item || occurrence.date < earliest || !hasEnded(occurrence, now)) continue;
    const key = `${occurrence.caseId}|${occurrence.date}`;
    if (recorded.has(key) || hidden.has(key)) continue;
    // 開案日之前的時段不算
    if (item.case_open_date && occurrence.date < item.case_open_date) continue;
    pending.push({
      caseId: item.id,
      name: item.name,
      date: occurrence.date,
      time: occurrence.time,
      risk: riskOf(item)
    });
  }
  pending.sort((a, b) => b.date.localeCompare(a.date) || b.time.localeCompare(a.time));

  // 本週
  const perDay = Array.from({ length: 7 }, () => 0);
  for (const occurrence of thisWeek.occurrences) {
    const day = parseYmd(occurrence.date);
    if (!day) continue;
    perDay[dayIndex(day, first)] += 1;
  }

  const nextOccurrence = upcoming.find((occurrence) => occurrence.date > today);
  const nextCase = nextOccurrence ? byId.get(nextOccurrence.caseId) : undefined;

  return {
    date: today,
    slots,
    doneCount,
    pending,
    week: {
      perDay,
      todayIndex: dayIndex(now, first),
      total: thisWeek.occurrences.length + thisWeek.leaves,
      leaves: thisWeek.leaves,
      moved: thisWeek.occurrences.filter((occurrence) => occurrence.moved).length
    },
    next:
      nextOccurrence && nextCase
        ? {
            caseId: nextCase.id,
            name: nextCase.name,
            date: nextOccurrence.date,
            time: nextOccurrence.time
          }
        : null
  };
}

/**
 * 把紀錄內容整理成一段摘要：去掉只有標題、沒有內容的行（例如範本裡的「評估：」），其餘接成一段。
 */
export function excerpt(text: string | null | undefined): string {
  return (text ?? '')
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line && !/[：:]$/.test(line))
    .join(' ');
}

/**
 * 一位個案接下來最近的一場晤談（還沒結束的），看本週與之後四週；沒有則回傳 null。
 * appointments 只需要包含這段期間的資料。
 */
export function nextOccurrenceFor(
  item: Case,
  appointments: Appointment[],
  now: Date,
  sessionMinutes: number = DEFAULT_DURATION
): Occurrence | null {
  const first = startOfWeek(now);
  const own = appointments.filter((appointment) => appointment.case_id === item.id);
  for (let week = 0; week < WEEKS_AHEAD; week += 1) {
    const { occurrences } = planWeek([item], own, addDays(first, week * 7), sessionMinutes);
    const upcoming = occurrences.find((occurrence) => !hasEnded(occurrence, now));
    if (upcoming) return upcoming;
  }
  return null;
}
