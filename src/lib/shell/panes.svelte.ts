// 側欄與個案清單的收合（畫布 A157 至 A162）。
//
// 每一欄有三種樣子：排在內容旁邊、收合，以及暫時展開而蓋在內容上方。
// - 使用者按的收合記在這台電腦，下次開啟時維持不變。
// - 視窗太窄時自動收合：先收側欄，個案清單留到最後。這種收合不記錄，放大後即恢復。
// - 視窗太窄時按展開，或拖曳個案到收合的側欄上，就暫時蓋在內容上方；選了東西、按別處或按 Esc 後收回。
import { tick } from 'svelte';
import { innerWidth } from 'svelte/reactivity/window';

export type Pane = 'sidebar' | 'clientList';

/** 視窗至少多寬，這一欄才排在內容旁邊 */
const ROOM: Record<Pane, number> = { sidebar: 1181, clientList: 761 };
const STORAGE_KEY = 'theranotes.collapsedPanes';

function read(): Record<Pane, boolean> {
  const collapsed = { sidebar: false, clientList: false };
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '[]');
    if (Array.isArray(saved)) {
      for (const pane of Object.keys(collapsed) as Pane[]) collapsed[pane] = saved.includes(pane);
    }
  } catch (error) {
    console.error('讀取收合狀態失敗:', error);
  }
  return collapsed;
}

const collapsed = $state(read());
let over = $state<Pane | null>(null);

const hasRoom = (pane: Pane) => (innerWidth.current ?? Infinity) >= ROOM[pane];

/** 排在內容旁邊 */
export const isDocked = (pane: Pane): boolean => hasRoom(pane) && !collapsed[pane];
/** 暫時展開，蓋在內容上方 */
export const isOver = (pane: Pane): boolean => over === pane && !isDocked(pane);

/** 暫時展開，不改變記住的狀態 */
export function showOver(pane: Pane) {
  if (!isDocked(pane)) over = pane;
}
export function closeOver() {
  over = null;
}
/** 收回並把焦點移到展開它的按鈕（Esc） */
export function dismissOver() {
  if (over) void togglePane(over);
}

function setCollapsed(pane: Pane, value: boolean) {
  collapsed[pane] = value;
  try {
    const names = (Object.keys(collapsed) as Pane[]).filter((name) => collapsed[name]);
    localStorage.setItem(STORAGE_KEY, JSON.stringify(names));
  } catch (error) {
    console.error('儲存收合狀態失敗:', error);
  }
}

/** 收合或展開。按鈕與快捷鍵都用這個 */
export async function togglePane(pane: Pane) {
  const open = isDocked(pane) || isOver(pane);
  // 焦點在這一欄或它的按鈕上時，收合後要有地方去
  const hadFocus = document.activeElement?.closest(
    `[data-pane="${pane}"], [data-pane-toggle="${pane}"]`
  );
  if (isOver(pane)) over = null;
  else if (hasRoom(pane)) {
    over = null;
    setCollapsed(pane, !collapsed[pane]);
  } else over = pane;
  if (!hadFocus) return;
  await tick();
  document
    .querySelector<HTMLElement>(`[data-pane-toggle="${pane}"][aria-expanded="${!open}"]`)
    ?.focus();
}

/** 按在蓋著的那一欄以外的地方就收回；它打開的選單與視窗不算 */
export function onOutsidePress(event: PointerEvent) {
  if (!over || !(event.target instanceof Element)) return;
  if (event.target.closest(`[data-pane="${over}"], [role="menu"], dialog`)) return;
  over = null;
}
