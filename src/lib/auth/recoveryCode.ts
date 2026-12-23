// 保存還原碼的三個動作：複製、下載文字檔、列印（畫布 A25、A31）。

import { invoke } from '@tauri-apps/api/core';
import { save } from '@tauri-apps/plugin-dialog';
import { t } from '#lib/i18n/index.svelte.ts';

/** 新設定的密碼最短長度。只在設定密碼時檢查，1.x 較短的密碼仍可登入 */
export const MIN_PASSWORD_LENGTH = 8;

/** 後端回傳的錯誤代碼 */
export const WRONG_PASSWORD = 'WRONG_PASSWORD';
export const RECOVERY_CODE_INCORRECT = 'RECOVERY_CODE_INCORRECT';
export const DB_FILE_NOT_FOUND = 'DB_FILE_NOT_FOUND';
export const UPGRADE_CONFIRMATION_REQUIRED = 'UPGRADE_CONFIRMATION_REQUIRED';

export type RecoveryCodeInfo = {
  code: string;
  /** 資料庫檔案的完整路徑 */
  path: string;
  /** 發放日期（YYYY-MM-DD） */
  date: string;
  /** created：第一次發放；updated：換發（改密碼、重設、重新產生） */
  kind: 'created' | 'updated';
};

/** 今天的日期（本地時間，YYYY-MM-DD） */
export function today(): string {
  const now = new Date();
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}

/** 複製還原碼。剪貼簿會在回傳的秒數後自動清除（仍是還原碼時才清）。 */
export function copyRecoveryCode(code: string): Promise<number> {
  return invoke<number>('copy_recovery_code', { code });
}

/** 文字檔的內容：還原碼、對應的資料庫與日期，以及保存時要注意的兩句話。 */
export function recoveryFileContents(info: RecoveryCodeInfo): string {
  return [
    t('recoveryCode.file.title'),
    '',
    info.code,
    '',
    t('recoveryCode.file.database', { path: info.path }),
    t(info.kind === 'created' ? 'recoveryCode.file.created' : 'recoveryCode.file.updated', {
      date: info.date
    }),
    '',
    t('recoveryCode.save.help'),
    t('recoveryCode.warning'),
    ''
  ].join('\n');
}

function joinPath(dir: string, name: string): string {
  const separator = dir.includes('\\') ? '\\' : '/';
  return dir.endsWith(separator) ? dir + name : dir + separator + name;
}

/**
 * 把還原碼存成文字檔。預設位置由後端決定，會避開資料庫所在的資料夾。
 * 使用者在儲存對話框按取消時回傳 false。
 */
export async function downloadRecoveryCode(info: RecoveryCodeInfo): Promise<boolean> {
  const name = t('recoveryCode.file.name', { date: info.date });
  const dir = await invoke<string | null>('recovery_code_save_dir');
  let target = await save({
    defaultPath: dir ? joinPath(dir, name) : name,
    filters: [{ name: 'Text', extensions: ['txt'] }]
  });
  if (!target) return false;
  if (!/\.txt$/i.test(target)) target += '.txt';
  await invoke('save_recovery_code_file', { path: target, contents: recoveryFileContents(info) });
  return true;
}

/** 開啟系統的列印對話框；畫面的列印樣式只留下還原碼那一頁。 */
export function printRecoveryCode(): Promise<void> {
  return invoke('print_window');
}
