import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
const goto = vi.fn();
vi.mock('$app/navigation', () => ({ goto: (...args: unknown[]) => goto(...args) }));

import { showEvent, takeRecordRequest } from '#lib/navigation.ts';
import type { Appointment, Case } from '#lib/types.ts';
import MenuHost from '#lib/ui/MenuHost.svelte';
import { closeMenu } from '#lib/ui/menu.svelte.ts';
import { dismissAllToasts, runToastAction, showToast, toasts } from '#lib/ui/toast.svelte.ts';
import CalendarPage from './CalendarPage.svelte';
import type { CalendarEvent } from './week.ts';

// 畫面文字的全形空白在查詢時會被當成一般空白
const plain = (text: string) => text.replace(/\s+/g, ' ');

function makeCase(id: number, name: string, fields: Partial<Case> = {}): Case {
  return {
    id,
    client_id: `T${String(id).padStart(3, '0')}`,
    name,
    case_status: '晤談中',
    risk_level: '低',
    case_open_date: null,
    recurr_day_of_week: null,
    recurr_start_time: null,
    is_flexible_time: 0,
    counseling_location: null,
    ...fields
  } as Case;
}

let cases: Case[];
let appointments: Appointment[];
let events: CalendarEvent[];
let replaced: { caseId: number; from: string; to: string; rows: unknown[] }[];
let updated: { caseId: number; changes: Record<string, unknown> }[];
let failCases = false;

beforeEach(() => {
  // 2026-12-19（週六）12:00；那一週是 12-14 到 12-20
  vi.useFakeTimers({ toFake: ['Date'] });
  vi.setSystemTime(new Date(2026, 11, 19, 12, 0));
  cases = [
    makeCase(1, '測試甲', { recurr_day_of_week: 2, recurr_start_time: '13:00' }),
    makeCase(2, '測試乙', { recurr_day_of_week: 6, recurr_start_time: '14:00' }),
    makeCase(3, '測試丙', { is_flexible_time: 1 })
  ];
  appointments = [];
  events = [
    {
      id: 7,
      title: '行政會議',
      event_date: '2026-12-16',
      start_time: '13:00',
      end_time: '14:00',
      repeat_rule: 'none',
      repeat_until: null,
      notes: null,
      exceptions: []
    }
  ];
  replaced = [];
  updated = [];
  failCases = false;
  invoke.mockReset();
  goto.mockReset();
  invoke.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
    switch (command) {
      case 'list_cases':
        if (failCases) throw 'NOT_SIGNED_IN';
        return cases;
      case 'list_appointments_by_date_range':
        return appointments;
      case 'list_events':
        return events;
      case 'get_schedule_preferences':
        return { pendingDays: 14, sessionMinutes: 50 };
      case 'replace_week_appointments': {
        replaced.push(args as (typeof replaced)[number]);
        const previous = appointments
          .filter((item) => item.case_id === args.caseId)
          .map(({ appointment_date, appointment_time, duration, status, notes }) => ({
            appointment_date,
            appointment_time,
            duration,
            status,
            is_from_recurring: true,
            notes
          }));
        appointments = [
          ...appointments.filter((item) => item.case_id !== args.caseId),
          ...(args.rows as Appointment[]).map((row, index) => ({
            ...row,
            id: 100 + index,
            case_id: args.caseId as number,
            created_at: '',
            updated_at: ''
          }))
        ];
        return previous;
      }
      case 'add_event': {
        const event = { id: 8, ...(args.event as object) } as CalendarEvent;
        events = [...events, event];
        return event;
      }
      case 'update_event': {
        const event = { id: args.id, ...(args.event as object) } as CalendarEvent;
        events = events.map((item) => (item.id === args.id ? event : item));
        return event;
      }
      case 'delete_event': {
        const removed = events.find((item) => item.id === args.id);
        events = events.filter((item) => item.id !== args.id);
        return removed;
      }
      case 'get_field_visibility_settings':
        return {};
      case 'update_case_fields': {
        updated.push(args as (typeof updated)[number]);
        const target = cases.find((item) => item.id === args.caseId) as unknown as Record<
          string,
          unknown
        >;
        const changes = args.changes as Record<string, unknown>;
        const before = Object.fromEntries(
          Object.keys(changes).map((key) => [key, target[key] ?? null])
        );
        cases = cases.map((item) => (item.id === args.caseId ? { ...item, ...changes } : item));
        return before;
      }
      default:
        throw new Error(`未預期的指令 ${command}`);
    }
  });
});

