import { tick } from 'svelte';

/**
 * 調整順序這類操作會移動元素，移動的元素會失去焦點。
 * 做完後把焦點放回原本的元素，才能用鍵盤接著操作。
 */
export async function keepFocus<T>(run: () => Promise<T>): Promise<T> {
  const focused = document.activeElement;
  const result = await run();
  await tick();
  if (focused instanceof HTMLElement && focused.isConnected) {
    if (document.activeElement === document.body) focused.focus({ preventScroll: true });
  }
  return result;
}
