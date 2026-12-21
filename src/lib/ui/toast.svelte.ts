// 操作訊息（畫布 A44）：操作完成後在右下角出現，數秒後自動消失，或點擊畫面其他地方時消失。
// 可以反悔的操作附「復原」按鈕。失敗不要用這個，改用留在畫面上的 <Alert tone="danger">。
// 畫面由 <Toaster />（放在 AppShell）負責顯示，任何地方都可以呼叫 showToast()。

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

export function showToast(
  message: string,
  options: { action?: ToastAction; duration?: number } = {}
): number {
  const id = nextId++;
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

export function dismissAllToasts() {
  for (const toast of [...toasts]) dismissToast(toast.id);
}

/** 按下訊息上的按鈕（例如「復原」）：先收起訊息再執行，避免重複按 */
export async function runToastAction(toast: Toast) {
  dismissToast(toast.id);
  await toast.action?.run();
}
