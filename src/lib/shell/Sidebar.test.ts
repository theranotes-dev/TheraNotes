import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { tick } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

// 目前的頁面由測試指定
const page = vi.hoisted(() => ({
  route: { id: '/' as string | null },
  params: {} as Record<string, string>
}));
vi.mock('$app/state', () => ({ page }));

import { closeOver, dismissOver, isDocked, isOver, togglePane } from './panes.svelte.ts';
import Sidebar from './Sidebar.svelte';
import { sidebarSettings } from './sidebarData.svelte.ts';

beforeEach(() => {
  page.route.id = '/';
  page.params = {};
  sidebarSettings.showCounts = true;
});

describe('Sidebar', () => {
  it('照畫布 A0 列出項目與分組', () => {
    render(Sidebar);
    const nav = screen.getByRole('navigation', { name: '主導覽' });
    expect(nav).toBeInTheDocument();
    for (const name of ['今日', '個案', '行事曆', '備份與加密', '設定', '關於']) {
      expect(screen.getByRole('link', { name })).toBeInTheDocument();
    }
    expect(screen.getByText('系統')).toBeInTheDocument();
  });

  it('標出目前所在的頁面', () => {
    page.route.id = '/cases/[id=integer]';
    render(Sidebar);
    expect(screen.getByRole('link', { name: '個案' })).toHaveAttribute('aria-current', 'page');
    expect(screen.getByRole('link', { name: '今日' })).not.toHaveAttribute('aria-current');
  });

  it('設定頁的備份與加密只標側欄的備份與加密', () => {
    page.route.id = '/settings/[[section=settingsSection]]';
    page.params = { section: 'backup' };
    render(Sidebar);
    expect(screen.getByRole('link', { name: '備份與加密' })).toHaveAttribute(
      'aria-current',
      'page'
    );
    expect(screen.getByRole('link', { name: '設定' })).not.toHaveAttribute('aria-current');
  });

  it('有個案數量時顯示在個案旁', () => {
    render(Sidebar, { caseCount: 27 });
    expect(screen.getByRole('link', { name: '個案 27' })).toBeInTheDocument();
  });

  it('設定頁關掉數字時不顯示', () => {
    sidebarSettings.showCounts = false;
    render(Sidebar, { caseCount: 27 });
    expect(screen.getByRole('link', { name: '個案' })).toBeInTheDocument();
  });

  it('在關於頁時標示關於', () => {
    page.route.id = '/about';
    render(Sidebar);
    expect(screen.getByRole('link', { name: '關於' })).toHaveAttribute('aria-current', 'page');
  });

  it('最下方可以切換語言，選單立即改用該語言', async () => {
    render(Sidebar);
    expect(screen.getByRole('radio', { name: '繁中' })).toBeChecked();
    await fireEvent.click(screen.getByRole('radio', { name: 'EN' }));
    expect(screen.getByRole('link', { name: 'Today' })).toBeInTheDocument();
    expect(screen.getByRole('radio', { name: 'EN' })).toBeChecked();
    await fireEvent.click(screen.getByRole('radio', { name: '繁中' }));
    expect(screen.getByRole('link', { name: '今日' })).toBeInTheDocument();
  });
});

describe('收合側欄', () => {
  const rail = () => screen.queryByRole('link', { name: '今日' })?.getAttribute('title');
  const resize = (width: number) => {
    window.innerWidth = width;
    window.dispatchEvent(new Event('resize'));
    return tick();
  };
  afterEach(async () => {
    await resize(1400);
    closeOver();
    if (!isDocked('sidebar')) await togglePane('sidebar');
    localStorage.clear();
  });

  it('按收合只剩圖示，焦點移到展開的按鈕，狀態記在這台電腦', async () => {
    render(Sidebar, { caseCount: 27 });
    const collapse = screen.getByRole('button', { name: '收合側欄' });
    expect(collapse).toHaveAttribute('title', '收合側欄 Ctrl B');
    collapse.focus();
    await fireEvent.click(collapse);
    expect(rail()).toBe('今日');
    for (const name of ['個案', '行事曆', '備份與加密', '設定', '關於']) {
      expect(screen.getByRole('link', { name })).toHaveAttribute('title', name);
    }
    // 釘選、群組與語言切換不顯示
    expect(screen.queryByRole('radio', { name: 'EN' })).toBeNull();
    await waitFor(() => expect(screen.getByRole('button', { name: '展開側欄' })).toHaveFocus());
    expect(JSON.parse(localStorage.getItem('theranotes.collapsedPanes') ?? '')).toEqual([
      'sidebar'
    ]);

    await fireEvent.click(screen.getByRole('button', { name: '展開側欄' }));
    expect(rail()).toBeNull();
    expect(JSON.parse(localStorage.getItem('theranotes.collapsedPanes') ?? '')).toEqual([]);
  });

  it('視窗縮小時自動收合但不記錄，放大後恢復', async () => {
    render(Sidebar);
    await resize(1180);
    expect(rail()).toBe('今日');
    expect(localStorage.getItem('theranotes.collapsedPanes')).toBeNull();
    await resize(1181);
    expect(rail()).toBeNull();
  });

  it('視窗較窄時展開是蓋在內容上方，選了項目就收回', async () => {
    render(Sidebar);
    await resize(1000);
    await fireEvent.click(screen.getByRole('button', { name: '展開側欄' }));
    expect(isOver('sidebar')).toBe(true);
    expect(localStorage.getItem('theranotes.collapsedPanes')).toBeNull();
    expect(screen.getByRole('radio', { name: 'EN' })).toBeInTheDocument();
    await fireEvent.click(screen.getByText('關於', { selector: '.side span' }));
    expect(isOver('sidebar')).toBe(false);
  });

  it('按 Esc 收回時，焦點回到展開的按鈕', async () => {
    render(Sidebar);
    await resize(1000);
    screen.getByRole('button', { name: '展開側欄' }).focus();
    await fireEvent.click(screen.getByRole('button', { name: '展開側欄' }));
    await waitFor(() => expect(screen.getByRole('button', { name: '收合側欄' })).toHaveFocus());
    dismissOver();
    expect(isOver('sidebar')).toBe(false);
    await waitFor(() => expect(screen.getByRole('button', { name: '展開側欄' })).toHaveFocus());
  });
});
