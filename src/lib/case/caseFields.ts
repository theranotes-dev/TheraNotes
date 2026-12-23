// 每位個案各自調整要顯示哪些欄位（畫布 A155、後端 case_fields.rs）。
// 設定的「表單欄位」是每位個案的預設；這裡只存與預設不同的選擇，沒有調整過的欄位跟著預設走。
import { invoke } from '@tauri-apps/api/core';

import {
  FIELD_GROUPS,
  isOn,
  withOption,
  type FieldOption,
  type Visibility
} from '#lib/settings/formFields.ts';
import type { Case } from '#lib/types.ts';
import { hasValue, type FieldName } from './caseView.ts';

/** 欄位選項的代號與是否顯示 */
export type FieldChoices = Record<string, boolean>;

/** 可以調整的選項（個案代號與姓名必填，不能關） */
const ADJUSTABLE = FIELD_GROUPS.flatMap((group) => group.options).filter(
  (option) => !option.required
);

/** 預設加上這位個案的調整 */
export function withChoices(defaults: Visibility, choices: FieldChoices): Visibility {
  return ADJUSTABLE.reduce(
    (settings, option) =>
      option.id in choices ? withOption(settings, option, choices[option.id]) : settings,
    defaults
  );
}

/** 與預設不同的選擇，也就是要存入的內容 */
export function choicesFrom(defaults: Visibility, current: Visibility): FieldChoices {
  return Object.fromEntries(
    ADJUSTABLE.filter((option) => isOn(option, defaults) !== isOn(option, current)).map(
      (option) => [option.id, isOn(option, current)]
    )
  );
}

/** 個案頁用的鍵沒有「show_」 */
export function toShown(settings: Visibility): Record<string, boolean> {
  return Object.fromEntries(
    Object.entries(settings).map(([key, value]) => [key.replace(/^show_/, ''), value])
  );
}

export async function loadFieldSettings(
  caseId: number
): Promise<{ defaults: Visibility; choices: FieldChoices }> {
  const [defaults, choices] = await Promise.all([
    invoke<Visibility>('get_field_visibility_settings'),
    invoke<FieldChoices>('list_case_field_choices', { caseId })
  ]);
  return { defaults, choices: choices ?? {} };
}

/** 這位個案要顯示哪些欄位。讀不到時回傳 null，全部顯示 */
export async function loadShownFields(caseId: number): Promise<Record<string, boolean> | null> {
  try {
    const { defaults, choices } = await loadFieldSettings(caseId);
    return toShown(withChoices(defaults, choices));
  } catch (error) {
    console.error('讀取欄位設定失敗:', error);
    return null;
  }
}

/** 這個選項有沒有已填寫的內容；隱藏時要讓使用者知道 */
export function isFilled(option: FieldOption, item: Case, files: number): boolean {
  switch (option.id) {
    case 'attachments':
      return files > 0;
    case 'is_flexible_time':
      return item.is_flexible_time === 1;
    case 'is_recorded':
      return item.is_recorded === 1;
    case 'leave_count':
      return (item.leave_count ?? 0) > 0;
    default:
      return hasValue(item, option.id as FieldName);
  }
}
