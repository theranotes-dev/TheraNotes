import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
const goto = vi.fn();
vi.mock('$app/navigation', () => ({ goto: (...args: unknown[]) => goto(...args) }));

import { takeRecordRequest } from '#lib/navigation.ts';
import type { Appointment, Case } from '#lib/types.ts';
import { dismissAllToasts, runToastAction, toasts } from '#lib/ui/toast.svelte.ts';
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
      notes: null
    }
  ];
  replaced = [];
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
      case 'delete_event': {
        const removed = events.find((item) => item.id === args.id);
        events = events.filter((item) => item.id !== args.id);
        return removed;
      }
      default:
        throw new Error(`未預期的指令 ${command}`);
    }
  });
});

afterEach(() => {
  dismissAllToasts();
  vi.useRealTimers();
});

async function renderPage() {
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
    expect(items).toEqual(['開啟個案詳情', '寫紀錄', '本週改期', '本週請假']);

    await fireEvent.click(within(menu).getByRole('menuitem', { name: '寫紀錄' }));
    expect(takeRecordRequest(2)).toEqual({ date: '2026-12-19', time: '14:00' });
    expect(goto).toHaveBeenCalled();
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
        notes: null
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

  it('讀取失敗時顯示原因與重新讀取', async () => {
    failCases = true;
    render(CalendarPage);
    expect(await screen.findByText('無法讀取行事曆')).toBeTruthy();
    expect(screen.getByRole('button', { name: '重新讀取' })).toBeTruthy();
  });
});
