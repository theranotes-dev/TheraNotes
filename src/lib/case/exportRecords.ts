// 匯出諮商紀錄（畫布 A27、A45）的選擇規則與檔名。這裡只有純函式，畫面在 ExportDialog.svelte，
// 檔案內容由後端 src-tauri/src/export.rs 產生。
import { formatYmd } from '#lib/i18n/format.ts';
import { t, type MessageKey } from '#lib/i18n/index.svelte.ts';
import type { Case, Session } from '#lib/types.ts';
import { newestFirst } from './caseView.ts';

export type ExportFormat = 'docx' | 'pdf' | 'txt';
export const EXPORT_FORMATS: readonly ExportFormat[] = ['docx', 'pdf', 'txt'];

/** 「最近 3 次」的次數 */
export const RECENT_COUNT = 3;

export const titleOf = (session: Pick<Session, 'title'>): string =>
  session.title?.trim() || t('case.records.untitled');

/** 最近幾次晤談的編號 */
export function recentIds(sessions: Session[], count = RECENT_COUNT): number[] {
  return newestFirst(sessions)
    .slice(0, count)
    .map((session) => session.id);
}

/** 起日與迄日之間（含當天）的紀錄編號；沒填的一邊不限制 */
export function idsBetween(sessions: Session[], from: string, to: string): number[] {
  return sessions
    .filter(
      (session) => (!from || session.session_date >= from) && (!to || session.session_date <= to)
    )
    .map((session) => session.id);
}

/** 這些紀錄最早與最晚的日期；沒有紀錄時是空字串 */
export function dateRange(sessions: Session[]): { from: string; to: string } {
  const dates = sessions.map((session) => session.session_date).sort();
  return { from: dates[0] ?? '', to: dates.at(-1) ?? '' };
}

export function sameIds(selected: ReadonlySet<number>, ids: number[]): boolean {
  return selected.size === ids.length && ids.every((id) => selected.has(id));
}

/** 檔名裡的每一段最多幾個字：很長的標題會讓檔名超過作業系統的上限 */
const MAX_PART = 30;

function filePart(text: string): string {
  return (
    Array.from(text)
      // 各系統的檔名都不接受的字元
      .map((char) => (/[<>:"/\\|?*]/.test(char) || char < ' ' ? '_' : char))
      .slice(0, MAX_PART)
      .join('')
      .trim()
  );
}

/**
 * 預設的檔名：代號_姓名_最早的標題-最晚的標題_今天的日期。
 * 檔名的日期一律是 2026-12-19 的寫法：可以依名稱排序，也不含斜線。
 */
export function exportFileName(
  item: Pick<Case, 'client_id' | 'name'>,
  sessions: Session[],
  format: ExportFormat,
  today: Date = new Date()
): string {
  const ordered = newestFirst(sessions).reverse().map(titleOf).map(filePart);
  const first = ordered[0];
  const last = ordered.at(-1);
  const titles = ordered.length > 1 ? `${first}-${last}` : first;
  const parts = [filePart(item.client_id), filePart(item.name), titles, formatYmd(today, 'iso')];
  return `${parts.filter(Boolean).join('_')}.${format}`;
}

/** 在儲存視窗改了副檔名時，照檔名的格式匯出，檔案才打得開；其他情況用選擇的格式 */
export function formatOf(path: string, chosen: ExportFormat): ExportFormat {
  const extension = /\.([^./\\]+)$/.exec(path)?.[1].toLowerCase();
  return EXPORT_FORMATS.find((format) => format === extension) ?? chosen;
}

const ERROR_KEYS: Record<string, MessageKey> = {
  EXPORT_ACCESS: 'files.error.access',
  EXPORT_DISK_FULL: 'files.error.diskFull',
  EXPORT_FOLDER: 'export.error.folder'
};

/** 匯出失敗的原因與下一步 */
export function exportErrorText(error: unknown): string {
  return t(ERROR_KEYS[String(error)] ?? 'export.error.other');
}
