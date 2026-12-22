// 開啟程式（登入）後先顯示哪一頁：今日、個案，或上次離開時的畫面。
// 上次離開的畫面只記在這台電腦（localStorage），撰寫中的表單不會直接重開，改回到該位個案的頁面。
import type { StartPage } from '#lib/preferences.svelte.ts';
import { SETTINGS_SECTIONS, type SettingsSection } from '#lib/settingsSections.ts';

export const LAST_ROUTE_KEY = 'theranotes.lastRoute';

/** 可以直接開啟的畫面 */
export type StartRoute =
  | { kind: 'today' }
  | { kind: 'cases' }
  | { kind: 'case'; id: number }
  | { kind: 'calendar' }
  | { kind: 'settings'; section: SettingsSection };

/**
 * 把網址 # 後面那段（例如 `#/cases/12/records/new`）轉成可以直接開啟的畫面。
 * 新增、編輯個案與撰寫紀錄改成個案清單或該位個案的頁面；不認得的網址回傳 null。
 */
export function routeFromHash(hash: string): StartRoute | null {
  const path = hash.replace(/^#/, '').replace(/[?].*$/, '') || '/';
  const parts = path.split('/').filter(Boolean);
  if (parts.length === 0) return { kind: 'today' };
  const [first, second] = parts;
  if (first === 'cases') {
    if (second === undefined || second === 'new') return { kind: 'cases' };
    return /^[1-9]\d*$/.test(second) ? { kind: 'case', id: Number(second) } : null;
  }
  if (first === 'calendar' && parts.length === 1) return { kind: 'calendar' };
  if (first === 'settings' && parts.length <= 2) {
    const section = (second ?? 'general') as SettingsSection;
    return SETTINGS_SECTIONS.includes(section) ? { kind: 'settings', section } : null;
  }
  return null;
}

/** 依設定決定登入後要開的畫面；上次的畫面沒有記錄或看不懂時開今日 */
export function startRoute(startPage: StartPage, lastHash: string | null): StartRoute {
  if (startPage === 'cases') return { kind: 'cases' };
  if (startPage === 'last' && lastHash) return routeFromHash(lastHash) ?? { kind: 'today' };
  return { kind: 'today' };
}

export function readLastRoute(): string | null {
  try {
    return localStorage.getItem(LAST_ROUTE_KEY);
  } catch {
    return null;
  }
}

/** 改用另一個資料庫時：記下的個案編號不屬於新的資料庫 */
export function forgetRoute() {
  try {
    localStorage.removeItem(LAST_ROUTE_KEY);
  } catch {
    // 讀不到也就沒有記錄可以沿用
  }
}

export function rememberRoute(hash: string) {
  // 不能直接開啟的畫面（例如關於頁）不記，下次回到前一個畫面
  if (routeFromHash(hash) === null) return;
  try {
    localStorage.setItem(LAST_ROUTE_KEY, hash || '#/');
  } catch {
    // 無法寫入時只是下次不能回到這個畫面
  }
}
