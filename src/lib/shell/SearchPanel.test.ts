import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
const goto = vi.fn(async (..._args: unknown[]) => undefined);
vi.mock('$app/navigation', () => ({ goto: (...args: unknown[]) => goto(...args) }));
const page = vi.hoisted(() => ({ route: { id: '/' as string | null }, params: {} }));
vi.mock('$app/state', () => ({ page }));

import type { CalendarEvent } from '#lib/calendar/week.ts';
import { takeShownEvent, takeShownRecord } from '#lib/navigation.ts';
import type { Case } from '#lib/types.ts';
import { findClients, highlight, type RecordHit } from './search.svelte.ts';
import SearchPanel from './SearchPanel.svelte';

const makeCase = (id: number, name: string, fields: Partial<Case> = {}) =>
  ({
    id,
    client_id: `11400${id}`,
    name,
    case_status: '晤談中',
    identifier_no: '',
    case_tags: null,
    ...fields
  }) as Case;

const cases = [
  makeCase(1, '測試甲', { case_tags: '#工作壓力 #睡眠' }),
  makeCase(2, '測試乙', { case_status: '結案', case_tags: '#睡眠' }),
  makeCase(3, '測試丙')
];
const hit = (id: number, part: RecordHit['part'], fields: Partial<RecordHit> = {}): RecordHit => ({
  id,
  caseId: 1,
  caseName: '測試甲',
  date: '2026-12-12',
  time: '14:00',
  title: '第 4 次晤談',
  part,
  byDate: false,
  byTime: false,
  snippet: { before: '⋯帶來的壓力，', hit: '睡眠', after: '較前兩週穩定。' },
  ...fields
});
const events: CalendarEvent[] = [
  {
    id: 5,
    title: '團體督導',
    event_date: '2026-01-07',
    start_time: '13:00',
    end_time: '14:00',
    repeat_rule: 'weekly',
    repeat_until: '2026-01-21',
    notes: '帶筆電',
    exceptions: []
  }
];
let hits: RecordHit[];
let failing: boolean;
const onclose = vi.fn();

beforeEach(() => {
  page.route.id = '/';
  hits = [];
  failing = false;
  onclose.mockReset();
  goto.mockClear();
  invoke.mockReset();
  invoke.mockImplementation(async (command: string) => {
    if (command === 'list_cases') return cases;
    if (command === 'list_events') return events;
    if (command === 'search_records') {
      if (failing) throw 'database is locked';
      return { total: hits.length, hits };
    }
    return null;
  });
});

async function search(text: string) {
  render(SearchPanel, { query: '', onclose });
  const input = screen.getByRole('combobox');
  await fireEvent.input(input, { target: { value: text } });
  if (text.replace(/^#+/, '').trim()) {
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith(
        'search_records',
        expect.objectContaining({ query: text.trim() })
      )
    );
  }
  return input;
}
const selected = () => screen.queryByRole('option', { selected: true });

describe('搜尋的計算', () => {
  it('晤談中的個案在前；只有 # 時不列', () => {
    expect(findClients(cases, '睡眠').map((item) => item.id)).toEqual([1, 2]);
    expect(findClients(cases, '#工作').map((item) => item.id)).toEqual([1]);
    expect(findClients(cases, '114003').map((item) => item.id)).toEqual([3]);
    expect(findClients(cases, ' # ')).toEqual([]);
  });

  it('標出每一處符合的文字，不分大小寫', () => {
    expect(highlight('OCD 與 ocd', '#Ocd')).toEqual([
      { text: 'OCD', hit: true },
      { text: ' 與 ', hit: false },
      { text: 'ocd', hit: true }
    ]);
    expect(highlight('沒有', '睡眠')).toEqual([{ text: '沒有', hit: false }]);
  });
});

