// 日期、時間、數字與檔案大小的格式，一律依目前語言。
// 畫面上不要直接呼叫 toLocaleString 或自己拼日期，改用這裡的函式。

import { dateDisplay, type DateFormat } from './dateFormat.svelte.ts';
import { getLocale, t, type MessageKey } from './index.svelte.ts';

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

/** 民國紀元元年是西元 1912 年 */
const ROC_OFFSET = 1911;

function pad(value: number): string {
  return String(value).padStart(2, '0');
}

/**
 * 年月日都寫出來的日期，依設定頁的日期格式：2026-12-19、2026/12/19 或 115/12/19（民國年）。
 * 民國元年以前的日期一律寫西元年。無法解析的字串原樣回傳（舊資料可能不是標準寫法），
 * 其他無法解析的值回傳空白。
 */
export function formatYmd(value: DateInput, style: DateFormat = dateDisplay.format): string {
  const date = toDate(value);
  if (!date) return typeof value === 'string' ? value : '';
  const year = date.getFullYear();
  const month = pad(date.getMonth() + 1);
  const day = pad(date.getDate());
  if (style === 'iso') return `${year}-${month}-${day}`;
  if (style === 'roc' && year > ROC_OFFSET) return `${year - ROC_OFFSET}/${month}/${day}`;
  return `${year}/${month}/${day}`;
}

/** 可以辨識的年份範圍（西元） */
const YEAR_RANGE = { min: 1900, max: 2199 };

/**
 * 把使用者打的日期換成 YYYY-MM-DD；無法辨識或日期不存在時回傳 null。
 * 年月日之間可以用 - / . 空白或「年」「月」分隔，也可以連著打（20261219、1151219）；
 * 前面的「民國」可有可無。三位數以內的年份當作民國年、四位數當作西元年，與目前選的格式無關。
 */
export function parseDateText(text: string): string | null {
  const value = text.trim().replace(/^民國\s*/, '');
  const match =
    /^(\d{1,4})\s*[-/.年\s]\s*(\d{1,2})\s*[-/.月\s]\s*(\d{1,2})\s*日?$/.exec(value) ??
    /^(\d{2,4})(\d{2})(\d{2})$/.exec(value);
  if (!match) return null;
  const year = Number(match[1]) + (match[1].length <= 3 ? ROC_OFFSET : 0);
  const month = Number(match[2]);
  const day = Number(match[3]);
  if (year < YEAR_RANGE.min || year > YEAR_RANGE.max) return null;
  const date = new Date(year, month - 1, day);
  if (date.getMonth() !== month - 1 || date.getDate() !== day) return null;
  return `${year}-${pad(month)}-${pad(day)}`;
}

/** 日期欄位沒填時的提示，例如「年/月/日」 */
export function datePattern(style: DateFormat = dateDisplay.format): string {
  return t(`dateField.pattern.${style}` as MessageKey);
}

/** 日期加時間：2026-12-21 14:05（日期依設定頁的日期格式） */
export function formatDateTime(value: DateInput): string {
  const date = toDate(value);
  return date ? `${formatYmd(date)} ${formatTime(date)}` : '';
}

/** 星期幾。short：週一／Mon；long：星期一／Monday；narrow：一／M */
export function formatWeekday(
  value: DateInput,
  style: 'short' | 'long' | 'narrow' = 'short'
): string {
  return format(value, { weekday: style });
}

/** 位置窄的星期幾：中文寫一個字（一、二），英文寫三個字母，單一字母分不出週二與週四 */
export function formatWeekdayBrief(value: DateInput): string {
  return formatWeekday(value, getLocale() === 'zh-TW' ? 'narrow' : 'short');
}

/** 字串裡的月份：中文寫數字，由字串接上「月」；其他語言寫月名（short：Dec；long：December） */
export function formatMonth(value: DateInput, style: 'short' | 'long' = 'short'): string {
  const date = toDate(value);
  if (!date) return '';
  return getLocale() === 'zh-TW' ? String(date.getMonth() + 1) : format(date, { month: style });
}

/** 並列的項目：中文用頓號，英文用逗號 */
export function formatList(items: readonly string[]): string {
  return items.join(t('common.listSeparator'));
}

/** 頁面標題旁的日期，例如「12 月 19 日」加全形空白再加「週六」 */
export function formatDayHeading(value: DateInput): string {
  const date = toDate(value);
  if (!date) return '';
  return t('format.dayHeading', {
    month: formatMonth(date),
    day: date.getDate(),
    weekday: formatWeekday(date)
  });
}

/** 數字，依語言加上千分位 */
export function formatNumber(value: number, options?: Intl.NumberFormatOptions): string {
  return new Intl.NumberFormat(getLocale(), options).format(value);
}

/** 檔案大小：1 MB 以下用 KB（至少 1 KB），1 GB 以下用 MB（最多一位小數），以上用 GB（兩位小數） */
export function formatBytes(bytes: number): string {
  const KB = 1024;
  const MB = KB * 1024;
  const GB = MB * 1024;
  if (bytes < MB) {
    return t('format.bytes.kb', { value: formatNumber(Math.max(1, Math.round(bytes / KB))) });
  }
  if (bytes < GB) {
    return t('format.bytes.mb', {
      value: formatNumber(bytes / MB, { maximumFractionDigits: 1 })
    });
  }
  return t('format.bytes.gb', {
    value: formatNumber(bytes / GB, { minimumFractionDigits: 2, maximumFractionDigits: 2 })
  });
}
