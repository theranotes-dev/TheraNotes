import { fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import ColumnResizer from './ColumnResizer.svelte';
import { columnCss, COLUMNS, columnWidth, setColumnWidth } from './columnWidths.svelte.ts';

const saved = () => JSON.parse(localStorage.getItem('theranotes.columnWidths') ?? '{}');
const handle = () => screen.getByRole('separator', { name: '調整寬度' });
let rowWidth = 1400;

/** 側欄與內容排成一列：放進假的寬度，因為測試環境不排版 */
function setup(column: 'sidebar' | 'calendarSide' = 'sidebar') {
  const row = document.createElement('div');
  const side = document.createElement('div');
  const slot = document.createElement('div');
  Object.defineProperty(row, 'clientWidth', { get: () => rowWidth });
  side.getBoundingClientRect = () => new DOMRect(0, 0, columnWidth(column), 600);
  document.body.append(row);
  row.append(...(column === 'sidebar' ? [side, slot] : [slot, side]));
  render(ColumnResizer, { target: slot, props: { column, label: '調整寬度' } });
  // 把手與欄位要是同一列的相鄰元素
  slot.replaceWith(handle());
}
async function drag(from: number, to: number, finish: 'up' | 'escape' = 'up') {
  await fireEvent.pointerDown(handle(), { button: 0, pointerId: 1, clientX: from });
  await fireEvent.pointerMove(window, { pointerId: 1, clientX: to });
  if (finish === 'escape') await fireEvent.keyDown(window, { key: 'Escape' });
  else await fireEvent.pointerUp(window, { pointerId: 1, clientX: to });
}

beforeEach(() => {
  rowWidth = 1400;
  vi.stubGlobal('innerWidth', 1400);
  window.dispatchEvent(new Event('resize'));
});
afterEach(() => {
  for (const name of Object.keys(COLUMNS) as (keyof typeof COLUMNS)[]) {
    setColumnWidth(name, COLUMNS[name].usual);
  }
  localStorage.clear();
  document.body.replaceChildren();
  vi.unstubAllGlobals();
});

describe('拖曳調整欄位寬度', () => {
  it('左邊的欄位往右拖變寬，放開後記住', async () => {
    setup();
    await drag(220, 280);
    expect(columnWidth('sidebar')).toBe(280);
    expect(handle()).toHaveAttribute('aria-valuenow', '280');
    expect(saved()).toEqual({ sidebar: 280 });
    expect(columnCss('sidebar')).toBe('min(280px, max(220px, 100% - 800px))');
  });

  it('右邊的欄位往左拖變寬', async () => {
    setup('calendarSide');
    await drag(1000, 960);
    expect(columnWidth('calendarSide')).toBe(320);
  });

  it('放在欄位裡面時，調整的是外層的欄位', async () => {
    const row = document.createElement('div');
    const side = document.createElement('div');
    Object.defineProperty(row, 'clientWidth', { get: () => 900 });
    side.getBoundingClientRect = () => new DOMRect(0, 0, columnWidth('summary'), 600);
    row.append(side);
    document.body.append(row);
    render(ColumnResizer, {
      target: side,
      props: { column: 'summary', label: '調整寬度', gap: 24 }
    });
    await drag(500, 440);
    expect(columnWidth('summary')).toBe(380);
  });

  it('有最窄與最寬；視窗較窄時不會擠到其他內容', async () => {
    setup();
    await drag(220, 20);
    expect(columnWidth('sidebar')).toBe(COLUMNS.sidebar.min);
    await drag(200, 900);
    expect(columnWidth('sidebar')).toBe(COLUMNS.sidebar.max);
    rowWidth = 1050;
    await drag(360, 340);
    expect(columnWidth('sidebar')).toBe(250);
  });

  it('按 Esc 取消，回到原本的寬度', async () => {
    setup();
    await drag(220, 300, 'escape');
    expect(columnWidth('sidebar')).toBe(220);
    expect(saved()).toEqual({});
  });

  it('點兩下恢復原本的寬度', async () => {
    setup();
    await drag(220, 300);
    await fireEvent.dblClick(handle());
    expect(columnWidth('sidebar')).toBe(220);
    expect(saved()).toEqual({});
  });

  it('可以用左右鍵、Home 與 End 調整', async () => {
    setup();
    handle().focus();
    await fireEvent.keyDown(handle(), { key: 'ArrowRight' });
    expect(columnWidth('sidebar')).toBe(236);
    await fireEvent.keyDown(handle(), { key: 'ArrowLeft' });
    expect(columnWidth('sidebar')).toBe(220);
    await fireEvent.keyDown(handle(), { key: 'End' });
    expect(columnWidth('sidebar')).toBe(COLUMNS.sidebar.max);
    await fireEvent.keyDown(handle(), { key: 'Home' });
    expect(saved()).toEqual({ sidebar: COLUMNS.sidebar.min });
  });

  it('一次只顯示一欄的寬度下沒有把手', () => {
    vi.stubGlobal('innerWidth', 1000);
    window.dispatchEvent(new Event('resize'));
    render(ColumnResizer, { column: 'clientList', label: '調整寬度' });
    expect(screen.queryByRole('separator')).toBeNull();
  });

  it('記住的內容不正確時用原本的寬度', async () => {
    localStorage.setItem(
      'theranotes.columnWidths',
      JSON.stringify({ sidebar: 5000, clientList: 'x', other: 300 })
    );
    vi.resetModules();
    const fresh = await import('./columnWidths.svelte.ts');
    expect(fresh.columnWidth('sidebar')).toBe(COLUMNS.sidebar.max);
    expect(fresh.columnWidth('clientList')).toBe(COLUMNS.clientList.usual);
  });
});
