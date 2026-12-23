// 對一位個案的操作：變更狀態、釘選、群組、複製個案代號，以及右鍵選單（畫布 A107 至 A109）。
// 個案清單、側欄、今日頁與個案頁共用，做完後通知各處重新讀取，並提供「復原」。
import { invoke } from '@tauri-apps/api/core';
import { tick } from 'svelte';

import { formatYmd } from '#lib/i18n/format.ts';
import { t } from '#lib/i18n/index.svelte.ts';
import { exportCase, newRecord, notifyCasesChanged, openCase } from '#lib/navigation.ts';
import { changesOf, type DragSource } from '#lib/shell/caseDrop.ts';
import {
  arrangeSidebar,
  setCaseGroups,
  setPinned,
  sidebar
} from '#lib/shell/sidebarData.svelte.ts';
import { shortcutText } from '#lib/shortcuts.ts';
import { toYmd } from '#lib/today/schedule.ts';
import type { MenuContent, MenuEntry } from '#lib/ui/menu.svelte.ts';
import { dismissProblem, showProblem, showToast } from '#lib/ui/toast.svelte.ts';
import { showUndoable } from '#lib/ui/undo.ts';
import { optionsOf, valueText } from './values.ts';

/** 資料庫存的一律是中文 */
const CLOSED = '結案';

export type MenuCase = { id: number; name: string; client_id: string; case_status: string };

/** 狀態與結案日期（後端 case_status.rs） */
type CaseStatus = { status: string; close_date: string | null };

export async function changeStatus(item: MenuCase, status: string) {
  if (status === item.case_status) return;
  dismissProblem('case.statusFailed');
  try {
    const change = await invoke<{ before: CaseStatus; after: CaseStatus }>('change_case_status', {
      caseId: item.id,
      status,
      today: toYmd(new Date())
    });
    notifyCasesChanged();
    const { before, after } = change;
    const filled = before.close_date !== after.close_date;
    // 重新開案後再次結案：日期仍是上一次的，要讓使用者看見
    const kept = status === CLOSED && !filled && after.close_date;
    const names = { name: item.name, status: valueText('case_status', status) };
    showUndoable(
      kept
        ? t('case.statusChanged.closedOn', { ...names, date: formatYmd(kept) })
        : t(filled ? 'case.statusChanged.closed' : 'case.statusChanged', names),
      () => restoreStatus(item.id, before)
    );
  } catch (error) {
    console.error('變更個案狀態失敗:', error);
    showProblem(t('case.statusFailed'), t('common.tryAgainLater'), 'case.statusFailed');
  }
}

async function restoreStatus(caseId: number, value: CaseStatus) {
  try {
    await invoke('restore_case_status', { caseId, value });
    notifyCasesChanged();
    return true;
  } catch (error) {
    console.error('復原個案狀態失敗:', error);
    showProblem(t('common.undoFailed'), t('case.statusUndoFailed.next'));
    return false;
  }
}

/** 各種狀態，目前的狀態打勾 */
export function statusEntries(item: MenuCase): MenuEntry[] {
  return optionsOf('case_status').map((status) => ({
    label: valueText('case_status', status),
    checked: status === item.case_status,
    single: true,
    run: () => changeStatus(item, status)
  }));
}

export async function togglePinned(caseId: number) {
  const pinned = !sidebar.pinned.some((own) => own.id === caseId);
  dismissProblem('case.pinFailed');
  try {
    const undo = await setPinned(caseId, pinned);
    showUndoable(t(pinned ? 'case.pinned' : 'case.unpinned'), undo);
  } catch (error) {
    console.error('變更釘選失敗:', error);
    showProblem(t('case.pinFailed'), t('common.tryAgainLater'), 'case.pinFailed');
  }
}

const groupsOf = (caseId: number) =>
  sidebar.groups.filter((group) => group.members.some((member) => member.id === caseId));

/** 加入或移出一個群組，其他群組不變 */
export async function toggleGroup(caseId: number, groupId: number) {
  const group = sidebar.groups.find((own) => own.id === groupId);
  if (!group) return;
  const current = groupsOf(caseId).map((own) => own.id);
  const joins = !current.includes(groupId);
  dismissProblem('case.groupFailed');
  try {
    const undo = await setCaseGroups(
      caseId,
      joins ? [...current, groupId] : current.filter((id) => id !== groupId)
    );
    showUndoable(t(joins ? 'case.groupJoined' : 'case.groupLeft', { group: group.name }), undo);
  } catch (error) {
    console.error('變更群組失敗:', error);
    showProblem(t('case.groupFailed'), t('common.tryAgainLater'), 'case.groupFailed');
  }
}

