// 日期欄位（DateField）月曆的計算，純函式。

import type { WeekStart } from '#lib/i18n/dateFormat.svelte.ts';
import { parseDateText } from '#lib/i18n/format.ts';

export type { WeekStart };

/** 本地時間的 YYYY-MM-DD */
export function ymd(date: Date): string {
  const m = String(date.getMonth() + 1).padStart(2, '0');
  const d = String(date.getDate()).padStart(2, '0');
  return `${date.getFullYear()}-${m}-${d}`;
}

/** 月曆上要畫的 42 天（6 週），從該月 1 日所在那一週的第一天開始 */
export function monthGrid(year: number, month: number, weekStart: WeekStart = 1): Date[] {
  const first = new Date(year, month, 1);
  const offset = (first.getDay() - weekStart + 7) % 7;
  return Array.from({ length: 42 }, (_, index) => new Date(year, month, 1 - offset + index));
}

/** 往前或往後幾個月；month 是 0 到 11 */
export function shiftMonth(
  year: number,
  month: number,
  delta: number
): { year: number; month: number } {
  const date = new Date(year, month + delta, 1);
  return { year: date.getFullYear(), month: date.getMonth() };
}

/** 一週七天的星期（getDay() 的值），從 weekStart 開始排 */
export function weekdayOrder(weekStart: WeekStart = 1): number[] {
  return Array.from({ length: 7 }, (_, index) => (weekStart + index) % 7);
}

/** 用方向鍵等移動焦點後的日期 */
export function moveDay(date: Date, key: string, weekStart: WeekStart = 1): Date | null {
  const y = date.getFullYear();
  const m = date.getMonth();
  const d = date.getDate();
  switch (key) {
    case 'ArrowLeft':
      return new Date(y, m, d - 1);
    case 'ArrowRight':
      return new Date(y, m, d + 1);
    case 'ArrowUp':
      return new Date(y, m, d - 7);
    case 'ArrowDown':
      return new Date(y, m, d + 7);
    case 'Home':
      return new Date(y, m, d - ((date.getDay() - weekStart + 7) % 7));
    case 'End':
      return new Date(y, m, d + 6 - ((date.getDay() - weekStart + 7) % 7));
    case 'PageUp':
    case 'PageDown': {
      const target = shiftMonth(y, m, key === 'PageUp' ? -1 : 1);
      const last = new Date(target.year, target.month + 1, 0).getDate();
      return new Date(target.year, target.month, Math.min(d, last));
    }
    default:
      return null;
  }
}

/**
 * 表單儲存前檢查：找出 root 裡第一個打了無法辨識日期的 DateField。
 * 找到時讓欄位顯示錯誤說明（觸發 change）並回傳它，表單可以把焦點移過去並停止儲存。
 */
export function firstInvalidDate(root: ParentNode | null | undefined): HTMLInputElement | null {
  for (const input of root?.querySelectorAll<HTMLInputElement>('input[data-date-field]') ?? []) {
    const text = input.value.trim();
    if (text && !parseDateText(text)) {
      input.dispatchEvent(new Event('change', { bubbles: true }));
      return input;
    }
  }
  return null;
}
