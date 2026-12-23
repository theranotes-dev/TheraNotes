// 備份設定的型別與「上次備份」的算法，設定頁、備份對話框與今日頁共用。

import { invoke } from '@tauri-apps/api/core';

import { formatDateTime, formatTime, toDate } from '#lib/i18n/format.ts';
import { t } from '#lib/i18n/index.svelte.ts';

export const BACKUP_FREQUENCIES = ['on_startup', 'on_exit', 'daily', 'weekly'] as const;
export type BackupFrequency = (typeof BACKUP_FREQUENCIES)[number];

/** 與後端 backups.rs 的 MIN_KEEP_COUNT、MAX_KEEP_COUNT 相同 */
export const KEEP_COUNT_RANGE = { min: 1, max: 100 };

/** 自動備份開始或結束後送出的事件，今日頁據此更新 */
export const BACKUP_FINISHED = 'backup-finished';

export type BackupSettings = {
  enabled: boolean;
  /** 使用者選的資料夾，null 是預設的位置 */
  backup_dir: string | null;
  /** 預設的位置：這台電腦的隱藏資料夾 */
  default_folder: string;
  frequency: BackupFrequency;
  keep_count: number;
  last_backup_time: string | null;
  last_manual_backup_time: string | null;
  last_failure: { at: string; detail: string } | null;
  /** 這個資料庫啟用過自動備份，但在這台電腦還沒有決定要不要啟用（換了電腦，或重新安裝過） */
  enabled_elsewhere?: { frequency: BackupFrequency; keep_count: number } | null;
};

/** 可以在介面上改的項目 */
export type BackupChoices = Pick<
  BackupSettings,
  'enabled' | 'backup_dir' | 'frequency' | 'keep_count'
>;

export function saveBackupChoices(choices: BackupChoices): Promise<BackupSettings> {
  const { enabled, backup_dir, frequency, keep_count } = choices;
  return invoke('save_backup_settings', {
    settings: { enabled, backup_dir, frequency, keep_count }
  });
}

/** 到了該備份的時候就自動備份。失敗時後端會記下來，今日頁與設定頁會說明 */
export async function backUpWhenDue() {
  try {
    await invoke<boolean>('check_and_auto_backup');
  } catch (error) {
    console.error('自動備份失敗:', error);
  }
  window.dispatchEvent(new CustomEvent(BACKUP_FINISHED));
}

/** 後端找不到備份資料夾時回傳的錯誤代碼 */
export const FOLDER_MISSING = 'BACKUP_FOLDER_MISSING';

export type BackupSummary = {
  count: number;
  totalBytes: number;
  folderExists: boolean;
  /** 舊版放在資料庫旁邊的備份，程式不會更動 */
  earlier?: { folder: string; count: number } | null;
};

/** 最近一次備份的時間，自動與手動取較晚的；沒有備份過時是 null */
export function lastBackupAt(
  settings: Pick<BackupSettings, 'last_backup_time' | 'last_manual_backup_time'>
): Date | null {
  const times = [settings.last_backup_time, settings.last_manual_backup_time]
    .map((value) => (value ? toDate(value) : null))
    .filter((date) => date !== null);
  return times.length ? new Date(Math.max(...times.map((date) => date.getTime()))) : null;
}

/** 「今天 08:02」「昨天 18:40」，更早的寫出日期 */
export function backupWhen(date: Date, now = new Date()): string {
  const day = (value: Date) => new Date(value.getFullYear(), value.getMonth(), value.getDate());
  const days = Math.round((day(date).getTime() - day(now).getTime()) / 86_400_000);
  if (days === 0) return t('today.when.today', { time: formatTime(date) });
  if (days === -1) return t('today.when.yesterday', { time: formatTime(date) });
  return formatDateTime(date);
}
