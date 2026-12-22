// 跟著資料庫走的設定：待補紀錄的範圍、每次晤談預設的長度、設定頁「一般」的項目與日期格式。
// 登入後讀取一次，之後各畫面直接讀 schedulePreferences；在設定頁修改後會立即反映。

import { invoke } from '@tauri-apps/api/core';

import { dateDisplay, type DateFormat } from '#lib/i18n/dateFormat.svelte.ts';

/** 每週起始日在資料庫裡的寫法 */
export type WeekStartName = 'monday' | 'sunday';
import { DEFAULT_DURATION, DEFAULT_PENDING_DAYS } from '#lib/today/schedule.ts';

export type SchedulePreferences = {
  /** 待補紀錄往回看幾天（0 表示只看今天） */
  pendingDays: number;
  /** 每次晤談預設的長度（分鐘） */
  sessionMinutes: number;
};

/** 可以設定的範圍，與後端 preferences.rs 相同 */
export const PENDING_DAYS_RANGE = { min: 0, max: 90 } as const;
export const SESSION_MINUTES_RANGE = { min: 10, max: 240 } as const;

export const schedulePreferences = $state<SchedulePreferences>({
  pendingDays: DEFAULT_PENDING_DAYS,
  sessionMinutes: DEFAULT_DURATION
});

/** 讀取設定；失敗時保留目前的值（預設值） */
export async function loadSchedulePreferences(): Promise<SchedulePreferences> {
  try {
    Object.assign(
      schedulePreferences,
      await invoke<SchedulePreferences>('get_schedule_preferences')
    );
  } catch (error) {
    console.error('讀取晤談設定失敗:', error);
  }
  return schedulePreferences;
}

/** 儲存設定。後端會把超出範圍的值收回範圍內，回傳的是實際存入的值 */
export async function saveSchedulePreferences(
  next: SchedulePreferences
): Promise<SchedulePreferences> {
  Object.assign(
    schedulePreferences,
    await invoke<SchedulePreferences>('save_schedule_preferences', next)
  );
  return schedulePreferences;
}

/** 開啟程式後先顯示的頁面：今日、個案，或上次離開時的畫面 */
export type StartPage = 'today' | 'cases' | 'last';

/** 設定頁「一般」的設定 */
export type GeneralPreferences = {
  startPage: StartPage;
  /** 今日頁的待補紀錄是否顯示「隱藏」按鈕 */
  showHideButton: boolean;
  /** 按下「隱藏」後幾小時再提醒 */
  hideHours: number;
  /** 按下「隱藏」後永久不再提醒 */
  hideForever: boolean;
};

/** 可以設定的範圍，與後端 preferences.rs 相同 */
export const HIDE_HOURS_RANGE = { min: 1, max: 168 } as const;

export const generalPreferences = $state<GeneralPreferences>({
  startPage: 'today',
  showHideButton: true,
  hideHours: 12,
  hideForever: false
});

/** 讀取設定；失敗時保留目前的值（預設值） */
export async function loadGeneralPreferences(): Promise<GeneralPreferences> {
  try {
    Object.assign(generalPreferences, await invoke<GeneralPreferences>('get_general_preferences'));
  } catch (error) {
    console.error('讀取一般設定失敗:', error);
  }
  return generalPreferences;
}

/** 修改其中幾項並儲存，回傳實際存入的值。失敗時畫面上的值不變，錯誤交給呼叫的地方處理 */
export async function saveGeneralPreferences(
  changes: Partial<GeneralPreferences>
): Promise<GeneralPreferences> {
  const preferences = { ...generalPreferences, ...changes };
  Object.assign(
    generalPreferences,
    await invoke<GeneralPreferences>('save_general_preferences', { preferences })
  );
  return generalPreferences;
}

/** 設定頁「外觀與語言」中跟著資料庫走的項目（介面縮放等跟著這台電腦，見 appearance/display.svelte.ts） */
export type FormatPreferences = {
  dateFormat: DateFormat;
  weekStart: WeekStartName;
};

function current(): FormatPreferences {
  return {
    dateFormat: dateDisplay.format,
    weekStart: dateDisplay.weekStart === 0 ? 'sunday' : 'monday'
  };
}

function apply(saved: FormatPreferences) {
  dateDisplay.format = saved.dateFormat;
  dateDisplay.weekStart = saved.weekStart === 'sunday' ? 0 : 1;
}

/** 讀取日期格式與每週起始日；失敗時保留目前的值 */
export async function loadFormatPreferences(): Promise<FormatPreferences> {
  try {
    apply(await invoke<FormatPreferences>('get_format_preferences'));
  } catch (error) {
    console.error('讀取日期格式失敗:', error);
  }
  return current();
}

/** 儲存日期格式與每週起始日。失敗時畫面上的值不變，錯誤交給呼叫的地方處理 */
export async function saveFormatPreferences(
  changes: Partial<FormatPreferences>
): Promise<FormatPreferences> {
  const preferences = { ...current(), ...changes };
  const saved = await invoke<FormatPreferences>('save_format_preferences', { preferences });
  apply(saved);
  return saved;
}