describe('搜尋視窗', () => {
  it('分成個案、紀錄內容與功能，札記有標示', async () => {
    hits = [hit(9, 'notes'), hit(8, 'private', { title: '初談' })];
    await search('睡眠');
    const records = await screen.findByRole('group', { name: /^紀錄內容\s2$/ });
    expect(within(records).getAllByRole('option')).toHaveLength(2);
    expect(within(records).getByText('心理師札記')).toBeInTheDocument();
    expect(within(records).getAllByText('2026-12-12')).toHaveLength(2);

    const clients = screen.getByRole('group', { name: /^個案\s2$/ });
    // 符合的標籤排在前面
    expect(within(clients).getAllByRole('option')[0]).toHaveTextContent('標籤#睡眠#工作壓力');
    const actions = within(screen.getByRole('group', { name: '功能' }));
    expect(actions.getAllByRole('option').map((option) => option.textContent?.trim())).toEqual([
      '新增個案 Alt N'
    ]);
  });

  it('上下鍵選擇，Enter 開啟；選到紀錄時帶到那一筆', async () => {
    hits = [hit(9, 'notes')];
    const input = await search('睡眠');
    await screen.findByRole('group', { name: /^紀錄內容\s1$/ });
    expect(selected()).toHaveTextContent('測試甲');
    expect(input).toHaveAttribute('aria-activedescendant', selected()?.id);

    await fireEvent.keyDown(input, { key: 'ArrowDown' });
    await fireEvent.keyDown(input, { key: 'ArrowDown' });
    expect(selected()).toHaveTextContent('第 4 次晤談');
    // 選字中的 Enter 屬於輸入法
    await fireEvent.keyDown(input, { key: 'Enter', isComposing: true });
    expect(onclose).not.toHaveBeenCalled();
    await fireEvent.keyDown(input, { key: 'Enter' });
    expect(onclose).toHaveBeenCalledOnce();
    expect(goto).toHaveBeenCalledWith(expect.stringMatching(/\/cases\/1$/));
    expect(takeShownRecord(2)).toBeNull();
    expect(takeShownRecord(1)).toBe(9);
    expect(takeShownRecord(1)).toBeNull();
  });

  it('沒有結果時說明，按 Enter 不會開啟不相干的功能', async () => {
    const input = await search('不存在');
    await waitFor(() =>
      expect(screen.getByRole('status')).toHaveTextContent('沒有符合的個案、紀錄或行程。')
    );
    expect(selected()).toBeNull();
    await fireEvent.keyDown(input, { key: 'Enter' });
    expect(onclose).not.toHaveBeenCalled();
    expect(goto).not.toHaveBeenCalled();
  });

  it('行程依名稱與備註搜尋，選了就到行事曆的那一天', async () => {
    const input = await search('督導');
    const group = await screen.findByRole('group', { name: /^行程\s1$/ });
    const option = within(group).getByRole('option');
    expect(option).toHaveTextContent(/團體督導\s*每週/);
    expect(option).toHaveTextContent('2026-01-21 13:00–14:00');
    await waitFor(() => expect(selected()).toBe(option));
    await fireEvent.keyDown(input, { key: 'Enter' });
    expect(onclose).toHaveBeenCalledOnce();
    expect(goto).toHaveBeenCalledWith(expect.stringMatching(/calendar$/));
    expect(takeShownEvent()).toEqual({ date: '2026-01-21', key: 'event-5-2026-01-21' });
    expect(takeShownEvent()).toBeNull();
  });

  it('行程也可以用日期與時間搜尋，符合的部分有標示', async () => {
    await search('2026/1/14 13:00');
    const option = within(await screen.findByRole('group', { name: /^行程\s1$/ })).getByRole(
      'option'
    );
    const marks = [...option.querySelectorAll('mark')].map((mark) => mark.textContent?.trim());
    expect(marks).toEqual(['2026-01-14', '13:00–14:00']);
  });

  it('紀錄也可以用日期與時間搜尋，符合的部分有標示', async () => {
    const found = { byDate: true, byTime: true, snippet: { before: '', hit: '', after: '' } };
    hits = [hit(9, 'name', found), hit(8, 'when', { ...found, byTime: false })];
    await search('12/12 14:00 測試甲');
    expect(invoke).toHaveBeenCalledWith('search_records', {
      query: '12/12 14:00 測試甲',
      when: {
        date: { year: null, month: 12, day: 12 },
        times: [{ from: 840, to: 841 }],
        text: '測試甲'
      }
    });
    const group = await screen.findByRole('group', { name: /^紀錄內容\s2$/ });
    const marks = within(group)
      .getAllByRole('option')
      .map((option) =>
        [...option.querySelectorAll('mark')].map((mark) => mark.textContent?.trim())
      );
    expect(marks).toEqual([['測試甲', '2026-12-12', '14:00'], ['2026-12-12']]);
  });

  it('輸入功能的名稱可以前往', async () => {
    const input = await search('行事');
    await waitFor(() => expect(selected()).toHaveTextContent('行事曆'));
    await fireEvent.keyDown(input, { key: 'Enter' });
    expect(goto).toHaveBeenCalledWith(expect.stringMatching(/calendar$/));
  });

  it('改了文字、新的結果還沒到時，按 Enter 不會開啟前一次找到的紀錄', async () => {
    hits = [hit(9, 'notes')];
    const input = await search('帶來');
    await waitFor(() => expect(selected()).toHaveTextContent('第 4 次晤談'));
    expect(screen.getByRole('status')).toHaveTextContent('紀錄內容');
    hits = [hit(7, 'notes', { title: '初談' })];
    await fireEvent.input(input, { target: { value: '家庭' } });
    await fireEvent.keyDown(input, { key: 'Enter' });
    expect(onclose).not.toHaveBeenCalled();
    await waitFor(() => expect(selected()).toHaveTextContent('初談'));
    await fireEvent.keyDown(input, { key: 'Enter' });
    expect(takeShownRecord(1)).toBe(7);
  });

  it('注音選字完成前不搜尋；全形的 ＃ 也是找標籤', async () => {
    render(SearchPanel, { query: '', onclose });
    const input = screen.getByRole('combobox');
    await fireEvent.input(input, { target: { value: '＃ㄕㄨ' }, isComposing: true });
    await new Promise((resolve) => setTimeout(resolve, 200));
    expect(invoke).not.toHaveBeenCalledWith('search_records', expect.anything());
    await fireEvent.input(input, { target: { value: '＃睡眠' }, isComposing: true });
    await fireEvent.compositionEnd(input);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('search_records', { query: '#睡眠', when: null })
    );
    expect(screen.getByRole('group', { name: /^個案\s2$/ })).toBeInTheDocument();
  });

  it('個案的標籤重複時仍可搜尋', async () => {
    const [first] = cases;
    cases[0] = { ...first, case_tags: '#睡眠 #睡眠' };
    await search('睡眠');
    const clients = await screen.findByRole('group', { name: /^個案\s2$/ });
    expect(within(clients).getAllByRole('option')[0]).toHaveTextContent(/標籤#睡眠\s*晤談中/);
    cases[0] = first;
  });

  it('開著個案頁時可以匯出紀錄', async () => {
    page.route.id = '/cases/[id=integer]';
    const exported = vi.fn();
    window.addEventListener('export-records', exported);
    render(SearchPanel, { query: '', onclose });
    await fireEvent.click(screen.getByRole('option', { name: '匯出紀錄' }));
    expect(exported).toHaveBeenCalledOnce();
    window.removeEventListener('export-records', exported);
  });

  it('紀錄讀不到時說明，個案仍列出', async () => {
    failing = true;
    await search('測試甲');
    expect(await screen.findByRole('alert')).toHaveTextContent('無法搜尋');
    expect(screen.getByRole('group', { name: /^個案\s1$/ })).toBeInTheDocument();
  });
});
