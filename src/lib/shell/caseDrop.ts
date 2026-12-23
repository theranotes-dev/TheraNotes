// 拖曳個案到側欄（畫布 A110、A111、A121）：放在哪裡會發生什麼事。只有計算，不碰畫面與資料庫。
//
// - 由清單、釘選或最近開啟拖到群組：加入，其他群組不受影響
// - 由一個群組拖到另一個群組：移過去
// - 拖到「釘選」：釘選
// - 在同一個群組或釘選內拖曳：調整順序
// - 群組或釘選內的個案拖到側欄以外：移出群組、取消釘選
import type { SidebarData } from './sidebarData.svelte.ts';

/** 從哪裡開始拖曳 */
export type DragSource = { kind: 'list' | 'recent' | 'pinned' } | { kind: 'group'; id: number };

/** 放開的位置。index 是在同一區塊內調整順序時的新位置（不含被拖曳的個案） */
export type DropPlace =
  | { kind: 'pinned'; index?: number }
  | { kind: 'group'; id: number; index?: number }
  | { kind: 'newGroup' }
  | { kind: 'outside' };

/** 放開後的結果；null 表示放在這裡沒有作用 */
export type DropEffect =
  | { kind: 'pin' | 'unpin' | 'reorder' | 'newGroup' }
  | { kind: 'join' | 'move' | 'leave'; group: string }
  /** 已經在那裡了 */
  | { kind: 'already'; group: string | null };

/** 一個區塊裡的個案，依顯示順序；group_id 是 null 時為釘選（後端 sidebar.rs 的 BlockCases） */
export type BlockCases = { group_id: number | null; case_ids: number[] };

type Data = Pick<SidebarData, 'pinned' | 'groups'>;

const without = (ids: number[], id: number) => ids.filter((own) => own !== id);
const pinnedIds = (data: Data) => data.pinned.map((item) => item.id);
const groupOf = (data: Data, id: number) => data.groups.find((group) => group.id === id);
const memberIds = (data: Data, id: number) =>
  groupOf(data, id)?.members.map((member) => member.id) ?? [];

/** 放開的位置和開始的位置是同一個區塊 */
export function sameBlock(source: DragSource, place: DropPlace | DragSource): boolean {
  return source.kind === 'group'
    ? place.kind === 'group' && place.id === source.id
    : source.kind === 'pinned' && place.kind === 'pinned';
}

export function dropEffect(
  data: Data,
  caseId: number,
  source: DragSource,
  place: DropPlace | null
): DropEffect | null {
  if (!place) return null;
  if (sameBlock(source, place)) {
    return changesOf(data, caseId, source, place) ? { kind: 'reorder' } : null;
  }
  switch (place.kind) {
    case 'newGroup':
      return { kind: 'newGroup' };
    case 'outside': {
      if (source.kind === 'pinned') return { kind: 'unpin' };
      const group = source.kind === 'group' ? groupOf(data, source.id) : undefined;
      return group ? { kind: 'leave', group: group.name } : null;
    }
    case 'pinned':
      return pinnedIds(data).includes(caseId) ? { kind: 'already', group: null } : { kind: 'pin' };
    case 'group': {
      const group = groupOf(data, place.id);
      if (!group) return null;
      if (source.kind === 'group') return { kind: 'move', group: group.name };
      return memberIds(data, place.id).includes(caseId)
        ? { kind: 'already', group: group.name }
        : { kind: 'join', group: group.name };
    }
  }
}

/** 要存入的區塊內容；沒有改變時是 null（新增群組另外處理） */
export function changesOf(
  data: Data,
  caseId: number,
  source: DragSource,
  place: DropPlace
): BlockCases[] | null {
  const blocks: BlockCases[] = [];
  const add = (groupId: number | null, before: number[], after: number[]) => {
    if (before.join() !== after.join()) blocks.push({ group_id: groupId, case_ids: after });
  };
  if (place.kind === 'pinned' || place.kind === 'group') {
    const id = place.kind === 'group' ? place.id : null;
    const before = id === null ? pinnedIds(data) : memberIds(data, id);
    if (sameBlock(source, place)) {
      if (place.index === undefined) return null;
      const rest = without(before, caseId);
      add(id, before, [...rest.slice(0, place.index), caseId, ...rest.slice(place.index)]);
    } else {
      if (!before.includes(caseId)) add(id, before, [...before, caseId]);
      if (source.kind === 'group' && place.kind === 'group') {
        const from = memberIds(data, source.id);
        add(source.id, from, without(from, caseId));
      }
    }
  } else if (place.kind === 'outside') {
    if (source.kind === 'pinned') add(null, pinnedIds(data), without(pinnedIds(data), caseId));
    if (source.kind === 'group') {
      const from = memberIds(data, source.id);
      add(source.id, from, without(from, caseId));
    }
  }
  return blocks.length > 0 ? blocks : null;
}
