import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { ask } from '@tauri-apps/plugin-dialog';

// 舊版（1.6.x）把附件以明文放在資料庫旁的 attachments/ 資料夾。
// 登入後把它們移進加密的資料庫，完成後詢問是否刪除原檔。

export interface LegacyAttachmentReport {
  imported: number;
  missing: number;
  failed: number;
  /** 已移入、原檔仍在磁碟上的數量 */
  originals: number;
  /** 是否要詢問刪除原檔 */
  askToDelete: boolean;
}

export interface LegacyAttachmentProgress {
  done: number;
  total: number;
}

let running: Promise<void> | null = null;

/**
 * 移入舊版附件。同一次執行只做一次；失敗時下次登入再試。
 * `onProgress` 在移入期間收到進度，結束時收到 null。
 */
export function moveLegacyAttachments(
  onProgress: (progress: LegacyAttachmentProgress | null) => void
): Promise<void> {
  if (!running) {
    const attempt = moveOnce(onProgress).catch(() => {
      // 不印出錯誤內容：可能含有檔名，而檔名可能含有個案姓名
      console.error('舊版附件移入失敗，下次登入時再試');
      if (running === attempt) running = null;
    });
    running = attempt;
  }
  return running;
}

async function moveOnce(
  onProgress: (progress: LegacyAttachmentProgress | null) => void
): Promise<void> {
  const unlisten = await listen<LegacyAttachmentProgress>('legacy-attachments-progress', (event) =>
    onProgress(event.payload)
  );
  let report: LegacyAttachmentReport;
  try {
    report = await invoke<LegacyAttachmentReport>('import_legacy_attachments');
  } finally {
    unlisten();
    onProgress(null);
  }

  if (!report.askToDelete) return;

  const remove = await ask(
    `附件已移入加密的資料庫。原本存放於資料庫資料夾、未加密的附件檔案共 ${report.originals} 個，是否刪除？`,
    { title: '附件移入完成', kind: 'info', okLabel: '刪除原檔', cancelLabel: '保留' }
  );
  if (remove) {
    await invoke('delete_legacy_attachment_originals');
  } else {
    await invoke('keep_legacy_attachment_originals');
  }
}

/** 只供測試：讓下一次 moveLegacyAttachments 重新執行 */
export function resetLegacyAttachmentMoveForTests(): void {
  running = null;
}
