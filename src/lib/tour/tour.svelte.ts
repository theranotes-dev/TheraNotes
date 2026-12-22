// 操作導覽（畫布 A56 至 A64）的開關，與「這台電腦看過了沒」。
import { authFlow } from '#lib/auth/authFlow.svelte.ts';
import { isClosingHeld } from '#lib/shell/closeGuard.ts';

/** 看過 2.0 的導覽（看完或略過都算） */
const SEEN = 'theranotes.tour2Seen';
/** 1.x 看完或略過導覽時留下的；有這個鍵就表示這台電腦用過 1.x */
const SEEN_1X = 'theranotes-tour-completed';

export const tour = $state({
  open: false,
  /** 先顯示歡迎視窗（登入後自動出現時）；使用者自己開啟時直接從第一步開始 */
  welcome: false,
  /** 由 1.x 升級而來，歡迎視窗換一種說法 */
  upgraded: false
});

function read(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

/** 從設定、關於、今日頁或 F1 視窗開啟導覽 */
export function startTour() {
  tour.welcome = false;
  tour.open = true;
}

/** 看完或略過，之後登入不再自動出現 */
export function endTour() {
  tour.open = false;
  try {
    localStorage.setItem(SEEN, '1');
  } catch (error) {
    console.error('無法記下已看過導覽:', error);
  }
}

/** 剛把 1.x 的資料庫升級完 */
export function noteUpgraded() {
  tour.upgraded = true;
}

/**
 * 登入後呼叫：還沒看過 2.0 的導覽時，顯示歡迎視窗。
 * 升級後移入舊附件、詢問是否清除原檔等視窗要先看完，所以等到畫面上沒有其他視窗才出現。
 * 回傳停止等待的函式。
 */
export function offerTour(): () => void {
  if (read(SEEN)) return () => {};
  if (read(SEEN_1X)) tour.upgraded = true;
  let clear = 0;
  const timer = setInterval(() => {
    // 連續兩次都沒有其他視窗才出現：前一個視窗關閉後，可能馬上接著下一個
    // 不接受關閉視窗，表示還在處理舊附件，之後可能要詢問
    const busy =
      authFlow.held > 0 || isClosingHeld() || document.querySelector('dialog[open]') !== null;
    clear = busy ? 0 : clear + 1;
    if (clear < 2) return;
    clearInterval(timer);
    if (tour.open || read(SEEN)) return;
    tour.welcome = true;
    tour.open = true;
  }, 400);
  return () => clearInterval(timer);
}
