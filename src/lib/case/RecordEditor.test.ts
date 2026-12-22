import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
const goto = vi.fn();
vi.mock('$app/navigation', () => ({ goto: (...args: unknown[]) => goto(...args) }));

import { startRecord } from '#lib/navigation.ts';
import type { Case, Session } from '#lib/types.ts';
import { toasts } from '#lib/ui/toast.svelte.ts';
import RecordEditor from './RecordEditor.svelte';

let item: Case;
let sessions: Session[];
let drafts: Map<string, string>;

const draftKey = (args: Record<string, unknown>) =>
  `${args.kind}|${args.caseId ?? ''}|${args.sessionId ?? ''}`;

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] });
  vi.setSystemTime(new Date(2026, 11, 19, 14, 52));
  item = {
    id: 1,
    client_id: 'T001',
    name: '測試甲',
    case_status: '晤談中',
    risk_level: '高',
    is_recorded: 0,
    is_flexible_time: 0,
    recurr_day_of_week: 6,
    recurr_start_time: '14:00'
  } as Case;
  sessions = [
    {
      id: 3,
      case_id: 1,
      session_date: '2026-12-05',
      session_time: '14:00',
      title: '第 1 次晤談',
      notes: '建立作息紀錄表。',
      psychologist_notes: null,
      created_at: ''
    },
    {
      id: 4,
      case_id: 1,
      session_date: '2026-12-12',
      session_time: '14:00',
      title: '第 2 次晤談',
      notes: '睡眠較前兩週穩定。',
      psychologist_notes: '下次可溫和探問。',
      created_at: ''
    }
  ];
  drafts = new Map();
  toasts.length = 0;
  invoke.mockReset();
  goto.mockReset();
  invoke.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
    switch (command) {
      case 'get_case_details':
        return item;
      case 'list_sessions':
        return sessions;
      case 'get_field_visibility_settings':
        return {};
      case 'load_draft':
        return drafts.get(draftKey(args)) ?? null;
      case 'save_draft':
        drafts.set(draftKey(args), String(args.content));
        return null;
      case 'discard_draft':
        drafts.delete(draftKey(args));
        return null;
      default:
        return null;
    }
  });
});

async function renderEditor(sessionId: number | null = null) {
  render(RecordEditor, { caseId: 1, sessionId });
  return (await screen.findByLabelText('標題')) as HTMLInputElement;
}

