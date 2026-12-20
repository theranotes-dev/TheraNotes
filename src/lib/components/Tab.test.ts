import { fireEvent, render, screen } from '@testing-library/svelte';
import { get } from 'svelte/store';
import { describe, expect, it } from 'vitest';
import Tab from './Tab.svelte';
import { tabStore } from '#lib/stores/tabStore.ts';
import type { Case } from '#lib/types.ts';

// 元件的測試範例：把元件畫到 jsdom，再像使用者一樣找文字、按按鈕。
// 測試資料一律使用假資料。
describe('Tab', () => {
  it('顯示分頁名稱；個案總覽沒有關閉鈕', () => {
    render(Tab, { tab: { id: 'overview', label: '個案總覽', type: 'overview' }, isActive: true });

    expect(screen.getByText('個案總覽')).toBeInTheDocument();
    expect(screen.queryByTitle('關閉分頁')).not.toBeInTheDocument();
  });

  it('按關閉鈕會關掉該分頁並回到前一個', async () => {
    tabStore.openCaseTab({ id: 7, name: '測試個案' } as Case);
    const tab = get(tabStore).tabs.find((t) => t.id === 'case-7')!;
    render(Tab, { tab, isActive: true });

    await fireEvent.click(screen.getByTitle('關閉分頁'));

    const state = get(tabStore);
    expect(state.tabs.map((t) => t.id)).toEqual(['overview']);
    expect(state.activeTabId).toBe('overview');
  });
});
