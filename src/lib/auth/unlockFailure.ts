// 解鎖資料庫失敗時後端回傳的內容，畫面上的文字由前端依代碼與語言顯示。

export const UPGRADE_DISK_FULL = 'UPGRADE_DISK_FULL';
export const UPGRADE_FAILED = 'UPGRADE_FAILED';
export const DB_NEWER_THAN_APP = 'DB_NEWER_THAN_APP';
export const DATABASE_EMPTY = 'DATABASE_EMPTY';

export type UnlockFailure = {
  code: string;
  /** 升級沒有完成時，升級前的資料保留在哪裡 */
  kept: string | null;
  /** 系統回報的原因 */
  detail: string | null;
};

/** 不是後端回傳的格式（例如指令本身無法執行）時，把原本的訊息放在 detail */
export function toUnlockFailure(error: unknown): UnlockFailure {
  if (typeof error === 'object' && error !== null && 'code' in error) {
    const { code, kept, detail } = error as Partial<UnlockFailure>;
    return { code: String(code), kept: kept ?? null, detail: detail ?? null };
  }
  return { code: 'UNLOCK_FAILED', kept: null, detail: String(error) };
}

/** 升級沒有完成，資料庫維持升級前的樣子 */
export function isUpgradeFailure({ code }: UnlockFailure): boolean {
  return code === UPGRADE_FAILED || code === UPGRADE_DISK_FULL;
}
