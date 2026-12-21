// 新介面的換頁。
// 程式用網址的 # 後面那段決定顯示哪一頁（hash 路由），所以重新整理或從別的視窗回來都會停在原本的頁面。
// 連結的網址一律用 $app/paths 的 resolve('/路由') 產生（lint 會檢查），程式裡換頁用這裡的函式。
import { goto } from '$app/navigation';
import { resolve } from '$app/paths';
import { tick } from 'svelte';

import type { SettingsSection } from '#lib/settingsSections.ts';

export { SETTINGS_SECTIONS, type SettingsSection } from '#lib/settingsSections.ts';

/** 側欄上的項目 */
export type NavItem = 'today' | 'cases' | 'calendar' | 'backup' | 'settings';

/**
 * 目前的頁面對應側欄哪一項。
 * routeId 是 SvelteKit 的路由代號（page.route.id），例如 /cases/[id=integer]。
 * section 是設定頁的分類：備份與加密在側欄有自己的項目。
 */
export function activeNavItem(routeId: string | null, section?: string): NavItem | null {
  if (routeId === '/') return 'today';
  if (routeId?.startsWith('/cases')) return 'cases';
  if (routeId?.startsWith('/calendar')) return 'calendar';
  if (routeId?.startsWith('/settings')) return section === 'backup' ? 'backup' : 'settings';
  return null;
}

export function openCase(id: number) {
  return goto(resolve('/cases/[id=integer]', { id }));
}

export function goToToday() {
  return goto(resolve('/'));
}

export function goToCases(options?: { replaceState?: boolean }) {
  return goto(resolve('/cases'), options);
}

export function goToCalendar() {
  return goto(resolve('/calendar'));
}

export function goToSettings(section: SettingsSection = 'general') {
  return goto(resolve('/settings/[[section=settingsSection]]', { section }));
}

/** 切到個案頁，再通知它做某件事（例如展開新增個案表單、聚焦搜尋框） */
async function goToCasesAndSignal(eventName: string) {
  await goToCases();
  await tick();
  window.dispatchEvent(new CustomEvent(eventName));
}

/** 新增個案：目前的表單在個案頁下方，新的表單畫面（#69）完成後改成開啟表單 */
export function startNewCase() {
  return goToCasesAndSignal('app-new-case');
}

/** 搜尋個案清單（Alt F） */
export function focusCaseSearch() {
  return goToCasesAndSignal('app-search');
}

/** 從今日頁按「寫紀錄」時要帶到個案頁的日期與時間 */
export type RecordRequest = { date: string; time: string };

let pendingRecord: ({ caseId: number } & RecordRequest) | null = null;

/** 開啟某位個案的撰寫紀錄頁面，並帶入指定的日期與時間 */
export function startRecord(caseId: number, request: RecordRequest) {
  pendingRecord = { caseId, ...request };
  return newRecord(caseId);
}

/** 開啟撰寫紀錄的頁面，寫一筆新的紀錄 */
export function newRecord(caseId: number) {
  return goto(resolve('/cases/[id=integer]/records/new', { id: caseId }));
}

/** 開啟撰寫紀錄的頁面，修改既有的紀錄 */
export function editRecord(caseId: number, sessionId: number) {
  return goto(
    resolve('/cases/[id=integer]/records/[record=integer]', { id: caseId, record: sessionId })
  );
}

/** 撰寫紀錄的頁面開啟時取走要帶入的日期與時間（只能取一次）；不是這位個案的就不動 */
export function takeRecordRequest(caseId: number): RecordRequest | null {
  if (pendingRecord?.caseId !== caseId) return null;
  const { date, time } = pendingRecord;
  pendingRecord = null;
  return { date, time };
}

/** 個案新增、修改或刪除後通知側欄等處重新讀取 */
export function notifyCasesChanged() {
  window.dispatchEvent(new CustomEvent('cases-changed'));
}
