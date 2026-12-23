// 側欄的釘選、自訂群組與最近開啟：讀取、修改，以及修改後讓側欄跟著更新。
// 資料存在加密的資料庫裡（後端 sidebar.rs）；這裡的狀態是側欄與個案頁共用的。
import { invoke } from '@tauri-apps/api/core';

import { errorText } from '#lib/errors.ts';
import { t, type MessageKey } from '#lib/i18n/index.svelte.ts';
import { showProblem } from '#lib/ui/toast.svelte.ts';
import type { BlockCases } from './caseDrop.ts';
import { arrangeBlocks, groupIdsIn, withGroupOrder } from './sidebarLayout.ts';

export type SidebarCase = { id: number; name: string; client_id: string; case_status: string };
export type SidebarGroup = {
  id: number;
  name: string;
  is_collapsed: boolean;
  members: SidebarCase[];
};
export type SidebarData = {
  pinned: SidebarCase[];
  groups: SidebarGroup[];
  recent: SidebarCase[];
};
export type CasePlacement = { pinned: boolean; group_ids: number[] };

/** 側欄中個案名稱的顯示方式：姓名、個案代號、姓名與代號 */
export type SidebarNames = 'name' | 'code' | 'both';
export const SIDEBAR_NAMES: readonly SidebarNames[] = ['name', 'code', 'both'];
/** 最近開啟可選的顯示筆數 */
export const RECENT_COUNTS = [3, 5, 8] as const;

/** 設定頁「側欄」（畫布 A17），跟著資料庫（後端 preferences.rs 的 SidebarPreferences） */
export type SidebarSettings = {
  /** 區塊的上下順序，見 sidebarLayout.ts；空的表示預設順序 */
  order: string[];
  /** 關閉、不顯示的區塊 */
  hidden: string[];
  recentCount: number;
  names: SidebarNames;
  /** 「今日」與「個案」旁是否顯示數字 */
  showCounts: boolean;
};

export const DEFAULT_SIDEBAR_SETTINGS: SidebarSettings = {
  order: [],
  hidden: [],
  recentCount: 5,
  names: 'name',
  showCounts: true
};

export const sidebarSettings = $state<SidebarSettings>({ ...DEFAULT_SIDEBAR_SETTINGS });

function applySettings(saved: SidebarSettings) {
  sidebarSettings.order = saved.order;
  sidebarSettings.hidden = saved.hidden;
  sidebarSettings.recentCount = saved.recentCount;
  sidebarSettings.names = saved.names;
  sidebarSettings.showCounts = saved.showCounts;
}

/** 讀取側欄的設定；失敗時保留目前的值 */
export async function loadSidebarSettings(): Promise<void> {
  try {
    applySettings(await invoke<SidebarSettings>('get_sidebar_preferences'));
  } catch (error) {
    console.error('讀取側欄設定失敗:', error);
  }
}

/** 儲存側欄的設定。失敗時畫面上的值不變，錯誤交給呼叫的地方處理 */
export async function saveSidebarSettings(changes: Partial<SidebarSettings>): Promise<void> {
  const preferences = { ...$state.snapshot(sidebarSettings), ...changes };
  applySettings(await invoke<SidebarSettings>('save_sidebar_preferences', { preferences }));
}
/** 群組名稱最多幾個字（與後端相同） */
export const GROUP_NAME_MAX = 30;

export const sidebar = $state<SidebarData & { loaded: boolean }>({
  pinned: [],
  groups: [],
  recent: [],
  loaded: false
});

export async function loadSidebar(): Promise<void> {
  try {
    const data = await invoke<SidebarData>('sidebar_data');
    sidebar.pinned = data.pinned;
    sidebar.groups = data.groups;
    sidebar.recent = data.recent;
    sidebar.loaded = true;
  } catch (error) {
    console.error('讀取側欄資料失敗:', error);
  }
}

/** 一位個案的釘選與群組位置，內容只有後端看得懂，復原時原樣送回 */
type CaseSpot = { pin_order: number | null; groups: [number, number][] };

/** 復原剛才的釘選或群組變更；做不到時說明 */
export type UndoSidebarChange = () => Promise<void>;

function undoWith(caseId: number, spot: CaseSpot): UndoSidebarChange {
  return async () => {
    try {
      await invoke('restore_case_sidebar_spot', { caseId, spot });
      await loadSidebar();
    } catch (error) {
      console.error('復原側欄的變更失敗:', error);
      showProblem(t('common.undoFailed'), t('sidebar.undoFailed.next'));
    }
  };
}

/** 釘選或取消釘選，回傳復原的動作（放回原本的位置） */
export async function setPinned(caseId: number, pinned: boolean): Promise<UndoSidebarChange> {
  const spot = await invoke<CaseSpot>('case_sidebar_spot', { caseId });
  await invoke('set_case_pinned', { caseId, pinned });
  await loadSidebar();
  return undoWith(caseId, spot);
}

