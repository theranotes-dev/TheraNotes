// 日期的寫法（設定頁「外觀與語言」的「日期格式」）。設定存在資料庫，登入後由
// preferences.svelte.ts 讀進來；格式化與解析在 format.ts 的 formatYmd、parseDateText。

/** iso：2026-12-19；slash：2026/12/19；roc：民國年 115/12/19 */
export type DateFormat = 'iso' | 'slash' | 'roc';

export const DATE_FORMATS: readonly DateFormat[] = ['iso', 'slash', 'roc'];

/** 目前的日期格式。預設與 1.x 相同（2026-12-19） */
export const dateDisplay = $state<{ format: DateFormat }>({ format: 'iso' });
