import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
const goto = vi.fn();
vi.mock('$app/navigation', () => ({ goto: (...args: unknown[]) => goto(...args) }));

import { search } from '#lib/shell/search.svelte.ts';
import type { Case } from '#lib/types.ts';
import MenuHost from '#lib/ui/MenuHost.svelte';
import ClientList from './ClientList.svelte';

function makeCase(id: number, name: string, fields: Partial<Case> = {}): Case {
  return {
    id,
    client_id: `11500${id}`,
    name,
    identifier_no: '',
    case_status: '晤談中',
    risk_level: '低',
    case_open_date: '2026-11-01',
    recurr_day_of_week: null,
    recurr_start_time: null,
    is_flexible_time: 0,
    case_tags: null,
    created_at: `2026-11-0${id} 10:00:00`,
    ...fields
  } as Case;
}

let cases: Case[];
let fail = false;

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] });
  // 2026-12-21（週一）10:00
  vi.setSystemTime(new Date(2026, 11, 21, 10, 0));
  localStorage.clear();
  fail = false;
  cases = [
    makeCase(1, '測試甲', { recurr_day_of_week: 4, recurr_start_time: '19:00', risk_level: '高' }),
    // 今天才開案，之前的週一不算待補
    makeCase(2, '測試乙', {
      recurr_day_of_week: 1,
      recurr_start_time: '11:00',
      case_open_date: '2026-12-21'
    }),
    makeCase(3, '測試丙', { is_flexible_time: 1, risk_level: '中' }),
    makeCase(4, '測試丁', { case_status: '結案', case_tags: '#睡眠' }),
    // 上週五有固定時段、沒有紀錄：待補
    makeCase(5, '測試戊', { recurr_day_of_week: 5, recurr_start_time: '10:00' })
  ];
  invoke.mockReset();
  goto.mockReset();
  invoke.mockImplementation(async (command: string) => {
    if (fail) throw 'NOT_SIGNED_IN';
    switch (command) {
      case 'list_cases':
        return cases;
      case 'list_appointments_by_date_range':
        return [];
      case 'today_data':
        return { sessions: [], counts_before_today: [], dismissals: [] };
      case 'get_schedule_preferences':
        return { pendingDays: 14, sessionMinutes: 50 };
      default:
        return null;
    }
  });
});

async function ready() {
  await waitFor(() => expect(screen.getAllByRole('link').length).toBeGreaterThan(0));
}

function names() {
  return screen.getAllByRole('link').map((link) => within(link).getByText(/^測試/).textContent);
}