/** 個案在側欄的哪個區塊：釘選，或群組的編號 */
export type SidebarBlock = 'pinned' | number;

const casesIn = (block: SidebarBlock) =>
  block === 'pinned'
    ? sidebar.pinned
    : (sidebar.groups.find((group) => group.id === block)?.members ?? []);

/** 在釘選或群組裡上移、下移一位，結果與拖曳相同 */
export async function moveInSidebar(caseId: number, block: SidebarBlock, step: -1 | 1) {
  const index = casesIn(block).findIndex((own) => own.id === caseId);
  if (index < 0) return;
  const place = block === 'pinned' ? { kind: block } : { kind: 'group' as const, id: block };
  const source: DragSource = place;
  const blocks = changesOf(sidebar, caseId, source, { ...place, index: index + step });
  if (!blocks) return;
  dismissProblem('sidebarDrag.failed');
  try {
    const focused = document.activeElement;
    showUndoable(t('sidebarDrag.done.reorder'), await arrangeSidebar(blocks));
    // 項目換位置時會失去焦點：放回去，才能用鍵盤接著再移動一次
    await tick();
    if (focused instanceof HTMLElement && focused.isConnected) {
      if (document.activeElement === document.body) focused.focus({ preventScroll: true });
    }
  } catch (error) {
    console.error('調整個案順序失敗:', error);
    showProblem(t('sidebar.failed'), t('common.tryAgainLater'), 'sidebarDrag.failed');
  }
}

export async function copyClientId(clientId: string) {
  dismissProblem('case.copyFailed');
  try {
    await invoke('copy_text', { text: clientId });
    showToast(t('case.idCopied', { id: clientId }));
  } catch (error) {
    console.error('複製個案代號失敗:', error);
    showProblem(t('case.copyFailed'), t('common.tryAgainLater'), 'case.copyFailed');
  }
}

/** 正在選擇群組的個案；視窗（GroupPicker）放在 AppShell，任何頁面都開得出來 */
let picking = $state.raw<{ id: number; name: string } | null>(null);

export const groupPicking = {
  get current() {
    return picking;
  }
};
export function pickGroups(item: { id: number; name: string } | null) {
  picking = item;
}

/** 正在調整欄位的個案；視窗（FieldChooser）同樣放在 AppShell */
let adjusting = $state.raw<{ id: number; name: string } | null>(null);

export const fieldAdjusting = {
  get current() {
    return adjusting;
  }
};
export function adjustFields(item: { id: number; name: string } | null) {
  adjusting = item;
}

/** 個案的右鍵選單。在側欄的釘選或群組裡開啟時，block 是該區塊 */
export function caseMenu(item: MenuCase, block?: SidebarBlock): MenuContent {
  const group = groupsOf(item.id).find((own) => own.id === block);
  const pinned = sidebar.pinned.some((own) => own.id === item.id);
  const items: MenuEntry[] = [
    { label: t('caseMenu.open'), run: () => openCase(item.id) },
    {
      label: t('case.records.add'),
      shortcut: shortcutText('newRecord'),
      run: () => newRecord(item.id)
    },
    { label: t('case.adjustFields'), run: () => adjustFields(item) },
    'separator',
    { label: t('caseMenu.status'), items: statusEntries(item) },
    { label: t(pinned ? 'case.more.unpin' : 'case.more.pin'), run: () => togglePinned(item.id) },
    {
      label: t('case.more.groups'),
      items: [
        ...sidebar.groups.map((own) => ({
          label: own.name,
          checked: own.members.some((member) => member.id === item.id),
          run: () => toggleGroup(item.id, own.id)
        })),
        ...(sidebar.groups.length > 0 ? (['separator'] as const) : []),
        { label: t('caseMenu.newGroup'), run: () => pickGroups(item) }
      ]
    }
  ];
  if (block !== undefined) {
    const order = casesIn(block).map((own) => own.id);
    const index = order.indexOf(item.id);
    if (index > 0) {
      items.push({
        label: t('sidebar.group.moveUp'),
        run: () => moveInSidebar(item.id, block, -1)
      });
    }
    if (index >= 0 && index < order.length - 1) {
      items.push({
        label: t('sidebar.group.moveDown'),
        run: () => moveInSidebar(item.id, block, 1)
      });
    }
  }
  if (group) {
    items.push({
      label: t('caseMenu.leaveGroup', { group: group.name }),
      run: () => toggleGroup(item.id, group.id)
    });
  }
  items.push('separator', { label: t('caseMenu.export'), run: () => exportCase(item.id) });
  if (item.client_id) {
    items.push({ label: t('caseMenu.copyId'), run: () => copyClientId(item.client_id) });
  }
  return { heading: item.name, items };
}
