import { describe, expect, it } from 'vitest';

import type { SidebarGroup } from './sidebarData.svelte.ts';
import {
  arrangeBlocks,
  groupIdsIn,
  moveAmong,
  visibleBlocks,
  withGroupOrder
} from './sidebarLayout.ts';

const group = (id: number): SidebarGroup => ({
  id,
  name: `群組${id}`,
  is_collapsed: false,
  members: []
});

const keys = (order: string[], groups: SidebarGroup[]) =>
  arrangeBlocks(order, groups).map((block) => block.key);

describe('arrangeBlocks', () => {
  it('沒有設定時是釘選、各群組、最近開啟', () => {
    expect(keys([], [group(1), group(2)])).toEqual(['pinned', 'group:1', 'group:2', 'recent']);
    expect(keys([], [])).toEqual(['pinned', 'recent']);
  });

  it('照設定的順序排列', () => {
    expect(keys(['recent', 'group:2', 'pinned', 'group:1'], [group(2), group(1)])).toEqual([
      'recent',
      'group:2',
      'pinned',
      'group:1'
    ]);
  });

  it('拿掉不認得、已刪除與重複的項目', () => {
    expect(keys(['pinned', 'group:9', 'other', 'pinned', 'recent'], [])).toEqual([
      'pinned',
      'recent'
    ]);
  });

  it('新建的群組接在最後一個群組之後，沒有群組時接在釘選之後', () => {
    expect(keys(['recent', 'group:1', 'pinned'], [group(1), group(2)])).toEqual([
      'recent',
      'group:1',
      'group:2',
      'pinned'
    ]);
    expect(keys(['recent', 'pinned'], [group(5)])).toEqual(['recent', 'pinned', 'group:5']);
  });

  it('群組的位置照設定，填入的先後照群組本身的順序', () => {
    const blocks = arrangeBlocks(['group:1', 'pinned', 'group:2', 'recent'], [group(2), group(1)]);
    expect(blocks.map((block) => block.key)).toEqual(['group:2', 'pinned', 'group:1', 'recent']);
    expect(blocks[0].kind === 'group' && blocks[0].group.id).toBe(2);
  });
});

describe('withGroupOrder 與 groupIdsIn', () => {
  it('群組換了先後，位置不變', () => {
    const blocks = arrangeBlocks(['group:1', 'pinned', 'group:2', 'recent'], [group(1), group(2)]);
    expect(withGroupOrder(blocks, [2, 1])).toEqual(['group:2', 'pinned', 'group:1', 'recent']);
    expect(groupIdsIn(['group:3', 'pinned', 'group:1', 'recent'])).toEqual([3, 1]);
  });
});

describe('visibleBlocks', () => {
  it('拿掉關閉的區塊', () => {
    const blocks = arrangeBlocks([], [group(1), group(2)]);
    expect(visibleBlocks(blocks, ['recent', 'group:1']).map((block) => block.key)).toEqual([
      'pinned',
      'group:2'
    ]);
  });
});

describe('moveAmong', () => {
  it('看不到的項目留在原位', () => {
    // 2 關閉；看得到的是 1、3、4
    expect(moveAmong([1, 2, 3, 4], [1, 3, 4], 4, 0)).toEqual([4, 1, 2, 3]);
    expect(moveAmong([1, 2, 3, 4], [1, 3, 4], 1, 1)).toEqual([2, 3, 1, 4]);
    expect(moveAmong([1, 2, 3, 4], [1, 3, 4], 1, 9)).toEqual([2, 3, 4, 1]);
  });

  it('只有一個看得到時放到最後', () => {
    expect(moveAmong([1, 2], [1], 1, 0)).toEqual([2, 1]);
  });
});