afterEach(() => {
  closeMenu();
  dismissAllToasts();
  vi.restoreAllMocks();
  vi.useRealTimers();
});

async function renderPage() {
  render(MenuHost);
  render(CalendarPage);
  await screen.findByRole('button', { name: /^行政會議/ });
}

function block(name: RegExp) {
  return screen.getByRole('button', { name });
}

describe('行事曆', () => {
  it('顯示這一週的晤談、其他行程與下一場', async () => {
    await renderPage();
    expect(screen.getByText('第 51 週', { selector: '.tn-tag' })).toBeTruthy();
    expect(screen.getByText('本週')).toBeTruthy();
    expect(block(/^測試甲 13:00，週二，至 13:50$/)).toBeTruthy();
    expect(block(/^測試乙 14:00 下一場，週六，至 14:50$/)).toBeTruthy();
    expect(block(/^行政會議 13:00，週三，至 14:00$/)).toBeTruthy();
    // 回到本週在本週時不能按
    expect((screen.getByRole('button', { name: '回到本週' }) as HTMLButtonElement).disabled).toBe(
      true
    );
    // 時間不固定的個案
    expect(screen.getByText('本週尚未排定')).toBeTruthy();
  });

  it('切換到下一週時讀那一週的資料', async () => {
    await renderPage();
    await fireEvent.click(screen.getByRole('button', { name: '下一週' }));
    await screen.findByRole('heading', { name: '12 月 21 日 至 27 日' });
    await waitFor(() => expect(screen.queryByRole('button', { name: /^行政會議/ })).toBeNull());
    expect(invoke).toHaveBeenCalledWith('list_events', { from: '2026-12-21', to: '2026-12-27' });
    expect(screen.queryByText('本週', { selector: '.tn-tag' })).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: '回到本週' }));
    await screen.findByRole('heading', { name: '12 月 14 日 至 20 日' });
  });

  it('點選晤談出現選單，可以開啟個案與寫紀錄', async () => {
    await renderPage();
    await fireEvent.click(block(/^測試乙/));
    const menu = screen.getByRole('menu');
    expect(plain(menu.getAttribute('aria-label') ?? '')).toBe('測試乙 週六 14:00');
    const items = within(menu)
      .getAllByRole('menuitem')
      .map((item) => item.textContent?.trim());
    expect(items).toEqual(['開啟個案詳情', '寫紀錄', '本週改期', '本週請假', '變更固定時段…']);

    await fireEvent.click(within(menu).getByRole('menuitem', { name: '寫紀錄' }));
    expect(takeRecordRequest(2)).toEqual({ date: '2026-12-19', time: '14:00' });
    expect(goto).toHaveBeenCalled();
  });

  it('固定時段改到一半又開啟另一位個案的，兩位的內容不會混在一起', async () => {
    await renderPage();
    const openEditor = async (name: RegExp) => {
      await fireEvent.click(block(name));
      await fireEvent.click(screen.getByRole('menuitem', { name: '變更固定時段…' }));
      return screen.findByRole('dialog', { name: '修改固定時段' });
    };
    const first = await openEditor(/^測試甲/);
    await fireEvent.click(within(first).getByRole('button', { name: '星期四' }));
    await openEditor(/^測試乙/);

    // 改過的存給原本那一位；開啟的是第二位自己的時段
    await waitFor(() => expect(updated).toHaveLength(1));
    expect(updated[0]).toMatchObject({ caseId: 1, changes: { recurr_day_of_week: 4 } });
    const second = await screen.findByRole('dialog', { name: '修改固定時段' });
    const pressed = within(second)
      .getAllByRole('button', { pressed: true })
      .map((button) => button.getAttribute('aria-label') ?? button.textContent?.trim());
    expect(pressed).toContain('星期六');
    expect(pressed).not.toContain('星期四');
    await waitFor(() => expect(toasts.at(-1)?.message).toBe('固定時段已更新'));
    expect(screen.getByRole('dialog', { name: '修改固定時段' })).toBeTruthy();

    await fireEvent.click(within(second).getByRole('button', { name: '星期日' }));
    await fireEvent.click(within(second).getByRole('button', { name: '儲存' }));
    await waitFor(() => expect(updated).toHaveLength(2));
    expect(updated[1]).toMatchObject({ caseId: 2, changes: { recurr_day_of_week: 7 } });
    await waitFor(() => expect(screen.queryByRole('dialog', { name: '修改固定時段' })).toBeNull());
  });

  it('本週請假後顯示在原本的位置，可以復原', async () => {
    await renderPage();
    await fireEvent.click(block(/^測試甲/));
    await fireEvent.click(screen.getByRole('menuitem', { name: '本週請假' }));

    await waitFor(() => expect(block(/^測試甲 13:00 請假，週二，至 13:50$/)).toBeTruthy());
    expect(replaced[0]).toMatchObject({
      caseId: 1,
      from: '2026-12-14',
      to: '2026-12-20',
      rows: [{ appointment_date: '2026-12-15', status: 'cancelled', notes: '標記請假' }]
    });
    expect(plain(screen.getByText(/測試甲\s+請假/).textContent ?? '')).toBe('測試甲 請假');
    expect(screen.getByText('原定週二 13:00')).toBeTruthy();
    expect(toasts.map((toast) => toast.message)).toContain('測試甲 本週已請假');

    // 復原：把原本的資料寫回去（原本沒有調整，所以是空的）
    await runToastAction(toasts[toasts.length - 1]);
    await waitFor(() => expect(block(/^測試甲 13:00，週二，至 13:50$/)).toBeTruthy());
    expect(replaced[1]).toMatchObject({ caseId: 1, rows: [] });
  });

  it('本週改期可以改星期、時間與長度，並提醒重疊', async () => {
    await renderPage();
    await fireEvent.click(block(/^測試甲/));
    await fireEvent.click(screen.getByRole('menuitem', { name: '本週改期' }));

    const dialog = screen.getByRole('dialog', { name: '本週改期' });
    expect(plain(within(dialog).getByText(/原時段/).textContent ?? '')).toBe('原時段 週二 13:00');
    await fireEvent.click(within(dialog).getByRole('button', { name: '星期三' }));
    // 週三 13:00 有行政會議
    expect(
      within(dialog).getByText('週三 13:00 與「行政會議」的時間重疊，請留意時間。')
    ).toBeTruthy();

    await fireEvent.input(within(dialog).getByLabelText('開始時間'), {
      target: { value: '15:00' }
    });
    await fireEvent.input(within(dialog).getByLabelText('長度（分鐘）'), {
      target: { value: '80' }
    });
    expect(within(dialog).queryByText(/重疊/)).toBeNull();
    await fireEvent.click(within(dialog).getByRole('button', { name: '改期' }));

    await waitFor(() => expect(block(/^測試甲 15:00 改期，週三，至 16:20$/)).toBeTruthy());
    expect(replaced[0].rows).toEqual([
      {
        appointment_date: '2026-12-16',
        appointment_time: '15:00',
        duration: 80,
        status: 'scheduled',
        is_from_recurring: true,
        notes: '調整時間：從週2 13:00 調整至週3 15:00'
      }
    ]);
    expect(screen.getByText('週二 13:00 改到 週三 15:00')).toBeTruthy();

    // 本週調整的「還原成固定時段」
    await fireEvent.click(screen.getByRole('button', { name: '還原成固定時段' }));
    await waitFor(() => expect(block(/^測試甲 13:00，週二，至 13:50$/)).toBeTruthy());
    expect(screen.getByText('本週沒有調整。')).toBeTruthy();
  });

  it('改期的長度超出範圍時不送出', async () => {
    await renderPage();
    await fireEvent.click(block(/^測試甲/));
    await fireEvent.click(screen.getByRole('menuitem', { name: '本週改期' }));
    const dialog = screen.getByRole('dialog', { name: '本週改期' });
    await fireEvent.input(within(dialog).getByLabelText('長度（分鐘）'), {
      target: { value: '5' }
    });
    await fireEvent.click(within(dialog).getByRole('button', { name: '改期' }));
    expect(within(dialog).getByText('長度須介於 10 至 240 分鐘。')).toBeTruthy();
    expect(replaced).toEqual([]);
  });

  it('時間不固定的個案可以用選單排定本週時間', async () => {
    await renderPage();
    const item = screen.getByRole('button', { name: /測試丙/ });
    // 鍵盤的 Enter 與空白鍵由瀏覽器轉成 click
    await fireEvent.click(item);
    await fireEvent.click(screen.getByRole('menuitem', { name: '排定本週時間' }));

    const dialog = screen.getByRole('dialog', { name: '排定本週時間' });
    expect(within(dialog).getByText('時間不固定')).toBeTruthy();
    expect(within(dialog).queryByText(/僅調整本週/)).toBeNull();
    await fireEvent.click(within(dialog).getByRole('button', { name: '星期日' }));
    await fireEvent.click(within(dialog).getByRole('button', { name: '排定' }));

    await waitFor(() =>
      expect(screen.getByText('本週已排 週日 09:00', { normalizer: plain })).toBeTruthy()
    );
    expect(replaced[0].rows).toMatchObject([
      { appointment_date: '2026-12-20', is_from_recurring: false, notes: '排定時間：週7 09:00' }
    ]);
    // 不固定時段的個案不列在本週調整
    expect(screen.getByText('本週沒有調整。')).toBeTruthy();
  });

  it('新增行程與刪除後復原', async () => {
    await renderPage();
    await fireEvent.click(screen.getByRole('button', { name: '新增行程' }));
    const dialog = screen.getByRole('dialog', { name: '新增行程' });
    // 本週時預設今天、下一個整點
    expect((within(dialog).getByLabelText('日期') as HTMLInputElement).value).toBe('2026-12-19');
    expect((within(dialog).getByLabelText('開始') as HTMLInputElement).value).toBe('13:00');
    expect((within(dialog).getByLabelText('結束') as HTMLInputElement).value).toBe('14:00');

    await fireEvent.click(within(dialog).getByRole('button', { name: '新增行程' }));
    expect(within(dialog).getByText('請輸入標題。')).toBeTruthy();

    await fireEvent.input(within(dialog).getByLabelText('標題'), {
      target: { value: '團體督導' }
    });
    await fireEvent.click(within(dialog).getByRole('button', { name: '每週' }));
    await fireEvent.click(within(dialog).getByRole('button', { name: '新增行程' }));
    await waitFor(() => expect(block(/^團體督導 13:00，週六，至 14:00$/)).toBeTruthy());
    expect(invoke).toHaveBeenCalledWith('add_event', {
      event: {
        title: '團體督導',
        event_date: '2026-12-19',
        start_time: '13:00',
        end_time: '14:00',
        repeat_rule: 'weekly',
        repeat_until: null,
        notes: null,
        exceptions: []
      }
    });

    // 點行程開啟編輯，刪除後可以復原
    await fireEvent.click(block(/^行政會議/));
    const edit = screen.getByRole('dialog', { name: '編輯行程' });
    await fireEvent.click(within(edit).getByRole('button', { name: '刪除行程' }));
    await waitFor(() => expect(screen.queryByRole('button', { name: /^行政會議/ })).toBeNull());
    expect(toasts.map((toast) => toast.message)).toContain('已刪除「行政會議」');
    await runToastAction(toasts[toasts.length - 1]);
    await waitFor(() => expect(block(/^行政會議 13:00，週三，至 14:00$/)).toBeTruthy());
  });

  it('行程按右鍵可以編輯、建立副本與刪除', async () => {
    events[0].repeat_rule = 'weekly';
    events[0].notes = '每週三';
    await renderPage();
    await fireEvent.contextMenu(block(/^行政會議/), { clientX: 10, clientY: 10 });
    const names = screen.getAllByRole('menuitem').map((item) => item.textContent?.trim());
    expect(names).toEqual(['編輯行程', '建立副本', '刪除所有重複的行程']);

    await fireEvent.click(screen.getByRole('menuitem', { name: '建立副本' }));
    const dialog = screen.getByRole('dialog', { name: '新增行程' });
    expect((within(dialog).getByLabelText('標題') as HTMLInputElement).value).toBe('行政會議');
    expect((within(dialog).getByLabelText('日期') as HTMLInputElement).value).toBe('2026-12-16');
    await fireEvent.click(within(dialog).getByRole('button', { name: '新增行程' }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('add_event', {
        event: expect.objectContaining({
          title: '行政會議',
          event_date: '2026-12-16',
          repeat_rule: 'none',
          notes: '每週三'
        })
      })
    );
  });

  it('從搜尋結果過來時移到那一週，焦點放在行程上', async () => {
    events = [{ ...events[0], event_date: '2027-02-03' }];
    await showEvent({ date: '2027-02-03', key: 'event-7-2027-02-03' });
    render(MenuHost);
    render(CalendarPage);
    await waitFor(() => expect(block(/^行政會議/)).toHaveFocus());
    expect(invoke).toHaveBeenCalledWith('list_events', { from: '2027-02-01', to: '2027-02-07' });

    // 已經開著行事曆時也一樣
    events = [{ ...events[0], id: 9, title: '研習', event_date: '2026-12-21' }];
    await showEvent({ date: '2026-12-21', key: 'event-9-2026-12-21' });
    await waitFor(() => expect(block(/^研習/)).toHaveFocus());
  });

  it('讀取失敗時顯示原因與重新讀取', async () => {
    failCases = true;
    render(CalendarPage);
    expect(await screen.findByText('無法讀取行事曆')).toBeTruthy();
    expect(screen.getByRole('button', { name: '重新讀取' })).toBeTruthy();
  });
});

