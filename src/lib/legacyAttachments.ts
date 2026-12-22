import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { withoutClosing } from '#lib/shell/closeGuard.ts';

// 舊版（1.6.x）把附件以明文放在資料庫旁的 attachments/ 資料夾。
// 登入後把它們移進加密的資料庫，畫面見 shell/LegacyAttachmentMove.svelte。

export interface LegacyAttachmentReport {
  imported: number;
  missing: number;
  failed: number;
  /** 已移入、原檔仍在磁碟上的數量；已選擇保留時為 0 */
  originals: number;
  /** 是否要詢問清除原檔 */
  askToDelete: boolean;
  /** 有檔案沒有移入，且還沒有告訴過使用者 */
  reportUnmoved: boolean;
  /** 舊版附件資料夾的位置 */
  folder: string;
}

export interface LegacyAttachmentProgress {
  done: number;
  total: number;
}

let running: Promise<LegacyAttachmentReport | null> | null = null;

/**
 * 移入舊版附件，回傳結果。同一次執行只做一次，之後的呼叫回傳 null；失敗時也回傳 null，下次登入再試。
 * `onProgress` 在移入期間收到進度，結束時收到 null。
 */
export async function moveLegacyAttachments(
  onProgress: (progress: LegacyAttachmentProgress | null) => void
): Promise<LegacyAttachmentReport | null> {
  if (running) return null;
  const attempt = moveOnce(onProgress);
  running = attempt;
  try {
    return await attempt;
  } catch {
    // 不印出錯誤內容：可能含有檔名，而檔名可能含有個案姓名
    console.error('舊版附件移入失敗，下次登入時再試');
    running = null;
    return null;
  }
}

async function moveOnce(
  onProgress: (progress: LegacyAttachmentProgress | null) => void
): Promise<LegacyAttachmentReport> {
  const unlisten = await listen<LegacyAttachmentProgress>('legacy-attachments-progress', (event) =>
    onProgress(event.payload)
  );
  try {
    return await withoutClosing(() => invoke<LegacyAttachmentReport>('import_legacy_attachments'));
  } finally {
    unlisten();
    onProgress(null);
  }
}

/** 只供測試：讓下一次 moveLegacyAttachments 重新執行 */
export function resetLegacyAttachmentMoveForTests(): void {
  running = null;
}
