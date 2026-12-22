import { fireEvent, render, screen } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

// 目前的頁面由測試指定
const page = vi.hoisted(() => ({
  route: { id: '/' as string | null },
  params: {} as Record<string, string>
}));
vi.mock('$app/state', () => ({ page }));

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
    for (const name of ['今日', '個案', '行事曆', '備份與加密', '設定']) {
      expect(screen.getByRole('link', { name })).toBeInTheDocument();
    }
    expect(screen.getByRole('button', { name: '關於' })).toBeInTheDocument();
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

  it('按關於會通知外框開啟關於', async () => {
    const onabout = vi.fn();
    render(Sidebar, { onabout });
    await fireEvent.click(screen.getByRole('button', { name: '關於' }));
    expect(onabout).toHaveBeenCalledOnce();
  });
});
