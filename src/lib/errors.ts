// 把後端或系統回報的錯誤換成給使用者看的說明。
// 後端回傳代碼（例如 NOT_SIGNED_IN），其他的是 SQLite 或作業系統的英文訊息，不直接顯示。
// 原本的訊息由呼叫的地方寫到主控台，方便查問題。

import { t, type MessageKey } from '#lib/i18n/index.svelte.ts';

const CODES: Record<string, MessageKey> = {
  NOT_SIGNED_IN: 'error.notSignedIn',
  CASE_NOT_FOUND: 'error.caseNotFound',
  RECORD_NOT_FOUND: 'error.recordNotFound',
  APPOINTMENT_NOT_FOUND: 'error.appointmentNotFound',
  TEMPLATE_NOT_FOUND: 'templates.error.notFound',
  TEMPLATE_NAME_EMPTY: 'templates.error.nameEmpty',
  TEMPLATE_NAME_TOO_LONG: 'templates.error.nameTooLong',
  TEMPLATE_NAME_TAKEN: 'templates.error.nameTaken',
  FOLDER_UNUSABLE: 'error.folderUnusable',
  FOLDER_HAS_DATABASE: 'error.folderHasDatabase',
  DATABASE_COPY_FAILED: 'error.databaseCopyFailed',
  DATABASE_COPY_MISMATCH: 'error.databaseCopyMismatch',
  DATABASE_PENDING_WRITES: 'error.databasePendingWrites',
  DATABASE_EMPTY: 'error.databaseEmpty',
  DATABASE_ALREADY_EXISTS: 'error.databaseAlreadyExists',
  DATABASE_VERSION_UNKNOWN: 'error.databaseVersionUnknown',
  DB_FILE_NOT_FOUND: 'openFile.refused.NOT_FOUND',
  UNFINISHED_UPGRADE: 'openFile.refused.UNFINISHED_UPGRADE',
  NOT_A_DATABASE_FILE: 'error.notADatabaseFile',
  EXPORT_EXTENSION: 'error.exportExtension',
  RECOVERY_CODE_EXTENSION: 'error.recoveryCodeExtension',
  PASSWORD_TOO_SHORT: 'password.rule.min',
  BACKUP_FOLDER_MISSING: 'settings.backup.folder.missing',
  BACKUP_DISK_FULL: 'settings.backup.diskFull'
};

/** SQLite 與作業系統的訊息中，知道該怎麼處理的幾種。28 與 112 是 Unix 與 Windows 的磁碟已滿 */
const PATTERNS: [RegExp, MessageKey][] = [
  [/disk is full|\(os error (28|112)\)/i, 'files.error.diskFull'],
  [/file is not a database|disk image is malformed/i, 'error.databaseDamaged'],
  [/query returned no rows/i, 'error.notFound'],
  [/readonly database|disk I\/O error|unable to open database/i, 'error.databaseAccess'],
  [/\(os error \d+\)/, 'files.error.access']
];

/** 供查問題用的詳細資訊：認得的代碼換成說明，其他的照原樣 */
export function errorDetail(detail: string): string {
  const key = CODES[detail];
  return key ? t(key) : detail;
}

/** 失敗的原因與下一步。不認得的訊息一律換成通用的說明 */
export function errorText(error: unknown): string {
  const text = String(error);
  const key = CODES[text] ?? PATTERNS.find(([pattern]) => pattern.test(text))?.[1];
  return t(key ?? 'error.unexpected');
}