export async function createGroup(name: string): Promise<number> {
  const id = await invoke<number>('create_case_group', { name });
  await loadSidebar();
  return id;
}

export async function renameGroup(groupId: number, name: string): Promise<void> {
  await invoke('rename_case_group', { groupId, name });
  await loadSidebar();
}

export async function deleteGroup(groupId: number): Promise<void> {
  await invoke('delete_case_group', { groupId });
  await loadSidebar();
}

export async function setGroupCollapsed(groupId: number, collapsed: boolean): Promise<void> {
  // 先改畫面，收合才不會慢半拍
  const group = sidebar.groups.find((item) => item.id === groupId);
  if (group) group.is_collapsed = collapsed;
  try {
    await invoke('set_case_group_collapsed', { groupId, collapsed });
  } catch (error) {
    console.error('儲存群組的收合狀態失敗:', error);
    await loadSidebar();
  }
}

/** 先照新的先後排列畫面上的群組，存入之後再重新讀取 */
function arrangeGroups(groupIds: readonly number[]) {
  const ordered = groupIds
    .map((id) => sidebar.groups.find((group) => group.id === id))
    .filter((group) => group !== undefined);
  if (ordered.length === sidebar.groups.length) sidebar.groups = ordered;
}

export async function reorderGroups(groupIds: number[]): Promise<void> {
  arrangeGroups(groupIds);
  try {
    await invoke('reorder_case_groups', { groupIds });
    // 設定過區塊順序時，群組的位置不變，換成新的先後
    if (sidebarSettings.order.length > 0) {
      const blocks = arrangeBlocks(sidebarSettings.order, sidebar.groups);
      await saveSidebarSettings({ order: withGroupOrder(blocks, groupIds) });
    }
  } finally {
    await loadSidebar();
  }
}

/**
 * 設定頁調整區塊的上下順序（keys 見 sidebarLayout.ts）。
 * 群組彼此的先後跟著變時，群組本身的順序也一併存入，側欄上的群組順序因此相同。
 */
export async function reorderBlocks(keys: string[]): Promise<void> {
  const groupIds = groupIdsIn(keys);
  const changed = groupIds.join() !== sidebar.groups.map((group) => group.id).join();
  if (changed) arrangeGroups(groupIds);
  try {
    await saveSidebarSettings({ order: keys });
    if (changed) await invoke('reorder_case_groups', { groupIds });
  } finally {
    if (changed) await loadSidebar();
  }
}

export function casePlacement(caseId: number): Promise<CasePlacement> {
  return invoke<CasePlacement>('case_placement', { caseId });
}

/** 設定個案所屬的群組，回傳復原的動作 */
export async function setCaseGroups(
  caseId: number,
  groupIds: number[]
): Promise<UndoSidebarChange> {
  const spot = await invoke<CaseSpot>('case_sidebar_spot', { caseId });
  await invoke('set_case_groups', { caseId, groupIds });
  await loadSidebar();
  return undoWith(caseId, spot);
}

/** 存入拖曳個案後的區塊內容，回傳復原的動作 */
export async function arrangeSidebar(blocks: BlockCases[]): Promise<UndoSidebarChange> {
  const before = await invoke<BlockCases[]>('arrange_sidebar_blocks', { blocks });
  await loadSidebar();
  return async () => {
    try {
      await invoke('arrange_sidebar_blocks', { blocks: before });
      await loadSidebar();
    } catch (error) {
      console.error('復原側欄的變更失敗:', error);
      showProblem(t('common.undoFailed'), t('sidebar.undoFailed.next'));
    }
  };
}

/** 記下剛開啟的個案。失敗不影響使用，只留在主控台 */
export async function recordRecent(caseId: number): Promise<void> {
  try {
    await invoke('record_recent_case', { caseId });
    await loadSidebar();
  } catch (error) {
    console.error('記錄最近開啟失敗:', error);
  }
}

const GROUP_ERRORS: Record<string, MessageKey> = {
  GROUP_NAME_EMPTY: 'sidebar.group.error.empty',
  GROUP_NAME_TOO_LONG: 'sidebar.group.error.tooLong',
  GROUP_NAME_TAKEN: 'sidebar.group.error.taken'
};

/** 後端回傳的代碼對應成給使用者看的文字 */
export function groupErrorText(error: unknown): string {
  const key = GROUP_ERRORS[String(error)];
  return key ? t(key, { max: GROUP_NAME_MAX }) : errorText(error);
}

/**
 * 把一個項目移到指定的位置。
 * index 是「拿掉這個項目之後」要插入的位置，0 是最前面。
 */
export function moveTo<T>(items: readonly T[], item: T, index: number): T[] {
  const rest = items.filter((own) => own !== item);
  const at = Math.max(0, Math.min(index, rest.length));
  return [...rest.slice(0, at), item, ...rest.slice(at)];
}