describe('撰寫紀錄', () => {
  it('新增時帶入今天、固定時段、第幾次晤談與範本，右邊是上次紀錄', async () => {
    const title = await renderEditor();
    expect(title.value).toBe('第 3 次晤談');
    expect((screen.getByLabelText('諮商日期') as HTMLInputElement).value).toBe('2026-12-19');
    expect((screen.getByLabelText('諮商時間') as HTMLInputElement).value).toBe('14:00');
    expect((screen.getByLabelText('諮商紀錄') as HTMLTextAreaElement).value).toContain(
      '晤談內容：'
    );
    expect(screen.getByText('依固定時段帶入，可修改。')).toBeInTheDocument();
    expect(screen.getByText('危機 高')).toBeInTheDocument();
    expect(screen.getByText('睡眠較前兩週穩定。')).toBeInTheDocument();
    expect(screen.getByText('下次可溫和探問。')).toBeInTheDocument();
    expect(screen.getByRole('tab', { name: '全部紀錄 2' })).toBeInTheDocument();
  });

  it('從今日頁過來時帶入那一場的日期與時間', async () => {
    void startRecord(1, { date: '2026-12-17', time: '19:00' });
    await renderEditor();
    expect((screen.getByLabelText('諮商日期') as HTMLInputElement).value).toBe('2026-12-17');
    expect((screen.getByLabelText('諮商時間') as HTMLInputElement).value).toBe('19:00');
  });

  it('儲存新紀錄後清掉草稿並回到個案頁', async () => {
    await renderEditor();
    await fireEvent.input(screen.getByLabelText('諮商紀錄'), { target: { value: '今天的內容' } });
    await fireEvent.click(screen.getByRole('button', { name: '儲存紀錄' }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('add_session', {
        caseId: 1,
        sessionDate: '2026-12-19',
        sessionTime: '14:00',
        title: '第 3 次晤談',
        notes: '今天的內容',
        psychologistNotes: expect.stringContaining('對晤談的想法：')
      })
    );
    await waitFor(() =>
      expect(goto).toHaveBeenLastCalledWith(expect.stringMatching(/\/cases\/1$/))
    );
    expect(toasts.map((toast) => toast.message)).toContain('紀錄已儲存');
    expect(drafts.size).toBe(0);
  });

  it('沒有日期不能儲存', async () => {
    await renderEditor();
    await fireEvent.input(screen.getByLabelText('諮商日期'), { target: { value: '' } });
    await fireEvent.click(screen.getByRole('button', { name: '儲存紀錄' }));
    expect(await screen.findByText('請填寫諮商日期。')).toBeInTheDocument();
    expect(invoke).not.toHaveBeenCalledWith('add_session', expect.anything());
  });

  it('儲存失敗時說明留在畫面上，內容還在，再存成功後消失', async () => {
    await renderEditor();
    const usual = invoke.getMockImplementation()!;
    let broken = true;
    invoke.mockImplementation(async (command: string, args?: Record<string, unknown>) => {
      if (broken && command === 'add_session') throw 'database is locked';
      return usual(command, args);
    });
    await fireEvent.input(screen.getByLabelText('諮商紀錄'), { target: { value: '今天的內容' } });
    await fireEvent.click(screen.getByRole('button', { name: '儲存紀錄' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('無法儲存紀錄');
    expect(screen.getByText('內容仍保留於此畫面，請再儲存一次。')).toBeInTheDocument();
    expect((screen.getByLabelText('諮商紀錄') as HTMLTextAreaElement).value).toBe('今天的內容');
    expect(toasts).toHaveLength(0);

    broken = false;
    await fireEvent.click(screen.getByRole('button', { name: '儲存紀錄' }));
    await waitFor(() => expect(toasts.map((toast) => toast.message)).toContain('紀錄已儲存'));
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('打了無法辨識的日期時不儲存，並說明寫法', async () => {
    await renderEditor();
    const field = screen.getByLabelText('諮商日期');
    await fireEvent.input(field, { target: { value: '2026/12/40' } });
    await fireEvent.click(screen.getByRole('button', { name: '儲存紀錄' }));
    expect(await screen.findByText(/無法辨識的日期/)).toBeInTheDocument();
    expect(document.activeElement).toBe(field);
    expect(invoke).not.toHaveBeenCalledWith('add_session', expect.anything());
  });

  it('修改既有紀錄：帶入原內容，對照欄只列更早的紀錄', async () => {
    const title = await renderEditor(4);
    expect(title.value).toBe('第 2 次晤談');
    expect((screen.getByLabelText('心理師札記') as HTMLTextAreaElement).value).toBe(
      '下次可溫和探問。'
    );
    expect(screen.queryByText('依固定時段帶入，可修改。')).not.toBeInTheDocument();
    expect(screen.getByText('建立作息紀錄表。')).toBeInTheDocument();
    expect(screen.getByRole('tab', { name: '全部紀錄 1' })).toBeInTheDocument();

    await fireEvent.input(title, { target: { value: '第二次' } });
    await fireEvent.click(screen.getByRole('button', { name: '儲存紀錄' }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('update_session', {
        sessionData: expect.objectContaining({ id: 4, title: '第二次', session_date: '2026-12-12' })
      })
    );
  });

  it('草稿寫不進去時照實說明，按「暫存為草稿」也不離開', async () => {
    await renderEditor();
    const usual = invoke.getMockImplementation()!;
    let broken = true;
    invoke.mockImplementation(async (command: string, args?: Record<string, unknown>) => {
      if (broken && command === 'save_draft') throw 'database is locked';
      return usual(command, args);
    });
    await fireEvent.input(screen.getByLabelText('諮商紀錄'), { target: { value: '寫到一半' } });
    expect(await screen.findByText('草稿無法儲存')).toBeInTheDocument();
    expect(screen.queryByText(/草稿已自動儲存/)).not.toBeInTheDocument();

    goto.mockClear();
    await fireEvent.click(screen.getByRole('button', { name: '暫存為草稿' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('草稿無法儲存');
    expect(goto).not.toHaveBeenCalled();
    expect((screen.getByLabelText('諮商紀錄') as HTMLTextAreaElement).value).toBe('寫到一半');

    // 之後存得進去時，失敗的說明要消失
    broken = false;
    await fireEvent.input(screen.getByLabelText('諮商紀錄'), { target: { value: '寫到一半了' } });
    expect(await screen.findByText(/草稿已自動儲存/)).toBeInTheDocument();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: '暫存為草稿' }));
    await waitFor(() =>
      expect(goto).toHaveBeenLastCalledWith(expect.stringMatching(/\/cases\/1$/))
    );
    expect(drafts.size).toBe(1);
  });

  it('改回原本的內容時不留草稿', async () => {
    await renderEditor();
    const notes = screen.getByLabelText('諮商紀錄') as HTMLTextAreaElement;
    const original = notes.value;
    await fireEvent.input(notes, { target: { value: '先寫再刪' } });
    await waitFor(() => expect(drafts.size).toBe(1), { timeout: 2000 });
    await fireEvent.input(notes, { target: { value: original } });
    await waitFor(() => expect(drafts.size).toBe(0));
    expect(screen.queryByText(/草稿已自動儲存/)).not.toBeInTheDocument();
  });

  it('暫存為草稿後再開啟會自動帶入，並可捨棄', async () => {
    const first = render(RecordEditor, { caseId: 1, sessionId: null });
    const notes = (await screen.findByLabelText('諮商紀錄')) as HTMLTextAreaElement;
    await fireEvent.input(notes, { target: { value: '寫到一半' } });
    expect(await screen.findByText(/草稿已自動儲存/)).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: '暫存為草稿' }));
    await waitFor(() => expect(drafts.size).toBe(1));
    await waitFor(() =>
      expect(goto).toHaveBeenLastCalledWith(expect.stringMatching(/\/cases\/1$/))
    );
    expect(invoke).not.toHaveBeenCalledWith('add_session', expect.anything());
    first.unmount();
    toasts.length = 0;

    await renderEditor();
    expect((screen.getByLabelText('諮商紀錄') as HTMLTextAreaElement).value).toBe('寫到一半');
    const toast = toasts.find((entry) => entry.message === '已帶入先前的草稿');
    expect(toast?.action?.label).toBe('捨棄草稿');
    await toast?.action?.run();
    await waitFor(() =>
      expect((screen.getByLabelText('諮商紀錄') as HTMLTextAreaElement).value).toContain(
        '晤談內容：'
      )
    );
    await waitFor(() => expect(drafts.size).toBe(0));
  });

  it('可以切到個案摘要與全部紀錄', async () => {
    await renderEditor();
    await fireEvent.click(screen.getByRole('tab', { name: '個案摘要' }));
    expect(screen.getByText('每週六 14:00')).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('tab', { name: '全部紀錄 2' }));
    expect(screen.getByText('第 1 次晤談')).toBeInTheDocument();
    expect(screen.queryByText('下次可溫和探問。')).not.toBeInTheDocument();
  });

  it('找不到要修改的紀錄時說明', async () => {
    render(RecordEditor, { caseId: 1, sessionId: 99 });
    expect((await screen.findAllByText('無法讀取紀錄')).length).toBeGreaterThan(0);
  });
});
