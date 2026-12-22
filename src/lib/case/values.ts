// 個案資料裡從選項挑選的欄位。
//
// 資料庫存的一律是中文（與 1.x 相同，換語言時不改資料），畫面與匯出檔依語言顯示對應的文字。
// 比較或篩選時用存的值，顯示時才經過 valueText()。
// 對照表 optionValues.json 與匯出檔（src-tauri/src/strings.rs）共用。

import { t, type MessageKey } from '#lib/i18n/index.svelte.ts';
import optionValues from './optionValues.json';

const VALUES: Record<string, Record<string, string>> = optionValues;

/** 選項欄位的值，依顯示順序；不是選項欄位時是空陣列 */
export function optionsOf(field: string): string[] {
  return Object.keys(VALUES[field] ?? {});
}

/** 欄位內容要顯示的文字。不是選項的內容（自由填寫，或舊資料的其他寫法）原樣顯示 */
export function valueText(field: string, value: string): string {
  const key = VALUES[field]?.[value];
  return key ? t(key as MessageKey) : value;
}
