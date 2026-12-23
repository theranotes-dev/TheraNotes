import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
const goto = vi.fn();
vi.mock('$app/navigation', () => ({ goto: (...args: unknown[]) => goto(...args) }));

import { sidebar } from '#lib/shell/sidebarData.svelte.ts';
import type { MenuAction, MenuContent } from '#lib/ui/menu.svelte.ts';
import { problems, toasts } from '#lib/ui/toast.svelte.ts';
import { caseMenu, changeStatus } from './caseActions.svelte.ts';

const item = { id: 1, name: '測試甲', client_id: 'T001', case_status: '晤談中' };

const labels = (menu: MenuContent) =>
  menu.items.map((entry) => (entry === 'separator' ? '—' : entry.label));
const find = (menu: MenuContent, label: string) =>
  menu.items.find((entry): entry is MenuAction => entry !== 'separator' && entry.label === label)!;

beforeEach(() => {
  invoke.mockReset();
  goto.mockReset();
  toasts.length = 0;
  problems.length = 0;
  sidebar.pinned = [];
  sidebar.recent = [];
  sidebar.groups = [
    { id: 1, name: '週六個案', is_collapsed: false, members: [item] },
    { id: 2, name: '督導討論', is_collapsed: false, members: [] }
  ];
});

describe('個案的右鍵選單', () => {
  it('內容與順序，不含刪除個案', () => {
    expect(labels(caseMenu(item))).toEqual([
      '開啟個案',
      '新增紀錄',
      '調整欄位',
      '—',
      '變更狀態',
      '釘選於側欄',
      '加入群組',
      '—',
      '匯出紀錄…',
      '複製個案代號'
    ]);
  });

  it('在群組裡開啟時可以從該群組移除，其他群組不變', async () => {
    sidebar.groups[1].members = [item];
    invoke.mockImplementation(async (command: string) =>
      command === 'sidebar_data' ? { pinned: [], groups: [], recent: [] } : null
    );
    await find(caseMenu(item, 1), '從「週六個案」移除').run?.();
    expect(invoke).toHaveBeenCalledWith('set_case_groups', { caseId: 1, groupIds: [2] });
    expect(toasts.at(-1)?.message).toBe('已從「週六個案」移除');
  });

  it('在群組或釘選裡開啟時可以上移、下移，最前與最後的不列出', async () => {
    const second = { ...item, id: 2, name: '測試乙' };
    sidebar.groups[0].members = [item, second];
    sidebar.pinned = [item, second];
    invoke.mockImplementation(async (command: string) =>
      command === 'sidebar_data' ? { pinned: [], groups: [], recent: [] } : []
    );
    expect(labels(caseMenu(item, 1))).toContain('下移');
    expect(labels(caseMenu(item, 1))).not.toContain('上移');
    expect(labels(caseMenu(second, 'pinned'))).toContain('上移');
    expect(labels(caseMenu(second, 'pinned'))).not.toContain('下移');

    await find(caseMenu(second, 1), '上移').run?.();
    expect(invoke).toHaveBeenCalledWith('arrange_sidebar_blocks', {
      blocks: [{ group_id: 1, case_ids: [2, 1] }]
    });
    expect(toasts.at(-1)?.message).toBe('已調整順序');
  });

  it('加入群組的下一層列出所有群組，已加入的打勾', () => {
    const groups = find(caseMenu(item), '加入群組').items!;
    expect(groups).toMatchObject([
      { label: '週六個案', checked: true },
      { label: '督導討論', checked: false },
      'separator',
      { label: '新增群組…' }
    ]);
  });

  it('變更狀態失敗時說明，不顯示成功', async () => {
    invoke.mockRejectedValue('database is locked');
    await changeStatus(item, '結案');
    expect(problems.map((problem) => problem.title)).toEqual(['無法變更個案狀態']);
    expect(toasts).toHaveLength(0);
  });

  it('沿用先前的結案日期時，訊息寫出日期', async () => {
    const closed = (status: string) => ({ status, close_date: '2026-06-30' });
    invoke.mockResolvedValue({ before: closed('晤談中'), after: closed('結案') });
    await changeStatus(item, '結案');
    expect(toasts.at(-1)?.message).toBe('測試甲 的狀態已改為結案，結案日期為 2026-06-30');
  });

  it('選目前的狀態時不做任何事', async () => {
    await changeStatus(item, '晤談中');
    expect(invoke).not.toHaveBeenCalled();
  });
});
