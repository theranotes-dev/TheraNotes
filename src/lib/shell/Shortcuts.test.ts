import { cleanup, fireEvent, render, screen, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const route = vi.hoisted(() => ({
  id: '/' as string | null,
  params: {} as Record<string, string>
}));
vi.mock('$app/state', () => ({
  page: {
    get route() {
      return { id: route.id };
    },
    get params() {
      return route.params;
    }
  }
}));
const go = vi.hoisted(() => ({
  focusCaseSearch: vi.fn(),
  goToCalendar: vi.fn(),
  goToCases: vi.fn(),
  goToToday: vi.fn(),
  newRecord: vi.fn(),
  startNewCase: vi.fn()
}));
vi.mock('#lib/navigation.ts', () => go);

import { isAuthenticated } from '#lib/stores/authStore.ts';
import { tour } from '#lib/tour/tour.svelte.ts';
import { isDocked } from './panes.svelte.ts';
import { search } from './search.svelte.ts';
import Shortcuts from './Shortcuts.svelte';

const alt = (key: string, options = {}) =>
  fireEvent.keyDown(window, { key, altKey: true, ...options });
const help = () => screen.queryByRole('dialog', { name: '快捷鍵' });

beforeEach(() => {
  vi.clearAllMocks();
  route.id = '/';
  route.params = {};
  search.open = false;
  isAuthenticated.set(true);
  render(Shortcuts);
});

describe('快捷鍵', () => {
  it('切換到各頁、新增個案與搜尋', async () => {
    await alt('1');
    await alt('2');
    await alt('3');
    await alt('n');
    await alt('f');
    await fireEvent.keyDown(window, { key: 'f', ctrlKey: true });
    expect(go.goToToday).toHaveBeenCalledOnce();
    expect(go.goToCases).toHaveBeenCalledOnce();
    expect(go.goToCalendar).toHaveBeenCalledOnce();
    expect(go.startNewCase).toHaveBeenCalledOnce();
    expect(go.focusCaseSearch).toHaveBeenCalledOnce();
    expect(search.open).toBe(true);
  });

  it('收合側欄隨時可用；個案清單只有開著個案時才收合', async () => {
    const ctrlB = (shiftKey = false) =>
      fireEvent.keyDown(window, { key: shiftKey ? 'B' : 'b', ctrlKey: true, shiftKey });
    await ctrlB();
    expect(isDocked('sidebar')).toBe(false);
    await ctrlB();
    expect(isDocked('sidebar')).toBe(true);
    route.id = '/cases';
    await ctrlB(true);
    expect(isDocked('clientList')).toBe(true);
    route.id = '/cases/[id=integer]';
    await ctrlB(true);
    expect(isDocked('clientList')).toBe(false);
    await ctrlB(true);
    expect(isDocked('clientList')).toBe(true);
  });

  it('按住不放只算一次', async () => {
    await alt('n');
    await alt('n', { repeat: true });
    expect(go.startNewCase).toHaveBeenCalledOnce();
  });

  it('登入前不換頁，也不讓瀏覽器自己處理', async () => {
    isAuthenticated.set(false);
    // fireEvent 回傳 false 表示預設動作已取消
    expect(await fireEvent.keyDown(window, { key: 's', ctrlKey: true })).toBe(false);
    expect(await alt('1')).toBe(false);
    expect(go.goToToday).not.toHaveBeenCalled();
  });

  it('對話框開著時不觸發背景的功能', async () => {
    const dialog = document.createElement('dialog');
    dialog.setAttribute('open', '');
    document.body.append(dialog);
    await alt('n');
    await fireEvent.keyDown(window, { key: 'F1' });
    expect(go.startNewCase).not.toHaveBeenCalled();
    expect(help()).toBeNull();
    dialog.remove();
  });
});

describe('Alt R 新增紀錄', () => {
  it('開著個案時直接開始寫', async () => {
    route.id = '/cases/[id=integer]';
    route.params = { id: '7' };
    await alt('r');
    expect(go.newRecord).toHaveBeenCalledWith(7);
  });

  it.each([
    '/cases/[id=integer]/records/[record=integer]',
    '/cases/[id=integer]/records/new',
    '/cases/new'
  ])('正在寫紀錄或填寫個案資料時不離開：%s', async (id) => {
    route.id = id;
    route.params = { id: '7' };
    await alt('r');
    expect(go.newRecord).not.toHaveBeenCalled();
    expect(go.focusCaseSearch).not.toHaveBeenCalled();
  });

  it('沒有選擇個案時先到個案清單', async () => {
    await alt('r');
    expect(go.newRecord).not.toHaveBeenCalled();
    expect(go.focusCaseSearch).toHaveBeenCalledOnce();
  });
});

describe('F1 說明', () => {
  it('按 F1 開啟，再按一次關閉', async () => {
    await fireEvent.keyDown(window, { key: 'F1' });
    const dialog = help()!;
    expect(within(dialog).getByText('新增紀錄').nextElementSibling?.textContent).toMatch(/Alt\s*R/);
    // 沒有鎖定功能，不可列出
    expect(within(dialog).queryByText('鎖定程式')).toBeNull();
    await fireEvent.keyDown(window, { key: 'F1' });
    expect(help()).toBeNull();
  });

  it('登入前也能看', async () => {
    isAuthenticated.set(false);
    await fireEvent.keyDown(window, { key: '/', ctrlKey: true });
    expect(help()).not.toBeNull();
    expect(screen.queryByRole('button', { name: '觀看導覽' })).toBeNull();
  });

  it('可以從這裡觀看導覽，正在填寫表單時不提供', async () => {
    // 測試裡的 page 不會通知元件路由變了，所以換頁後重新產生
    cleanup();
    route.id = '/cases/new';
    render(Shortcuts);
    await fireEvent.keyDown(window, { key: 'F1' });
    expect(help()).not.toBeNull();
    expect(screen.queryByRole('button', { name: '觀看導覽' })).toBeNull();

    cleanup();
    route.id = '/calendar';
    render(Shortcuts);
    await fireEvent.keyDown(window, { key: 'F1' });
    await fireEvent.click(screen.getByRole('button', { name: '觀看導覽' }));
    expect(help()).toBeNull();
    expect(tour.open).toBe(true);
    tour.open = false;
  });
});
