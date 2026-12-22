// 日期的寫法與每週起始日（設定頁「外觀與語言」）。設定存在資料庫，登入後由
// preferences.svelte.ts 讀進來；格式化與解析在 format.ts 的 formatYmd、parseDateText，
// 週的計算在 today/schedule.ts 的 startOfWeek。

/** iso：2026-12-19；slash：2026/12/19；roc：民國年 115/12/19 */
export type DateFormat = 'iso' | 'slash' | 'roc';

export const DATE_FORMATS: readonly DateFormat[] = ['iso', 'slash', 'roc'];

/** 一週從哪天開始：1 是週一，0 是週日（與 Date.getDay() 相同） */
export type WeekStart = 0 | 1;

/** 目前的日期格式與每週起始日。預設與 1.x 相同（2026-12-19，週一開始） */
export const dateDisplay = $state<{ format: DateFormat; weekStart: WeekStart }>({
  format: 'iso',
  weekStart: 1
});
