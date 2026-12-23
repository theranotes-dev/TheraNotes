import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

import { toasts } from '#lib/ui/toast.svelte.ts';
import SidebarGroups from './SidebarGroups.svelte';
import {
  DEFAULT_SIDEBAR_SETTINGS,
  groupErrorText,
  loadSidebar,
  moveTo,
  sidebar,
  sidebarSettings,
  type SidebarData
} from './sidebarData.svelte.ts';

const person = (id: number, name: string) => ({ id, name, client_id: `11500${id}` });

let data: SidebarData;
let nextGroupId: number;

beforeEach(async () => {
  localStorage.clear();
  toasts.length = 0;
  Object.assign(sidebarSettings, { ...DEFAULT_SIDEBAR_SETTINGS, order: [], hidden: [] });
  nextGroupId = 10;
  data = {
    pinned: [person(1, '測試甲')],
    groups: [
      { id: 1, name: '週六個案', is_collapsed: false, members: [person(2, '測試乙')] },
      {
        id: 2,
        name: '督導討論',
        is_collapsed: true,
        members: [person(3, '測試丙'), person(4, '測試丁')]
      },
      { id: 3, name: '空的群組', is_collapsed: false, members: [] }
    ],
    recent: [1, 2, 3, 4, 5, 6, 7].map((id) => person(id, `最近${id}`))
  };
  invoke.mockReset();
  invoke.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
    switch (command) {
      case 'sidebar_data':
        return structuredClone(data);
      case 'create_case_group': {
        const name = String(args.name).trim();
        if (data.groups.some((group) => group.name === name)) throw 'GROUP_NAME_TAKEN';
        data.groups.push({ id: nextGroupId, name, is_collapsed: false, members: [] });
        return nextGroupId++;
      }
      case 'rename_case_group': {
        const group = data.groups.find((own) => own.id === args.groupId);
        if (group) group.name = String(args.name).trim();
        return null;
      }
      case 'delete_case_group':
        data.groups = data.groups.filter((group) => group.id !== args.groupId);
        return null;
      case 'set_case_group_collapsed': {
        const group = data.groups.find((own) => own.id === args.groupId);
        if (group) group.is_collapsed = Boolean(args.collapsed);
        return null;
      }
      case 'reorder_case_groups': {
        const ids = args.groupIds as number[];
        data.groups.sort((a, b) => ids.indexOf(a.id) - ids.indexOf(b.id));
        return null;
      }
      default:
        return null;
    }
  });
  await loadSidebar();
});

function groupNames() {
  return sidebar.groups.map((group) => group.name);
}

