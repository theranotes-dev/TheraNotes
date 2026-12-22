// 備份設定的型別與「上次備份」的算法，設定頁、備份對話框與今日頁共用。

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
  backup_dir: string | null;
  frequency: BackupFrequency;
  keep_count: number;
  last_backup_time: string | null;
  last_manual_backup_time: string | null;
  last_failure: { at: string; detail: string } | null;
};

/** 後端找不到備份資料夾時回傳的錯誤代碼 */
export const FOLDER_MISSING = 'BACKUP_FOLDER_MISSING';
/** 後端在磁碟空間不足時回傳的錯誤代碼 */
const DISK_FULL = 'BACKUP_DISK_FULL';

/** 備份或匯出失敗的原因；不認得的代碼照原樣顯示系統的訊息 */
export function backupErrorText(detail: string): string {
  if (detail === FOLDER_MISSING) return t('settings.backup.folder.missing');
  if (detail === DISK_FULL) return t('settings.backup.diskFull');
  return detail;
}

export type BackupSummary = { count: number; totalBytes: number; folderExists: boolean };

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

/** 備份實際放在所選資料夾底下的 backups 子資料夾 */
export function backupsFolder(folder: string): string {
  const separator = folder.includes('\\') && !folder.includes('/') ? '\\' : '/';
  return `${folder.replace(/[\\/]+$/, '')}${separator}backups`;
}