describe('ClientList', () => {
  it('開啟的個案不在目前的狀態時切換過去，之後不再干涉使用者的選擇', async () => {
    const view = render(ClientList, { activeId: 4 });
    await waitFor(() => expect(names()).toEqual(['測試丁']));
    expect(screen.getByRole('link', { current: true })).toHaveTextContent('測試丁');

    await fireEvent.click(screen.getByRole('button', { name: '結案 1' }));
    await fireEvent.click(screen.getByRole('button', { name: '晤談中 4' }));
    expect(names()).not.toContain('測試丁');

    // 狀態相同的個案不改篩選
    await view.rerender({ activeId: 1 });
    expect(names()).toHaveLength(4);
  });

  it('預設只列晤談中的個案，依下次晤談排序', async () => {
    render(ClientList);
    await ready();
    expect(names()).toEqual(['測試乙', '測試甲', '測試戊', '測試丙']);
    expect(screen.getByText('4 位')).toBeTruthy();
    expect(screen.getByRole('button', { name: '晤談中 4' }).getAttribute('aria-pressed')).toBe(
      'true'
    );
    expect(screen.getByRole('button', { name: '結案 1' }).getAttribute('aria-pressed')).toBe(
      'false'
    );
  });

  it('顯示下次晤談、時間不固定、危機程度與待補紀錄', async () => {
    render(ClientList);
    await ready();
    const row = (name: string) => screen.getByText(name).closest('a') as HTMLElement;
    expect(within(row('測試乙')).getByText('今天 11:00')).toBeTruthy();
    expect(within(row('測試甲')).getByText('週四 19:00')).toBeTruthy();
    expect(within(row('測試甲')).getByText('危機 高')).toBeTruthy();
    expect(within(row('測試丙')).getByText('時間不固定')).toBeTruthy();
    expect(within(row('測試丙')).getByText('危機 中')).toBeTruthy();
    expect(within(row('測試戊')).getByText('待補紀錄')).toBeTruthy();
    expect(within(row('測試乙')).queryByText('待補紀錄')).toBeNull();
  });

  it('按狀態可以加選或取消', async () => {
    render(ClientList);
    await ready();
    await fireEvent.click(screen.getByRole('button', { name: '結案 1' }));
    expect(names()).toContain('測試丁');
    expect(screen.getByText('5 位')).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: '晤談中 4' }));
    expect(names()).toEqual(['測試丁']);
  });

  it('搜尋時找全部個案，按 Enter 開啟第一位', async () => {
    render(ClientList);
    await ready();
    const search = screen.getByRole('searchbox', { name: '搜尋個案' });
    await fireEvent.input(search, { target: { value: '#睡眠' } });
    expect(names()).toEqual(['測試丁']);
    expect(screen.getByText('搜尋全部個案')).toBeTruthy();
    await fireEvent.keyDown(search, { key: 'Enter', keyCode: 229 });
    expect(goto).not.toHaveBeenCalled();
    await fireEvent.keyDown(search, { key: 'Enter' });
    expect(goto).toHaveBeenCalledWith(expect.stringMatching(/cases\/4$/));
  });

  it('搜尋框有焦點時列出常用標籤，點選後搜尋該標籤', async () => {
    cases[0].case_tags = '#睡眠 #家庭';
    cases[1].case_tags = '#睡眠';
    render(ClientList);
    await ready();
    expect(screen.queryByRole('group', { name: '常用標籤' })).toBeNull();
    const search = screen.getByRole('searchbox', { name: '搜尋個案' });
    await fireEvent.focusIn(search);
    const row = screen.getByRole('group', { name: '常用標籤' });
    expect(
      within(row)
        .getAllByRole('button')
        .map((button) => button.textContent)
    ).toEqual(['#睡眠', '#家庭']);
    await fireEvent.click(within(row).getByRole('button', { name: '#家庭' }));
    expect(search).toHaveValue('#家庭');
    expect(names()).toEqual(['測試甲']);
    await fireEvent.focusOut(search, { relatedTarget: document.body });
    expect(screen.queryByRole('group', { name: '常用標籤' })).toBeNull();
  });

  it('找不到時顯示說明', async () => {
    render(ClientList);
    await ready();
    await fireEvent.input(screen.getByRole('searchbox'), { target: { value: '不存在' } });
    expect(screen.getByText('沒有符合的個案。')).toBeTruthy();
    expect(screen.getByText('0 位')).toBeTruthy();
    // 這裡只找個案，紀錄內容改到 Ctrl F 的搜尋找
    await fireEvent.click(screen.getByRole('button', { name: '搜尋紀錄內容' }));
    expect(search).toMatchObject({ open: true, query: '不存在' });
  });

  it('排序方式會記住', async () => {
    render(ClientList);
    await ready();
    await fireEvent.change(screen.getByRole('combobox', { name: '排序方式' }), {
      target: { value: 'createdAt' }
    });
    expect(names()).toEqual(['測試戊', '測試丙', '測試乙', '測試甲']);
    expect(localStorage.getItem('theranotes.clientList.sort')).toBe('createdAt');
  });

  it('標示目前開啟的個案，並回報個案總數', async () => {
    const onloaded = vi.fn();
    render(ClientList, { activeId: 2, onloaded });
    await ready();
    expect(screen.getByText('測試乙').closest('a')?.getAttribute('aria-current')).toBe('true');
    expect(screen.getByText('測試甲').closest('a')?.getAttribute('aria-current')).toBeNull();
    expect(onloaded).toHaveBeenCalledWith(5);
  });

  it('個案有變動時重新讀取', async () => {
    render(ClientList);
    await ready();
    cases = [...cases, makeCase(6, '測試己')];
    window.dispatchEvent(new CustomEvent('cases-changed'));
    await waitFor(() => expect(names()).toContain('測試己'));
  });

  it('按新增個案開啟表單', async () => {
    render(ClientList);
    await ready();
    await fireEvent.click(screen.getByRole('button', { name: '新增個案' }));
    expect(goto).toHaveBeenCalledWith(expect.stringMatching(/cases\/new$/));
  });

  it('讀取失敗時顯示訊息，可以重新讀取', async () => {
    fail = true;
    render(ClientList);
    await waitFor(() => expect(screen.getByText('無法讀取個案清單')).toBeTruthy());
    fail = false;
    await fireEvent.click(screen.getByRole('button', { name: '重新讀取' }));
    await ready();
    expect(screen.queryByText('無法讀取個案清單')).toBeNull();
  });
});

describe('清單較窄時', () => {
  beforeEach(() => {
    vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(280);
  });
  afterEach(() => vi.restoreAllMocks());

  it('狀態收進選單，按鈕寫出目前的選擇與人數', async () => {
    render(MenuHost);
    render(ClientList);
    await ready();
    expect(screen.queryByRole('button', { name: '結案 1' })).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: '晤談中 4' }));
    const item = (name: string) => screen.getByRole('menuitemcheckbox', { name });
    expect(item('晤談中 4')).toHaveAttribute('aria-checked', 'true');
    await fireEvent.click(item('結案 1'));
    expect(names()).toContain('測試丁');
    // 排序仍可使用
    expect(screen.getByRole('combobox', { name: '排序方式' })).toBeInTheDocument();

    await fireEvent.click(screen.getByRole('button', { name: '晤談中、結案 5' }));
    await fireEvent.click(item('晤談中 4'));
    await fireEvent.click(screen.getByRole('button', { name: '結案 1' }));
    await fireEvent.click(item('結案 1'));
    expect(screen.getByRole('button', { name: '所有狀態 5' })).toBeInTheDocument();
    expect(names()).toHaveLength(5);
  });

  it('搜尋框用較短的提示，仍看得到個案代號', async () => {
    render(ClientList);
    await ready();
    expect(screen.getByRole('searchbox')).toHaveAttribute('placeholder', '搜尋個案');
    expect(screen.getByText('115001')).toBeInTheDocument();
  });
});

describe('收合按鈕', () => {
  it('只有開著個案時才有', async () => {
    const { rerender } = render(ClientList, { collapsible: false });
    await ready();
    expect(screen.queryByRole('button', { name: '收合個案清單' })).toBeNull();
    await rerender({ collapsible: true });
    expect(screen.getByRole('button', { name: '收合個案清單' })).toHaveAttribute(
      'title',
      '收合個案清單 Ctrl Shift B'
    );
  });
});