describe('SidebarGroups', () => {
  it('列出釘選、群組與最近開啟，連到個案頁', () => {
    render(SidebarGroups);
    expect(screen.getByRole('button', { name: '釘選' })).toHaveAttribute('aria-expanded', 'true');
    expect(screen.getByRole('link', { name: '測試甲' }).getAttribute('href')).toMatch(/cases\/1$/);
    expect(screen.getByRole('link', { name: '測試乙' })).toBeInTheDocument();
    expect(screen.getByText('尚未加入個案')).toBeInTheDocument();
    // 最近開啟只顯示五位
    expect(screen.getByRole('link', { name: '最近5' })).toBeInTheDocument();
    expect(screen.queryByRole('link', { name: '最近6' })).toBeNull();
  });

  it('收合的群組不列成員，顯示人數', async () => {
    render(SidebarGroups);
    const collapsed = screen.getByRole('button', { name: /^督導討論/ });
    expect(collapsed).toHaveAttribute('aria-expanded', 'false');
    expect(within(collapsed).getByText('2')).toBeInTheDocument();
    expect(screen.queryByRole('link', { name: '測試丙' })).toBeNull();

    await fireEvent.click(collapsed);
    expect(await screen.findByRole('link', { name: '測試丙' })).toBeInTheDocument();
    expect(invoke).toHaveBeenCalledWith('set_case_group_collapsed', {
      groupId: 2,
      collapsed: false
    });
  });

  it('釘選與最近開啟的收合狀態記在本機', async () => {
    const view = render(SidebarGroups);
    await fireEvent.click(screen.getByRole('button', { name: '釘選' }));
    expect(screen.queryByRole('link', { name: '測試甲' })).toBeNull();
    view.unmount();
    render(SidebarGroups);
    expect(screen.getByRole('button', { name: /釘選/ })).toHaveAttribute('aria-expanded', 'false');
  });

  it('沒有釘選與最近開啟時不顯示那兩個區塊', async () => {
    data.pinned = [];
    data.recent = [];
    await loadSidebar();
    render(SidebarGroups);
    expect(screen.queryByRole('button', { name: '釘選' })).toBeNull();
    expect(screen.queryByRole('button', { name: '最近開啟' })).toBeNull();
  });

  it('新增群組：輸入名稱後按 Enter', async () => {
    render(SidebarGroups);
    await fireEvent.click(screen.getByRole('button', { name: '新增群組' }));
    const input = screen.getByRole('textbox', { name: '新增群組' });
    await fireEvent.input(input, { target: { value: '學校轉介' } });
    // 選字中的 Enter 屬於輸入法（macOS 送出的 keyCode 是 229）
    await fireEvent.keyDown(input, { key: 'Enter', keyCode: 229 });
    expect(screen.getByRole('textbox')).toBeTruthy();
    expect(groupNames()).not.toContain('學校轉介');
    await fireEvent.keyDown(input, { key: 'Enter' });
    await waitFor(() => expect(groupNames()).toContain('學校轉介'));
    expect(screen.queryByRole('textbox')).toBeNull();
  });

  it('名稱重複時顯示說明，按 Esc 取消', async () => {
    render(SidebarGroups);
    await fireEvent.click(screen.getByRole('button', { name: '新增群組' }));
    const input = screen.getByRole('textbox', { name: '新增群組' });
    await fireEvent.input(input, { target: { value: '週六個案' } });
    await fireEvent.keyDown(input, { key: 'Enter' });
    expect(await screen.findByRole('alert')).toHaveTextContent('已有同名的群組。');
    await fireEvent.keyDown(input, { key: 'Escape' });
    expect(screen.queryByRole('textbox')).toBeNull();
    expect(groupNames()).toHaveLength(3);
  });

  it('沒輸入名稱就離開輸入框，不會新增', async () => {
    render(SidebarGroups);
    await fireEvent.click(screen.getByRole('button', { name: '新增群組' }));
    await fireEvent.blur(screen.getByRole('textbox', { name: '新增群組' }));
    await waitFor(() => expect(screen.queryByRole('textbox')).toBeNull());
    expect(invoke).not.toHaveBeenCalledWith('create_case_group', expect.anything());
  });

  it('還沒有個案時不顯示新增群組', () => {
    render(SidebarGroups, { canAddGroup: false });
    expect(screen.queryByRole('button', { name: '新增群組' })).toBeNull();
  });

  it('重新命名群組', async () => {
    render(SidebarGroups);
    await fireEvent.click(screen.getByRole('button', { name: '「週六個案」的更多操作' }));
    await fireEvent.click(screen.getByRole('menuitem', { name: '重新命名' }));
    const input = screen.getByRole('textbox', { name: '重新命名群組「週六個案」' });
    expect(input).toHaveValue('週六個案');
    await fireEvent.input(input, { target: { value: '週末個案' } });
    await fireEvent.keyDown(input, { key: 'Enter' });
    await waitFor(() => expect(groupNames()).toContain('週末個案'));
  });

  it('上移與下移調整群組順序，最前與最後不顯示多餘的選項', async () => {
    render(SidebarGroups);
    await fireEvent.click(screen.getByRole('button', { name: '「週六個案」的更多操作' }));
    expect(screen.queryByRole('menuitem', { name: '上移' })).toBeNull();
    await fireEvent.click(screen.getByRole('menuitem', { name: '下移' }));
    await waitFor(() => expect(groupNames()).toEqual(['督導討論', '週六個案', '空的群組']));
    expect(invoke).toHaveBeenCalledWith('reorder_case_groups', { groupIds: [2, 1, 3] });

    await fireEvent.click(screen.getByRole('button', { name: '「空的群組」的更多操作' }));
    expect(screen.queryByRole('menuitem', { name: '下移' })).toBeNull();
  });

  it('刪除群組前先確認', async () => {
    render(SidebarGroups);
    await fireEvent.click(screen.getByRole('button', { name: '「空的群組」的更多操作' }));
    await fireEvent.click(screen.getByRole('menuitem', { name: '刪除群組' }));
    const dialog = await screen.findByRole('alertdialog', { hidden: true });
    expect(dialog).toHaveTextContent('刪除群組「空的群組」？');
    expect(dialog).toHaveTextContent('群組內的個案與紀錄不受影響。');
    expect(groupNames()).toHaveLength(3);
    await fireEvent.click(within(dialog).getByRole('button', { name: '刪除群組', hidden: true }));
    await waitFor(() => expect(groupNames()).toEqual(['週六個案', '督導討論']));
  });

  it('只有一個群組時不顯示拖曳的握把', async () => {
    data.groups = data.groups.slice(0, 1);
    await loadSidebar();
    render(SidebarGroups);
    expect(screen.queryByRole('button', { name: '拖曳排序' })).toBeNull();
  });
});

