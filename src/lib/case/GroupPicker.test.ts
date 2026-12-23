import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

import { loadSidebar, type SidebarData } from '#lib/shell/sidebarData.svelte.ts';
import { toasts } from '#lib/ui/toast.svelte.ts';
import GroupPicker from './GroupPicker.svelte';

let data: SidebarData;
let failSave = false;

beforeEach(async () => {
  toasts.length = 0;
  failSave = false;
  data = {
    pinned: [],
    groups: [
      {
        id: 1,
        name: '週六個案',
        is_collapsed: false,
        members: [{ id: 7, name: '測試甲', client_id: '115007', case_status: '晤談中' }]
      },
      { id: 2, name: '督導討論', is_collapsed: false, members: [] }
    ],
    recent: []
  };
  invoke.mockReset();
  invoke.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
    switch (command) {
      case 'sidebar_data':
        return structuredClone(data);
      case 'create_case_group': {
        const name = String(args.name).trim();
        if (data.groups.some((group) => group.name === name)) throw 'GROUP_NAME_TAKEN';
        data.groups.push({ id: 3, name, is_collapsed: false, members: [] });
        return 3;
      }
      case 'set_case_groups':
        if (failSave) throw 'NOT_SIGNED_IN';
        return null;
      default:
        return null;
    }
  });
  await loadSidebar();
});

const box = (name: string) => screen.getByRole('checkbox', { name, hidden: true });

describe('GroupPicker', () => {
  it('開啟時勾選個案目前所屬的群組', () => {
    render(GroupPicker, { open: true, caseId: 7, name: '測試甲' });
    expect(screen.getByRole('dialog', { hidden: true })).toHaveTextContent('選擇「測試甲」的群組');
    expect(box('週六個案')).toBeChecked();
    expect(box('督導討論')).not.toBeChecked();
  });

  it('儲存勾選的結果', async () => {
    render(GroupPicker, { open: true, caseId: 7, name: '測試甲' });
    await fireEvent.click(box('督導討論'));
    await fireEvent.click(box('週六個案'));
    await fireEvent.click(screen.getByRole('button', { name: '儲存', hidden: true }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('set_case_groups', { caseId: 7, groupIds: [2] })
    );
    await waitFor(() => expect(toasts.map((toast) => toast.message)).toContain('已更新群組'));
  });

  it('可以順便新增群組，新增後自動勾選', async () => {
    render(GroupPicker, { open: true, caseId: 7, name: '測試甲' });
    const input = screen.getByRole('textbox', { name: '新增群組', hidden: true });
    await fireEvent.input(input, { target: { value: '學校轉介' } });
    await fireEvent.keyDown(input, { key: 'Enter', keyCode: 229 });
    expect(input).toHaveValue('學校轉介');
    await fireEvent.keyDown(input, { key: 'Enter' });
    await waitFor(() => expect(box('學校轉介')).toBeChecked());
    expect(input).toHaveValue('');
  });

  it('群組名稱重複或沒填時顯示說明', async () => {
    render(GroupPicker, { open: true, caseId: 7, name: '測試甲' });
    const add = screen.getByRole('button', { name: '新增群組', hidden: true });
    await fireEvent.click(add);
    expect(await screen.findByRole('alert', { hidden: true })).toHaveTextContent(
      '請輸入群組名稱。'
    );
    const input = screen.getByRole('textbox', { name: '新增群組', hidden: true });
    await fireEvent.input(input, { target: { value: '督導討論' } });
    await fireEvent.click(add);
    await waitFor(() =>
      expect(screen.getByRole('alert', { hidden: true })).toHaveTextContent('已有同名的群組。')
    );
  });

  it('還沒有群組時顯示說明', async () => {
    data.groups = [];
    await loadSidebar();
    render(GroupPicker, { open: true, caseId: 7, name: '測試甲' });
    expect(screen.getByText('尚未建立群組。')).toBeInTheDocument();
  });

  it('儲存失敗時留在視窗並顯示訊息', async () => {
    failSave = true;
    render(GroupPicker, { open: true, caseId: 7, name: '測試甲' });
    await fireEvent.click(screen.getByRole('button', { name: '儲存', hidden: true }));
    expect(await screen.findByText('無法儲存變更')).toBeInTheDocument();
    expect(toasts).toHaveLength(0);
  });
});
