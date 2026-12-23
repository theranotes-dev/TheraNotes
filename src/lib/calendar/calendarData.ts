// 行事曆讀寫資料的指令（後端在 src-tauri/src/calendar.rs）。錯誤是代碼，由 errorText 換成介面文字。
import { invoke } from '@tauri-apps/api/core';

import { t } from '#lib/i18n/index.svelte.ts';
import type { AppointmentInput, CalendarEvent, EventException, RepeatRule } from './week.ts';

/** 行程標題最多幾個字（與後端相同） */
export const EVENT_TITLE_MAX = 60;

export type EventInput = {
  title: string;
  event_date: string;
  start_time: string;
  end_time: string;
  repeat_rule: RepeatRule;
  repeat_until: string | null;
  notes: string | null;
  /** 重複的行程中單獨調整過的幾次 */
  exceptions: EventException[];
};

/**
 * 把個案在 from 到 to（含）之間的調整整個換成 rows（空的就是還原），回傳換掉之前的資料，
 * 用來「復原」。
 */
export function replaceWeek(
  caseId: number,
  from: string,
  to: string,
  rows: AppointmentInput[]
): Promise<AppointmentInput[]> {
  return invoke<AppointmentInput[]>('replace_week_appointments', { caseId, from, to, rows });
}

export function listEvents(from: string, to: string): Promise<CalendarEvent[]> {
  return invoke<CalendarEvent[]>('list_events', { from, to });
}

export function addEvent(event: EventInput): Promise<CalendarEvent> {
  return invoke<CalendarEvent>('add_event', { event });
}

export function updateEvent(id: number, event: EventInput): Promise<CalendarEvent> {
  return invoke<CalendarEvent>('update_event', { id, event });
}

export function deleteEvent(id: number): Promise<CalendarEvent> {
  return invoke<CalendarEvent>('delete_event', { id });
}

/** 行程的錯誤代碼對應的欄位與文字；不認得的代碼回傳 null */
export function eventErrorText(
  error: unknown
): { field: 'title' | 'date' | 'time'; message: string } | null {
  switch (String(error)) {
    case 'EVENT_TITLE_EMPTY':
      return { field: 'title', message: t('event.error.title') };
    case 'EVENT_TITLE_TOO_LONG':
      return { field: 'title', message: t('event.error.titleTooLong', { max: EVENT_TITLE_MAX }) };
    case 'EVENT_DATE_INVALID':
      return { field: 'date', message: t('event.error.date') };
    case 'EVENT_TIME_INVALID':
      return { field: 'time', message: t('event.error.time') };
    default:
      return null;
  }
}
