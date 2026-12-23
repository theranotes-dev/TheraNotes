import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

import {
  DEFAULT_SIDEBAR_SETTINGS,
  loadSidebar,
  sidebar,
  sidebarSettings,
  type SidebarData
} from '#lib/shell/sidebarData.svelte.ts';
import SidebarSettings from './SidebarSettings.svelte';

const person = (id: number, name: string) => ({
  id,
  name,
  client_id: `11500${id}`,
  case_status: '晤談中'
});

let data: SidebarData;
let failSave = false;

beforeEach(async () => {
  failSave = false;
  Object.assign(sidebarSettings, { ...DEFAULT_SIDEBAR_SETTINGS, order: [], hidden: [] });
  data = {
    pinned: [person(1, '測試甲'), person(2, '測試乙')],
    groups: [
      { id: 1, name: '週六個案', is_collapsed: false, members: [person(2, '測試乙')] },
      { id: 2, name: '督導討論', is_collapsed: false, members: [] }
    ],
    recent: [person(3, '測試丙')]
  };
  invoke.mockReset();
  invoke.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
    switch (command) {
      case 'sidebar_data':
        return structuredClone(data);
      case 'save_sidebar_preferences':
        if (failSave) throw 'NOT_SIGNED_IN';
        return args.preferences;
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
  invoke.mockClear();
});

/** 最後一次存入的側欄設定 */
function saved() {
  const calls = invoke.mock.calls.filter(([command]) => command === 'save_sidebar_preferences');
  return (calls.at(-1)?.[1] as { preferences: typeof sidebarSettings }).preferences;
}

/** 區塊清單上的名稱，由上而下 */
function blockNames() {
  return [...document.querySelectorAll('[data-block] .name')].map((name) => name.textContent);
}

const pressed = (name: string) => screen.getByRole('button', { name }).getAttribute('aria-pressed');

describe('設定「側欄」', () => {
  it('照畫布 A17 列出區塊、人數與各項設定', () => {
    render(SidebarSettings);
    expect(screen.getByRole('heading', { name: '側欄區塊' })).toBeInTheDocument();
    expect(screen.getByText('拖曳可調整上下順序，關閉的區塊不會顯示於側欄。')).toBeInTheDocument();
    expect(blockNames()).toEqual(['釘選', '週六個案', '督導討論', '最近開啟']);
    expect(screen.getByText('2 位個案')).toBeInTheDocument();
    // 畫面上是全形空白，比對時會換成一般空白
    expect(screen.getByText('自訂群組 · 1 位個案')).toBeInTheDocument();
    expect(screen.getByText('自訂群組 · 0 位個案')).toBeInTheDocument();
    expect(screen.getByText('自動記錄')).toBeInTheDocument();
    expect(screen.getByRole('checkbox', { name: '顯示釘選' })).toBeChecked();
    expect(screen.getByRole('checkbox', { name: '顯示最近開啟' })).toBeChecked();

    expect(screen.getByRole('heading', { name: '最近開啟' })).toBeInTheDocument();
    expect(pressed('5')).toBe('true');
    expect(screen.getByText('選擇「個案代號」可避免旁人看見姓名。')).toBeInTheDocument();
    expect(pressed('姓名')).toBe('true');
    expect(screen.getByRole('checkbox', { name: /側欄顯示待辦數量/ })).toBeChecked();
    // 程式還沒有鎖定功能，不放「鎖定程式時清除最近開啟」
    expect(screen.queryByText('鎖定程式時清除最近開啟')).toBeNull();
  });

  it('關閉區塊', async () => {
    render(SidebarSettings);
    await fireEvent.click(screen.getByRole('checkbox', { name: '顯示最近開啟' }));
    await waitFor(() => expect(sidebarSettings.hidden).toEqual(['recent']));
    expect(saved().hidden).toEqual(['recent']);

    await fireEvent.click(screen.getByRole('checkbox', { name: '顯示最近開啟' }));
    await waitFor(() => expect(sidebarSettings.hidden).toEqual([]));
  });

  it('最近開啟的筆數、名稱的顯示方式與數字', async () => {
    render(SidebarSettings);
    await fireEvent.click(screen.getByRole('button', { name: '3' }));
    await waitFor(() => expect(pressed('3')).toBe('true'));
    expect(saved().recentCount).toBe(3);

    await fireEvent.click(screen.getByRole('button', { name: '個案代號' }));
    await waitFor(() => expect(pressed('個案代號')).toBe('true'));
    expect(saved().names).toBe('code');

    await fireEvent.click(screen.getByRole('checkbox', { name: /側欄顯示待辦數量/ }));
    await waitFor(() => expect(sidebarSettings.showCounts).toBe(false));
  });

  it('用上下鍵調整區塊順序；只移動釘選時群組的先後不變', async () => {
    render(SidebarSettings);
    const pinned = screen.getByRole('button', { name: '調整「釘選」的順序' });
    await fireEvent.keyDown(pinned, { key: 'ArrowDown' });
    await waitFor(() => expect(blockNames()).toEqual(['週六個案', '釘選', '督導討論', '最近開啟']));
    expect(saved().order).toEqual(['group:1', 'pinned', 'group:2', 'recent']);
    // 報讀軟體會念出新的位置；握把的說明有方向鍵的用法
    await waitFor(() =>
      expect(screen.getByRole('status')).toHaveTextContent('「釘選」已移至第 2 個，共 4 個。')
    );
    expect(screen.getByRole('button', { name: '調整「釘選」的順序' })).toHaveAccessibleDescription(
      '可用上下方向鍵調整順序。'
    );
    expect(invoke).not.toHaveBeenCalledWith('reorder_case_groups', expect.anything());
    // 焦點留在移動的握把上
    await waitFor(() =>
      expect(document.activeElement).toBe(
        screen.getByRole('button', { name: '調整「釘選」的順序' })
      )
    );
  });

  it('群組換了先後時，側欄的群組順序也一起存入', async () => {
    render(SidebarSettings);
    await fireEvent.keyDown(screen.getByRole('button', { name: '調整「週六個案」的順序' }), {
      key: 'ArrowDown'
    });
    await waitFor(() => expect(sidebar.groups.map((group) => group.id)).toEqual([2, 1]));
    expect(invoke).toHaveBeenCalledWith('reorder_case_groups', { groupIds: [2, 1] });
    expect(saved().order).toEqual(['pinned', 'group:2', 'group:1', 'recent']);
    expect(blockNames()).toEqual(['釘選', '督導討論', '週六個案', '最近開啟']);
  });

  it('最上面按上鍵不會移動', async () => {
    render(SidebarSettings);
    await fireEvent.keyDown(screen.getByRole('button', { name: '調整「釘選」的順序' }), {
      key: 'ArrowUp'
    });
    expect(invoke).not.toHaveBeenCalled();
  });

  it('存不了時在上方說明，設定不變', async () => {
    failSave = true;
    render(SidebarSettings);
    await fireEvent.click(screen.getByRole('button', { name: '8' }));
    const alert = await screen.findByRole('alert');
    expect(within(alert).getByText('資料庫已關閉，請重新登入。')).toBeInTheDocument();
    expect(sidebarSettings.recentCount).toBe(5);
    expect(pressed('5')).toBe('true');

    // 開關撥回原本的位置
    const recent = screen.getByRole('checkbox', { name: '顯示最近開啟' });
    await fireEvent.click(recent);
    await waitFor(() => expect(recent).toBeChecked());
    const counts = screen.getByRole('checkbox', { name: /側欄顯示待辦數量/ });
    await fireEvent.click(counts);
    await waitFor(() => expect(counts).toBeChecked());
  });
});