describe('SidebarGroups 依設定頁「側欄」顯示', () => {
  /** 側欄上區塊標題與群組標題的先後 */
  function headings() {
    return screen
      .getAllByRole('button')
      .filter((button) => button.classList.contains('grp'))
      .map((button) => button.textContent?.replace(/\d+$/, '').trim());
  }

  it('照設定的順序排列區塊', () => {
    sidebarSettings.order = ['recent', 'group:2', 'pinned', 'group:1', 'group:3'];
    render(SidebarGroups);
    expect(headings()).toEqual(['最近開啟', '週六個案', '釘選', '督導討論', '空的群組']);
  });

  it('關閉的區塊不顯示', () => {
    sidebarSettings.hidden = ['recent', 'group:1'];
    render(SidebarGroups);
    expect(headings()).toEqual(['釘選', '督導討論', '空的群組']);
    expect(screen.queryByRole('link', { name: '最近1' })).toBeNull();
  });

  it('最近開啟的筆數', () => {
    sidebarSettings.recentCount = 3;
    render(SidebarGroups);
    expect(screen.getByRole('link', { name: '最近3' })).toBeInTheDocument();
    expect(screen.queryByRole('link', { name: '最近4' })).toBeNull();
  });

  it('個案名稱可改為個案代號，或姓名與代號', async () => {
    sidebarSettings.names = 'code';
    const view = render(SidebarGroups);
    // 釘選與最近開啟各一
    expect(screen.getAllByRole('link', { name: '115001' })).toHaveLength(2);
    expect(screen.queryByText('測試甲')).toBeNull();

    sidebarSettings.names = 'both';
    await waitFor(() =>
      expect(screen.getByRole('link', { name: '測試甲 115001' })).toBeInTheDocument()
    );
    view.unmount();
  });

  it('關閉部分群組時，上移與下移只看顯示的群組', async () => {
    sidebarSettings.hidden = ['group:2'];
    render(SidebarGroups);
    await fireEvent.click(screen.getByRole('button', { name: '「週六個案」的更多操作' }));
    const menu = screen.getByRole('menu');
    expect(within(menu).queryByRole('menuitem', { name: '上移' })).toBeNull();
    await fireEvent.click(within(menu).getByRole('menuitem', { name: '下移' }));
    // 關閉的「督導討論」留在原本的位置
    await waitFor(() => expect(groupNames()).toEqual(['督導討論', '空的群組', '週六個案']));
  });
});

describe('moveTo', () => {
  it('把項目移到指定的位置', () => {
    expect(moveTo([1, 2, 3], 3, 0)).toEqual([3, 1, 2]);
    expect(moveTo([1, 2, 3], 1, 2)).toEqual([2, 3, 1]);
    expect(moveTo([1, 2, 3], 2, 1)).toEqual([1, 2, 3]);
  });

  it('超出範圍的位置收回頭尾', () => {
    expect(moveTo([1, 2, 3], 2, -1)).toEqual([2, 1, 3]);
    expect(moveTo([1, 2, 3], 2, 9)).toEqual([1, 3, 2]);
  });
});

describe('groupErrorText', () => {
  it('把代碼換成文字', () => {
    expect(groupErrorText('GROUP_NAME_EMPTY')).toBe('請輸入群組名稱。');
    expect(groupErrorText('GROUP_NAME_TOO_LONG')).toBe('群組名稱最多 30 個字。');
    expect(groupErrorText('NOT_SIGNED_IN')).toBe('資料庫已關閉，請重新登入。');
  });
});
