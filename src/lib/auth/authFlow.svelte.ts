import { untrack } from 'svelte';

// 哪些時候不能換掉目前的畫面。這時從檔案總管或 Finder 開啟另一個資料庫，要等做完才處理
// （見 shell/OpenedFile.svelte）。
export const authFlow = $state({
  /** 登入前的畫面做到一半：正在解鎖或升級、還原碼還沒保存、正在重設密碼 */
  occupied: true,
  /** 正顯示「找不到資料庫」 */
  missing: false,
  /** 畫面上有只顯示一次的內容，見 holdScreen() */
  held: 0
});

/**
 * 畫面上有只顯示這一次、使用者還沒看完的內容時呼叫（還原碼、還原後舊資料的位置），
 * 登入前後都適用。回傳的函式用來解除，可以直接當作 onMount 或 $effect 的清理函式。
 */
export function holdScreen(): () => void {
  untrack(() => authFlow.held++);
  return () => untrack(() => authFlow.held--);
}
