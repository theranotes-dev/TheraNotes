// 側欄的釘選、自訂群組與最近開啟：讀取、修改，以及修改後讓側欄跟著更新。
// 資料存在加密的資料庫裡（後端 sidebar.rs）；這裡的狀態是側欄與個案頁共用的。
import { invoke } from '@tauri-apps/api/core';

import { t, type MessageKey } from '#lib/i18n/index.svelte.ts';

export type SidebarCase = { id: number; name: string; client_id: string };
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

/** 最近開啟顯示幾位（之後在設定可調，#75） */
export const RECENT_SHOWN = 5;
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

export async function setPinned(caseId: number, pinned: boolean): Promise<void> {
  await invoke('set_case_pinned', { caseId, pinned });
  await loadSidebar();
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

export async function reorderGroups(groupIds: number[]): Promise<void> {
  // 先照新的順序排，再存入
  const ordered = groupIds
    .map((id) => sidebar.groups.find((group) => group.id === id))
    .filter((group) => group !== undefined);
  if (ordered.length === sidebar.groups.length) sidebar.groups = ordered;
  try {
    await invoke('reorder_case_groups', { groupIds });
  } finally {
    await loadSidebar();
  }
}

export function casePlacement(caseId: number): Promise<CasePlacement> {
  return invoke<CasePlacement>('case_placement', { caseId });
}

export async function setCaseGroups(caseId: number, groupIds: number[]): Promise<void> {
  await invoke('set_case_groups', { caseId, groupIds });
  await loadSidebar();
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

/** 後端回傳的代碼對應成給使用者看的文字；不認得的就原樣顯示 */
export function groupErrorText(error: unknown): string {
  const code = String(error);
  const key = GROUP_ERRORS[code];
  return key ? t(key, { max: GROUP_NAME_MAX }) : code;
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
