import { describe, expect, it } from 'vitest';
import { changesOf, dropEffect, type DragSource, type DropPlace } from './caseDrop.ts';

const person = (id: number) => ({
  id,
  name: `測試${id}`,
  client_id: `T${id}`,
  case_status: '晤談中'
});
const data = {
  pinned: [person(1), person(2), person(3)],
  groups: [
    { id: 10, name: '週六個案', is_collapsed: false, members: [person(2), person(4)] },
    { id: 20, name: '督導討論', is_collapsed: true, members: [person(5)] }
  ]
};
const list: DragSource = { kind: 'list' };
const recent: DragSource = { kind: 'recent' };
const pinned: DragSource = { kind: 'pinned' };
const saturday: DragSource = { kind: 'group', id: 10 };

function drop(caseId: number, source: DragSource, place: DropPlace) {
  return {
    effect: dropEffect(data, caseId, source, place),
    blocks: changesOf(data, caseId, source, place)
  };
}

describe('拖曳個案到側欄', () => {
  it.each([list, recent, pinned])('由 $kind 拖到群組：加在最後，其他群組不變', (source) => {
    expect(drop(1, source, { kind: 'group', id: 20 })).toEqual({
      effect: { kind: 'join', group: '督導討論' },
      blocks: [{ group_id: 20, case_ids: [5, 1] }]
    });
  });

  it('由一個群組拖到另一個群組：移過去', () => {
    expect(drop(4, saturday, { kind: 'group', id: 20 })).toEqual({
      effect: { kind: 'move', group: '督導討論' },
      blocks: [
        { group_id: 20, case_ids: [5, 4] },
        { group_id: 10, case_ids: [2] }
      ]
    });
  });

  it('拖到釘選：釘選，仍留在原本的群組', () => {
    expect(drop(4, saturday, { kind: 'pinned' })).toEqual({
      effect: { kind: 'pin' },
      blocks: [{ group_id: null, case_ids: [1, 2, 3, 4] }]
    });
  });

  it('已經在群組或釘選中時沒有變更', () => {
    expect(drop(5, list, { kind: 'group', id: 20 })).toEqual({
      effect: { kind: 'already', group: '督導討論' },
      blocks: null
    });
    expect(drop(1, list, { kind: 'pinned' })).toEqual({
      effect: { kind: 'already', group: null },
      blocks: null
    });
  });

  it('同一區塊內拖曳只調整順序；放回原位沒有變更', () => {
    expect(drop(1, pinned, { kind: 'pinned', index: 2 })).toEqual({
      effect: { kind: 'reorder' },
      blocks: [{ group_id: null, case_ids: [2, 3, 1] }]
    });
    expect(drop(4, saturday, { kind: 'group', id: 10, index: 0 }).blocks).toEqual([
      { group_id: 10, case_ids: [4, 2] }
    ]);
    expect(drop(2, pinned, { kind: 'pinned', index: 1 })).toEqual({ effect: null, blocks: null });
    // 在群組名稱上放開，沒有指定位置
    expect(drop(2, saturday, { kind: 'group', id: 10 })).toEqual({ effect: null, blocks: null });
  });

  it('拖到側欄以外：移出來源的群組或取消釘選；由清單拖出來的沒有作用', () => {
    expect(drop(2, saturday, { kind: 'outside' })).toEqual({
      effect: { kind: 'leave', group: '週六個案' },
      blocks: [{ group_id: 10, case_ids: [4] }]
    });
    expect(drop(2, pinned, { kind: 'outside' })).toEqual({
      effect: { kind: 'unpin' },
      blocks: [{ group_id: null, case_ids: [1, 3] }]
    });
    expect(drop(2, list, { kind: 'outside' })).toEqual({ effect: null, blocks: null });
    expect(drop(2, recent, { kind: 'outside' })).toEqual({ effect: null, blocks: null });
  });

  it('拖到「新增群組」時由畫面詢問名稱，這裡不改資料', () => {
    expect(drop(2, saturday, { kind: 'newGroup' })).toEqual({
      effect: { kind: 'newGroup' },
      blocks: null
    });
  });
});
