// 側欄區塊的順序與顯示（設定頁「側欄」，畫布 A17），純函式。
//
// 區塊以文字表示：'pinned'（釘選）、'recent'（最近開啟）、'group:群組 id'。
// 設定存的是區塊的上下順序；群組彼此的先後則以群組本身的順序為準（側欄上拖曳群組也是改它），
// 兩者一起存，平常一致。排列時群組的位置照設定，填進去的群組照群組本身的順序，
// 這樣即使兩者一時不一致，側欄上的拖曳也不會亂。

import type { SidebarGroup } from './sidebarData.svelte.ts';

export type SidebarBlock =
  | { key: 'pinned'; kind: 'pinned' }
  | { key: 'recent'; kind: 'recent' }
  | { key: string; kind: 'group'; group: SidebarGroup };

export function groupKey(id: number): string {
  return `group:${id}`;
}

function groupIdOf(key: string): number | null {
  const match = /^group:(\d+)$/.exec(key);
  return match ? Number(match[1]) : null;
}

/**
 * 依設定的順序排出所有區塊（含關閉的）。
 * 設定裡沒有的群組（新建的）接在最後一個群組之後；一個群組都沒有時接在釘選之後。
 * 釘選或最近開啟沒出現在設定裡時，各自放在最前面與最後面。
 */
export function arrangeBlocks(
  order: readonly string[],
  groups: readonly SidebarGroup[]
): SidebarBlock[] {
  const ids = new Set(groups.map((group) => group.id));
  const keys: string[] = [];
  for (const key of order) {
    if (keys.includes(key)) continue;
    const id = groupIdOf(key);
    if (key === 'pinned' || key === 'recent' || (id !== null && ids.has(id))) keys.push(key);
  }
  if (!keys.includes('pinned')) keys.unshift('pinned');

  const missing = groups.filter((group) => !keys.includes(groupKey(group.id)));
  if (missing.length > 0) {
    // 不用 findLastIndex：macOS 較舊的 WebKit 沒有
    let at = keys.indexOf('pinned') + 1;
    keys.forEach((key, index) => {
      if (groupIdOf(key) !== null) at = index + 1;
    });
    keys.splice(at, 0, ...missing.map((group) => groupKey(group.id)));
  }
  if (!keys.includes('recent')) keys.push('recent');

  // 群組的位置照設定，填入的順序照群組本身的順序
  const queue = [...groups];
  return keys.map((key): SidebarBlock => {
    if (key === 'pinned') return { key, kind: 'pinned' };
    if (key === 'recent') return { key, kind: 'recent' };
    const group = queue.shift()!;
    return { key: groupKey(group.id), kind: 'group', group };
  });
}

/** 群組換了先後之後的區塊順序：群組的位置不變，依新的先後填入 */
export function withGroupOrder(
  blocks: readonly SidebarBlock[],
  groupIds: readonly number[]
): string[] {
  const queue = [...groupIds];
  return blocks.map((block) => (block.kind === 'group' ? groupKey(queue.shift()!) : block.key));
}

/** 區塊順序中群組的先後 */
export function groupIdsIn(keys: readonly string[]): number[] {
  return keys.map(groupIdOf).filter((id): id is number => id !== null);
}

/** 側欄要顯示的區塊：拿掉關閉的 */
export function visibleBlocks(
  blocks: readonly SidebarBlock[],
  hidden: readonly string[]
): SidebarBlock[] {
  return blocks.filter((block) => !hidden.includes(block.key));
}

/**
 * 把 id 移到看得到的項目中的第 index 個位置（index 以拿掉 id 之後計算）。
 * 關閉而看不到的群組留在原本的相對位置，不影響使用者看到的結果。
 */
export function moveAmong(
  ids: readonly number[],
  visible: readonly number[],
  id: number,
  index: number
): number[] {
  const rest = ids.filter((own) => own !== id);
  const restVisible = visible.filter((own) => own !== id && rest.includes(own));
  let at: number;
  if (restVisible.length === 0) at = rest.length;
  else if (index >= restVisible.length) at = rest.indexOf(restVisible[restVisible.length - 1]) + 1;
  else at = rest.indexOf(restVisible[Math.max(0, index)]);
  return [...rest.slice(0, at), id, ...rest.slice(at)];
}
