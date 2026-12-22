import { forgetRoute } from '#lib/settings/startPage.ts';

/**
 * 改用另一個資料庫後重新載入畫面，從登入頁開始。
 * 網址與「上次離開的畫面」裡的個案編號屬於原本的資料庫，不可帶到新的資料庫。
 */
export function startOver() {
  forgetRoute();
  window.history.replaceState(window.history.state, '', '#/');
  window.location.reload();
}
