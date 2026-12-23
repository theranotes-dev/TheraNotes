// 可以復原的操作：顯示附「復原」的訊息，並記住最後一個。訊息消失後，在個案頁仍可按 Ctrl Z 復原。
import { t } from '#lib/i18n/index.svelte.ts';
import { dismissToast, isLatestAction, showToast } from './toast.svelte.ts';

/** 回傳 false 表示沒有復原成功（已另外說明），或不需要說「已復原」 */
type Undo = () => unknown;

let last: { toast: number; caseId?: number; run: Undo } | null = null;

/** `caseId`：在哪一位個案的頁面做的。儲存較慢、完成時已換到另一位個案時，不由 Ctrl Z 復原 */
export function showUndoable(message: string, undo: Undo, caseId?: number) {
  const entry = {
    toast: 0,
    caseId,
    run: () => {
      if (last === entry) last = null;
      return undo();
    }
  };
  entry.toast = showToast(message, {
    action: { label: t('common.undo'), run: async () => void (await entry.run()) }
  });
  last = entry;
}

/** 在 `caseId` 的頁面復原最後一個操作（Ctrl Z） */
export async function undoLast(caseId: number) {
  // 之後又做了別的可復原操作時，不可復原使用者以為的另一個
  if (!last || !isLatestAction(last.toast)) return;
  if (last.caseId !== undefined && last.caseId !== caseId) return;
  dismissToast(last.toast);
  if ((await last.run()) !== false) showToast(t('calendar.undone'));
}

/** 換到別的畫面後，之前的操作不再由 Ctrl Z 復原 */
export function forgetUndo() {
  last = null;
}
