// 操作訊息（畫布 A44）：操作完成後在右下角出現，數秒後自動消失，或點擊畫面其他地方時消失。
// 可以反悔的操作附「復原」按鈕。
// 失敗不要用 showToast()：頁面或對話框裡有位置時用留在畫面上的 <Alert tone="danger">，
// 沒有固定位置的（例如側欄、在背景加入附件）用 showProblem()，同樣留到使用者關閉為止。
// 畫面由 <Toaster />（放在 AppShell）負責顯示，任何地方都可以呼叫。

export type ToastAction = {
  label: string;
  run: () => void | Promise<void>;
};

export type Toast = {
  id: number;
  message: string;
  action?: ToastAction;
};

/** 自動消失前停留的時間（毫秒）。附按鈕的訊息多留一點時間讓人反應。 */
export const TOAST_DURATION = 4000;
export const TOAST_DURATION_WITH_ACTION = 8000;

let nextId = 1;
const timers = new Map<number, ReturnType<typeof setTimeout>>();

export const toasts = $state<Toast[]>([]);

let latestAction = 0;
/** 這則附按鈕的訊息之後，沒有再出現別的附按鈕的訊息（也就是之後沒有做別的可復原的操作） */
export function isLatestAction(id: number): boolean {
  return id === latestAction;
}

export function showToast(
  message: string,
  options: { action?: ToastAction; duration?: number } = {}
): number {
  // 「復原」是寫回操作之前的狀態，之後又做了別的操作就不能再用舊的復原，只留最新的一個
  if (options.action) {
    for (const toast of toasts.filter((shown) => shown.action)) dismissToast(toast.id);
  }
  const id = nextId++;
  if (options.action) latestAction = id;
  toasts.push({ id, message, action: options.action });
  const duration =
    options.duration ?? (options.action ? TOAST_DURATION_WITH_ACTION : TOAST_DURATION);
  timers.set(
    id,
    setTimeout(() => dismissToast(id), duration)
  );
  return id;
}

export function dismissToast(id: number) {
  clearTimeout(timers.get(id));
  timers.delete(id);
  const index = toasts.findIndex((toast) => toast.id === id);
  if (index !== -1) toasts.splice(index, 1);
}

/** 失敗訊息：標題說結果，內文說下一步。key 用來辨認同一種失敗，不隨語言改變 */
export type Problem = { id: number; key: string; title: string; body?: string };

export const problems = $state<Problem[]>([]);

/**
 * 顯示失敗訊息，留到使用者關閉。同一種只留最新的一則。
 * 之後要由程式收起的，傳入 key（用標題的字串鍵），切換語言後才找得到。
 */
export function showProblem(title: string, body?: string, key: string = title) {
  dismissProblem(key);
  problems.push({ id: nextId++, key, title, body });
}

/** 收起同一種失敗訊息：使用者按關閉，或再做一次同樣的操作時 */
export function dismissProblem(key: string) {
  const index = problems.findIndex((problem) => problem.key === key);
  if (index !== -1) problems.splice(index, 1);
}

export function dismissAllToasts() {
  for (const toast of [...toasts]) dismissToast(toast.id);
}

/** 按下訊息上的按鈕（例如「復原」）：先收起訊息再執行，避免重複按 */
export async function runToastAction(toast: Toast) {
  dismissToast(toast.id);
  await toast.action?.run();
}
