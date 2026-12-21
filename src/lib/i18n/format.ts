// 日期、時間、數字與檔案大小的格式，一律依目前語言。
// 畫面上不要直接呼叫 toLocaleString 或自己拼日期，改用這裡的函式。

import { getLocale, t } from './index.svelte.ts';

/** 可傳入的日期：Date、ISO 字串（含時間），或資料庫裡的 `YYYY-MM-DD` */
export type DateInput = Date | string | number;

const DATE_ONLY = /^(\d{4})-(\d{2})-(\d{2})$/;

/**
 * 轉成 Date。`YYYY-MM-DD` 視為本地時間的那一天（`new Date('2026-12-21')` 會被當成 UTC，
 * 在台灣以外的時區可能差一天）。無法解析時回傳 null。
 */
export function toDate(value: DateInput): Date | null {
  if (value instanceof Date) {
    return Number.isNaN(value.getTime()) ? null : value;
  }
  if (typeof value === 'string') {
    const match = DATE_ONLY.exec(value.trim());
    if (match) {
      const [, y, m, d] = match.map(Number);
      const date = new Date(y, m - 1, d);
      // 排除 2026-02-30 之類會被自動進位的日期
      return date.getFullYear() === y && date.getMonth() === m - 1 && date.getDate() === d
        ? date
        : null;
    }
  }
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? null : date;
}

function format(value: DateInput, options: Intl.DateTimeFormatOptions): string {
  const date = toDate(value);
  return date ? new Intl.DateTimeFormat(getLocale(), options).format(date) : '';
}

/** 日期。short：2026/12/21；medium：2026年12月21日；long：2026年12月21日 星期一 */
export function formatDate(
  value: DateInput,
  style: 'short' | 'medium' | 'long' = 'medium'
): string {
  if (style === 'long') {
    return format(value, { dateStyle: 'full' });
  }
  return format(value, { dateStyle: style });
}

/** 時間，24 小時制（與現有的固定時段一致）：14:05 */
export function formatTime(value: DateInput): string {
  return format(value, { hour: '2-digit', minute: '2-digit', hourCycle: 'h23' });
}

/** 日期加時間：2026/12/21 14:05 */
export function formatDateTime(value: DateInput): string {
  return format(value, {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    hourCycle: 'h23'
  });
}

/** 星期幾。short：週一／Mon；long：星期一／Monday；narrow：一／M */
export function formatWeekday(
  value: DateInput,
  style: 'short' | 'long' | 'narrow' = 'short'
): string {
  return format(value, { weekday: style });
}

/** 頁面標題旁的日期，例如「12 月 19 日」加全形空白再加「週六」 */
export function formatDayHeading(value: DateInput): string {
  const date = toDate(value);
  if (!date) return '';
  return t('format.dayHeading', {
    month: date.getMonth() + 1,
    day: date.getDate(),
    weekday: formatWeekday(date)
  });
}

/** 數字，依語言加上千分位 */
export function formatNumber(value: number, options?: Intl.NumberFormatOptions): string {
  return new Intl.NumberFormat(getLocale(), options).format(value);
}

/** 檔案大小：1 MB 以下用 KB（至少 1 KB），1 GB 以下用 MB（一位小數），以上用 GB（兩位小數） */
export function formatBytes(bytes: number): string {
  const KB = 1024;
  const MB = KB * 1024;
  const GB = MB * 1024;
  if (bytes < MB) {
    return t('format.bytes.kb', { value: formatNumber(Math.max(1, Math.round(bytes / KB))) });
  }
  if (bytes < GB) {
    return t('format.bytes.mb', {
      value: formatNumber(bytes / MB, { minimumFractionDigits: 1, maximumFractionDigits: 1 })
    });
  }
  return t('format.bytes.gb', {
    value: formatNumber(bytes / GB, { minimumFractionDigits: 2, maximumFractionDigits: 2 })
  });
}