describe('在格線上拖曳', () => {
  // 每一天寬 100px，格線從 08:00 開始，每小時 58px
  const at = (day: number, hour: number) => ({
    clientX: day * 100 + 50,
    clientY: Math.round((hour - 8) * 58)
  });

  beforeEach(() => {
    const original = Element.prototype.getBoundingClientRect;
    vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (
      this: Element
    ) {
      const date = this instanceof HTMLElement ? this.dataset.date : undefined;
      if (!date) return original.call(this);
      const index = [...(this.parentElement?.querySelectorAll('[data-date]') ?? [])].indexOf(this);
      return new DOMRect(index * 100, 0, 100, 928);
    });
  });

  type Point = ReturnType<typeof at>;
  async function drag(from: Element, start: Point, end: Point, finish: 'up' | 'escape' = 'up') {
    await fireEvent.pointerDown(from, { button: 0, pointerId: 1, ...start });
    await fireEvent.pointerMove(window, { pointerId: 1, ...end });
    if (finish === 'escape') await fireEvent.keyDown(window, { key: 'Escape' });
    else await fireEvent.pointerUp(window, { pointerId: 1, ...end });
  }
  const day = (date: string) => document.querySelector(`[data-date="${date}"]`)!;
  const edge = (element: Element, name: 'start' | 'end') =>
    element.querySelector(`[data-edge="${name}"]`)!;
  const lastToast = () => plain(toasts[toasts.length - 1]?.message ?? '');

  it('晤談拖到別的時間只改本週，可以復原；按 Esc 取消', async () => {
    await renderPage();
    await drag(block(/^測試甲/), at(1, 13.5), at(4, 15.5), 'escape');
    expect(replaced).toEqual([]);

    // 從週二 13:00 拖到週五 15:00
    await drag(block(/^測試甲/), at(1, 13.5), at(4, 15.5));
    await waitFor(() => expect(block(/^測試甲 15:00 改期，週五，至 15:50$/)).toBeTruthy());
    expect(replaced[0]).toMatchObject({
      caseId: 1,
      rows: [{ appointment_date: '2026-12-18', appointment_time: '15:00', duration: 50 }]
    });
    expect(lastToast()).toBe('測試甲 本週改到 週五 15:00');

    // 拖回固定時段等於還原
    await drag(block(/^測試甲/), at(4, 15.5), at(1, 13.5));
    await waitFor(() => expect(block(/^測試甲 13:00，週二，至 13:50$/)).toBeTruthy());
    expect(replaced[1].rows).toEqual([]);
    expect(lastToast()).toBe('測試甲 已還原成固定時段');

    // 訊息消失後仍可用 Ctrl Z 復原剛才的變更
    dismissAllToasts();
    await fireEvent.keyDown(window, { key: 'z', ctrlKey: true });
    await waitFor(() => expect(block(/^測試甲 15:00 改期，週五，至 15:50$/)).toBeTruthy());
    expect(lastToast()).toBe('已復原');
  });

  it('拖曳晤談的下緣改變長度', async () => {
    await renderPage();
    const session = block(/^測試甲/);
    await drag(edge(session, 'end'), at(1, 13.8), at(1, 14.3));
    await waitFor(() => expect(block(/^測試甲 13:00，週二，至 14:15$/)).toBeTruthy());
    expect(replaced[0].rows).toMatchObject([{ appointment_date: '2026-12-15', duration: 75 }]);
    expect(lastToast()).toBe('測試甲 本週改為 週二 13:00 – 14:15');

    // 拉回預設的長度等於還原
    await drag(edge(block(/^測試甲/), 'end'), at(1, 14.2), at(1, 13.8));
    await waitFor(() => expect(replaced).toHaveLength(2));
    expect(replaced[1].rows).toEqual([]);
  });

  it('請假的晤談不能拖曳；放回原處不寫入', async () => {
    await renderPage();
    await drag(block(/^測試甲/), at(1, 13.5), at(1, 13.55));
    await fireEvent.click(block(/^測試甲/));
    await fireEvent.click(screen.getByRole('menuitem', { name: '本週請假' }));
    await waitFor(() => expect(block(/^測試甲 13:00 請假/)).toBeTruthy());
    expect(replaced).toHaveLength(1);
    await drag(block(/^測試甲/), at(1, 13.5), at(4, 15.5));
    expect(replaced).toHaveLength(1);
  });

  it('不重複的行程直接改，復原時寫回原本的內容', async () => {
    await renderPage();
    await drag(block(/^行政會議/), at(2, 13.5), at(3, 16.5));
    await waitFor(() => expect(block(/^行政會議 16:00，週四，至 17:00$/)).toBeTruthy());
    expect(screen.queryByRole('dialog', { name: /調整/ })).toBeNull();
    await drag(edge(block(/^行政會議/), 'start'), at(3, 16), at(3, 15.5));
    await waitFor(() => expect(block(/^行政會議 15:30，週四，至 17:00$/)).toBeTruthy());
    await runToastAction(toasts[toasts.length - 1]);
    await waitFor(() => expect(block(/^行政會議 16:00，週四，至 17:00$/)).toBeTruthy());
  });

  it('重複的行程先詢問；僅這一次只加上調整，之後可以還原', async () => {
    events[0] = { ...events[0], event_date: '2026-12-02', repeat_rule: 'weekly' };
    await renderPage();
    await drag(block(/^行政會議/), at(2, 13.5), at(4, 17.5));
    let dialog = await screen.findByRole('dialog', { name: '調整「行政會議」的時間' });
    expect(
      within(dialog).getByText('此行程每週重複。週三 13:00 改至 週五 17:00。', {
        normalizer: plain
      })
    ).toBeTruthy();
    // 取消時什麼都不改
    await fireEvent.click(within(dialog).getByRole('button', { name: '取消' }));
    expect(events[0].exceptions).toEqual([]);
    expect(block(/^行政會議 13:00，週三，至 14:00$/)).toBeTruthy();

    await drag(block(/^行政會議/), at(2, 13.5), at(4, 17.5));
    dialog = await screen.findByRole('dialog', { name: '調整「行政會議」的時間' });
    await fireEvent.click(within(dialog).getByRole('button', { name: '套用' }));
    await waitFor(() => expect(block(/^行政會議 17:00，週五，至 18:00$/)).toBeTruthy());
    expect(events[0]).toMatchObject({
      event_date: '2026-12-02',
      start_time: '13:00',
      exceptions: [
        {
          original_date: '2026-12-16',
          event_date: '2026-12-18',
          start_time: '17:00',
          end_time: '18:00'
        }
      ]
    });

    // 編輯視窗說明這一次改到哪裡，也可以還原
    await fireEvent.click(block(/^行政會議/));
    const edit = screen.getByRole('dialog', { name: '編輯行程' });
    expect(plain(edit.textContent ?? '')).toContain('這一次已單獨改至 週五 17:00 – 18:00。');
    await fireEvent.click(within(edit).getByRole('button', { name: '還原這一次的時間' }));
    await waitFor(() => expect(block(/^行政會議 13:00，週三，至 14:00$/)).toBeTruthy());
    expect(events[0].exceptions).toEqual([]);
  });

  it('不用拖曳也能只調整其中一次', async () => {
    events[0] = { ...events[0], event_date: '2026-12-02', repeat_rule: 'weekly' };
    await renderPage();
    await fireEvent.click(block(/^行政會議/));
    await fireEvent.click(screen.getByRole('button', { name: '僅調整這一次' }));
    const dialog = screen.getByRole('dialog', { name: '調整「行政會議」這一次的時間' });
    expect((within(dialog).getByLabelText('日期') as HTMLInputElement).value).toBe('2026-12-16');
    await fireEvent.input(within(dialog).getByLabelText('結束'), { target: { value: '12:00' } });
    await fireEvent.click(within(dialog).getByRole('button', { name: '套用' }));
    expect(within(dialog).getByRole('alert')).toBeTruthy();
    expect(events[0].exceptions).toEqual([]);

    await fireEvent.input(within(dialog).getByLabelText('結束'), { target: { value: '15:30' } });
    await fireEvent.click(within(dialog).getByRole('button', { name: '套用' }));
    await waitFor(() => expect(block(/^行政會議 13:00，週三，至 15:30$/)).toBeTruthy());
    expect(events[0].exceptions).toMatchObject([
      { original_date: '2026-12-16', event_date: '2026-12-16', end_time: '15:30' }
    ]);
    expect(screen.queryByRole('dialog', { name: /這一次的時間/ })).toBeNull();
  });

  it('拖曳途中換頁等於取消', async () => {
    render(MenuHost);
    const page = render(CalendarPage);
    const session = await screen.findByRole('button', { name: /^測試甲/ });
    await fireEvent.pointerDown(session, { button: 0, pointerId: 1, ...at(1, 13.5) });
    await fireEvent.pointerMove(window, { pointerId: 1, ...at(2, 14.5) });
    page.unmount();
    await fireEvent.pointerMove(window, { pointerId: 1, ...at(4, 15.5) });
    await fireEvent.pointerUp(window, { pointerId: 1, ...at(4, 15.5) });
    expect(replaced).toEqual([]);
  });

  it('之後做了別的可復原操作時，Ctrl Z 不復原先前的變更', async () => {
    await renderPage();
    await drag(block(/^測試甲/), at(1, 13.5), at(4, 15.5));
    await waitFor(() => expect(replaced).toHaveLength(1));
    showToast('已釘選於側欄', { action: { label: '復原', run: () => undefined } });
    await fireEvent.keyDown(window, { key: 'z', ctrlKey: true });
    expect(replaced).toHaveLength(1);
    expect(block(/^測試甲 15:00 改期/)).toBeTruthy();
  });

  it('選擇所有重複的行程時，整個系列一起移動', async () => {
    events[0] = { ...events[0], event_date: '2026-12-02', repeat_rule: 'weekly' };
    await renderPage();
    await drag(block(/^行政會議/), at(2, 13.5), at(4, 17.5));
    const dialog = await screen.findByRole('dialog', { name: '調整「行政會議」的時間' });
    await fireEvent.click(within(dialog).getByRole('radio', { name: /所有重複的行程/ }));
    await fireEvent.click(within(dialog).getByRole('button', { name: '套用' }));
    await waitFor(() => expect(block(/^行政會議 17:00，週五，至 18:00$/)).toBeTruthy());
    expect(events[0]).toMatchObject({
      event_date: '2026-12-04',
      start_time: '17:00',
      end_time: '18:00',
      exceptions: []
    });
    expect(lastToast()).toBe('「行政會議」的每一次都已更新');
  });

  it('在空白處拖曳或點按，用那段時間新增行程', async () => {
    await renderPage();
    const thursday = day('2026-12-17');
    await drag(thursday, at(3, 8.5), at(3, 10));
    let dialog = screen.getByRole('dialog', { name: '新增行程' });
    const value = (label: string) =>
      (within(dialog).getByLabelText(label) as HTMLInputElement).value;
    expect([value('日期'), value('開始'), value('結束')]).toEqual(['2026-12-17', '08:30', '10:00']);
    expect(document.querySelector('.drop')?.textContent).toContain('08:30 – 10:00');
    await fireEvent.click(within(dialog).getByRole('button', { name: '取消' }));
    expect(document.querySelector('.drop')).toBeNull();

    // 點按預設一小時。放開滑鼠後緊接著的點選屬於剛才的拖曳，先等它過去
    await new Promise((resolve) => setTimeout(resolve));
    await fireEvent.pointerDown(thursday, { button: 0, pointerId: 1, ...at(3, 9.1) });
    await fireEvent.click(thursday, at(3, 9.1));
    dialog = screen.getByRole('dialog', { name: '新增行程' });
    expect([value('開始'), value('結束')]).toEqual(['09:00', '10:00']);
  });

  it('選單開著時點空白處只關閉選單；空白處的右鍵選單可以排定個案', async () => {
    await renderPage();
    const thursday = day('2026-12-17');
    await fireEvent.click(block(/^測試甲/));
    await fireEvent.pointerDown(thursday, { button: 0, pointerId: 1, ...at(3, 9) });
    await fireEvent.click(thursday, at(3, 9));
    expect(screen.queryByRole('menu')).toBeNull();
    expect(screen.queryByRole('dialog', { name: '新增行程' })).toBeNull();

    await fireEvent.contextMenu(thursday, at(3, 10));
    expect(plain(screen.getByRole('menu').getAttribute('aria-label') ?? '')).toBe('週四 10:00');
    await fireEvent.click(screen.getByRole('menuitem', { name: '在此排定個案' }));
    await fireEvent.click(await screen.findByRole('menuitem', { name: '測試丙' }));
    await waitFor(() => expect(block(/^測試丙 10:00，週四，至 10:50$/)).toBeTruthy());
  });

  it('時間不固定的個案拖到格子裡排定；放在格子外不動作', async () => {
    await renderPage();
    const over = vi.fn<() => Element | null>(() => null);
    document.elementFromPoint = over;
    const item = screen.getByRole('button', { name: /測試丙/ });
    await drag(item, { clientX: 900, clientY: 300 }, { clientX: 950, clientY: 320 });
    expect(replaced).toEqual([]);

    over.mockReturnValue(day('2026-12-17'));
    await drag(item, { clientX: 900, clientY: 300 }, at(3, 11));
    await waitFor(() => expect(block(/^測試丙 11:00，週四，至 11:50$/)).toBeTruthy());
    expect(replaced[0]).toMatchObject({
      caseId: 3,
      rows: [{ appointment_date: '2026-12-17', appointment_time: '11:00' }]
    });
  });

  it('快捷鍵：T、J、K 換週，C 新增行程；視窗開著時不作用', async () => {
    await renderPage();
    await fireEvent.keyDown(window, { key: 'j' });
    await screen.findByRole('heading', { name: '12 月 21 日 至 27 日' });
    await fireEvent.keyDown(window, { key: 'k' });
    await fireEvent.keyDown(window, { key: 'k' });
    await screen.findByRole('heading', { name: '12 月 7 日 至 13 日' });
    await fireEvent.keyDown(window, { key: 't' });
    await screen.findByRole('heading', { name: '12 月 14 日 至 20 日' });
    await fireEvent.keyDown(window, { key: 'c' });
    expect(screen.getByRole('dialog', { name: '新增行程' })).toBeTruthy();
    await fireEvent.keyDown(window, { key: 'j' });
    expect(screen.getByRole('heading', { name: '12 月 14 日 至 20 日' })).toBeTruthy();
  });
});
