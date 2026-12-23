import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn(), ask: vi.fn() }));
const goto = vi.fn();
vi.mock('$app/navigation', () => ({ goto: (...args: unknown[]) => goto(...args) }));

import { open } from '@tauri-apps/plugin-dialog';
import type { Case } from '#lib/types.ts';
import { setLocale } from '#lib/i18n/index.svelte.ts';
import { problems, toasts } from '#lib/ui/toast.svelte.ts';
import CaseForm from './CaseForm.svelte';

let cases: Case[];
let visibility: Record<string, boolean>;
let drafts: Map<string, string>;

const draftKey = (args: Record<string, unknown>) => `${args.kind}|${args.caseId ?? ''}`;
const calls = (command: string) => invoke.mock.calls.filter((call) => call[0] === command);

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] });
  vi.setSystemTime(new Date(2026, 11, 19, 14, 52));
  cases = [
    {
      id: 1,
      client_id: '114001',
      name: '測試甲',
      gender: '其他',
      birth_date: '',
      identifier_no: '',
      case_status: '晤談中',
      risk_level: '中',
      report_status: '不適用',
      is_recorded: 0,
      is_flexible_time: 0,
      recurr_day_of_week: 6,
      recurr_start_time: '14:00',
      phone: '0900-000-000'
    } as Case
  ];
  visibility = {};
  drafts = new Map();
  toasts.length = 0;
  problems.length = 0;
  invoke.mockReset();
  goto.mockReset();
  invoke.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
    switch (command) {
      case 'list_cases':
        return cases;
      case 'get_case_details':
        return cases.find((item) => item.id === args.id);
      case 'get_field_visibility_settings':
        return visibility;
      case 'get_schedule_preferences':
        return { pendingDays: 14, sessionMinutes: 50 };
      case 'add_case':
        return 7;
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

/** 後端拒絕加入附件 */
function rejectAttachments(code: string) {
  vi.spyOn(console, 'error').mockImplementation(() => undefined);
  const respond = invoke.getMockImplementation()!;
  invoke.mockImplementation(async (command: string, args?: Record<string, unknown>) => {
    if (command === 'add_attachment_file') throw code;
    return respond(command, args);
  });
}

async function chooseGenogram() {
  vi.mocked(open).mockResolvedValue('/tmp/genogram.png' as never);
  const field = await screen.findByRole('group', { name: '家庭圖' });
  await fireEvent.click(within(field).getByRole('button', { name: '選擇檔案' }));
  await screen.findByText('genogram.png');
}

describe('新增個案', () => {
  it('帶入建議的個案代號與預設值，性別預設未填', async () => {
    render(CaseForm);
    const code = (await screen.findByLabelText(/個案代號/)) as HTMLInputElement;
    expect(code.value).toBe('115002');
    expect(screen.getByRole('button', { name: '未填' })).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByRole('button', { name: '非二元性別' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '晤談中' })).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByRole('button', { name: '低' })).toHaveAttribute('aria-pressed', 'true');
    expect((screen.getByLabelText('開案日期') as HTMLInputElement).value).toBe('2026-12-19');
  });

  it('沒填姓名時不送出，並在欄位下說明', async () => {
    render(CaseForm);
    await screen.findByLabelText(/個案代號/);
    await fireEvent.click(screen.getByRole('button', { name: '建立個案' }));
    expect(await screen.findByText('請填寫姓名。')).toBeInTheDocument();
    expect(calls('add_case')).toHaveLength(0);
  });

  it('個案代號已被使用時不送出', async () => {
    render(CaseForm);
    const code = await screen.findByLabelText(/個案代號/);
    await fireEvent.input(code, { target: { value: '114001' } });
    await fireEvent.input(screen.getByLabelText(/^姓名\s*\*$/), { target: { value: '測試乙' } });
    await fireEvent.click(screen.getByRole('button', { name: '建立個案' }));
    expect(await screen.findByText('此個案代號已使用。')).toBeInTheDocument();
    expect(calls('add_case')).toHaveLength(0);
  });

  it('填好後建立個案，清掉草稿並開啟新個案', async () => {
    render(CaseForm);
    await screen.findByLabelText(/個案代號/);
    await fireEvent.input(screen.getByLabelText(/^姓名\s*\*$/), { target: { value: '測試乙' } });
    await fireEvent.click(screen.getByRole('button', { name: '女' }));
    await fireEvent.click(screen.getByRole('button', { name: '建立個案' }));
    await waitFor(() => expect(calls('add_case')).toHaveLength(1));
    const args = calls('add_case')[0][1] as Record<string, unknown>;
    expect(args).toMatchObject({ clientId: '115002', name: '測試乙', gender: '女' });
    await waitFor(() => expect(String(goto.mock.calls.at(-1)?.[0])).toMatch(/\/cases\/7$/));
    expect(drafts.size).toBe(0);
    expect(toasts.at(-1)?.message).toBe('已建立個案');
  });

  it('個案已建立但附件加入不了時，說明的括號依介面語言', async () => {
    rejectAttachments('ATTACHMENT_TYPE');
    setLocale('en');
    try {
      render(CaseForm);
      await fireEvent.input(await screen.findByLabelText(/^Name\s*\*$/), {
        target: { value: 'Test B' }
      });
      const field = screen.getByRole('group', { name: 'Genogram' });
      vi.mocked(open).mockResolvedValue('/tmp/genogram.png' as never);
      await fireEvent.click(within(field).getByRole('button', { name: 'Choose file' }));
      await screen.findByText('genogram.png');
      await fireEvent.click(screen.getByRole('button', { name: 'Create client' }));
      await waitFor(() => expect(problems).toHaveLength(1));
      expect(problems[0].body).toMatch(/^Genogram \(This file type/);
      expect(problems[0].body).not.toMatch(/[（）]/);
    } finally {
      setLocale('zh-TW');
    }
  });

  it('固定時段與其他個案重疊時提醒，仍可建立', async () => {
    render(CaseForm);
    await screen.findByLabelText(/個案代號/);
    await fireEvent.click(screen.getByRole('button', { name: '星期六' }));
    await fireEvent.input(screen.getByLabelText('固定開始時間'), { target: { value: '14:30' } });
    expect(
      await screen.findByText('星期六 14:30 已有固定時段（測試甲）。仍可建立。')
    ).toBeInTheDocument();
  });

  it('選了星期幾才出現頻率；隔週時選下次晤談的日期', async () => {
    render(CaseForm);
    await screen.findByLabelText(/個案代號/);
    expect(screen.queryByRole('group', { name: '頻率' })).not.toBeInTheDocument();
    await fireEvent.input(screen.getByLabelText(/^姓名\s*\*$/), { target: { value: '測試乙' } });
    await fireEvent.click(screen.getByRole('button', { name: '星期六' }));
    expect(screen.getByRole('button', { name: '每週' })).toHaveAttribute('aria-pressed', 'true');
    expect(screen.queryByRole('group', { name: '下次晤談' })).not.toBeInTheDocument();

    await fireEvent.click(screen.getByRole('button', { name: '隔週' }));
    const dates = within(screen.getByRole('group', { name: '下次晤談' })).getAllByRole('button');
    expect(dates).toHaveLength(2);
    expect(dates[0]).toHaveAttribute('aria-pressed', 'true');
    await fireEvent.click(dates[1]);
    expect(dates[1]).toHaveAttribute('aria-pressed', 'true');
    expect(dates[0]).toHaveAttribute('aria-pressed', 'false');

    await fireEvent.click(screen.getByRole('button', { name: '建立個案' }));
    await waitFor(() => expect(calls('add_case')).toHaveLength(1));
    expect(calls('add_case')[0][1]).toMatchObject({
      recurrIntervalWeeks: 2,
      recurrAnchorDate: dates[1].textContent?.trim()
    });
  });

  it('只顯示啟用的欄位', async () => {
    visibility = { show_gender: false, show_phone: false, show_email: false, show_address: false };
    render(CaseForm);
    await screen.findByLabelText(/個案代號/);
    expect(screen.queryByRole('button', { name: '未填' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: '聯絡方式' })).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: '個案管理' })).toBeInTheDocument();
  });

  it('上次沒填完的內容會帶回，可捨棄', async () => {
    const first = render(CaseForm);
    await screen.findByLabelText(/個案代號/);
    await fireEvent.input(screen.getByLabelText(/^姓名\s*\*$/), { target: { value: '測試丙' } });
    expect(await screen.findByText('草稿已自動儲存')).toBeInTheDocument();
    first.unmount();
    await waitFor(() => expect(drafts.size).toBe(1));

    render(CaseForm);
    await waitFor(() =>
      expect((screen.getByLabelText(/^姓名\s*\*$/) as HTMLInputElement).value).toBe('測試丙')
    );
    expect(screen.getByText('已帶入先前的草稿')).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: '捨棄草稿' }));
    await waitFor(() =>
      expect((screen.getByLabelText(/^姓名\s*\*$/) as HTMLInputElement).value).toBe('')
    );
  });
});

describe('編輯個案', () => {
  it('帶入原本的資料，舊的性別「其他」照樣顯示', async () => {
    render(CaseForm, { caseId: 1 });
    const name = (await screen.findByLabelText(/^姓名\s*\*$/)) as HTMLInputElement;
    expect(name.value).toBe('測試甲');
    expect(screen.getByRole('button', { name: '其他' })).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByRole('button', { name: '星期六' })).toHaveAttribute('aria-pressed', 'true');
    expect(screen.queryByText('有未儲存的變更')).not.toBeInTheDocument();
  });

  it('修改後顯示有未儲存的變更，儲存時送出整筆資料', async () => {
    render(CaseForm, { caseId: 1 });
    await screen.findByLabelText(/^姓名\s*\*$/);
    await fireEvent.click(screen.getByRole('button', { name: '高' }));
    expect(await screen.findByText('有未儲存的變更')).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: '儲存變更' }));
    await waitFor(() => expect(calls('update_case')).toHaveLength(1));
    const sent = (calls('update_case')[0][1] as { caseData: Case }).caseData;
    expect(sent).toMatchObject({
      id: 1,
      client_id: '114001',
      gender: '其他',
      risk_level: '高',
      phone: '0900-000-000',
      recurr_day_of_week: 6
    });
    await waitFor(() => expect(String(goto.mock.calls.at(-1)?.[0])).toMatch(/\/cases\/1$/));
    expect(toasts.at(-1)?.message).toBe('已儲存變更');
  });

  it('附件加入不了時說明是哪一個欄位與原因，留在表單，不送出其他變更', async () => {
    rejectAttachments('ATTACHMENT_TOO_LARGE');
    render(CaseForm, { caseId: 1 });
    await screen.findByLabelText(/^姓名\s*\*$/);
    await chooseGenogram();
    await fireEvent.click(screen.getByRole('button', { name: '儲存變更' }));

    const alert = await screen.findByText(/^家庭圖：/);
    expect(alert).toHaveTextContent('上限');
    expect(screen.queryByText(/發生未預期的問題/)).not.toBeInTheDocument();
    expect(calls('update_case')).toHaveLength(0);
    expect(goto).not.toHaveBeenCalled();
    // 可以再儲存一次
    expect(screen.getByRole('button', { name: '儲存變更' })).toBeEnabled();
  });

  it('自己的個案代號不算重複', async () => {
    render(CaseForm, { caseId: 1 });
    await screen.findByLabelText(/^姓名\s*\*$/);
    await fireEvent.click(screen.getByRole('button', { name: '儲存變更' }));
    await waitFor(() => expect(calls('update_case')).toHaveLength(1));
  });

  it('開著表單時從側欄改了狀態，儲存後不會改回去', async () => {
    render(CaseForm, { caseId: 1 });
    await screen.findByLabelText(/^姓名\s*\*$/);
    await fireEvent.click(screen.getByRole('button', { name: '高' }));
    cases[0] = { ...cases[0], case_status: '結案', case_close_date: '2026-12-19' };
    window.dispatchEvent(new CustomEvent('cases-changed'));
    await waitFor(() =>
      expect(screen.getByRole('button', { name: '結案' })).toHaveAttribute('aria-pressed', 'true')
    );
    await fireEvent.click(screen.getByRole('button', { name: '儲存變更' }));
    await waitFor(() => expect(calls('update_case')).toHaveLength(1));
    expect(calls('update_case')[0][1]).toMatchObject({
      caseData: { risk_level: '高', case_status: '結案', case_close_date: '2026-12-19' }
    });
  });

  it('表單裡已經改過狀態時，保留使用者選的', async () => {
    render(CaseForm, { caseId: 1 });
    await screen.findByLabelText(/^姓名\s*\*$/);
    await fireEvent.click(screen.getByRole('button', { name: '轉介' }));
    cases[0] = { ...cases[0], case_status: '結案', case_close_date: '2026-12-19' };
    window.dispatchEvent(new CustomEvent('cases-changed'));
    await waitFor(() => expect(calls('get_case_details')).toHaveLength(2));
    await fireEvent.click(screen.getByRole('button', { name: '儲存變更' }));
    await waitFor(() => expect(calls('update_case')).toHaveLength(1));
    expect(calls('update_case')[0][1]).toMatchObject({
      caseData: { case_status: '轉介', case_close_date: null }
    });
  });

  it('留下草稿後在別處改了狀態，帶回草稿時用新的狀態', async () => {
    const first = render(CaseForm, { caseId: 1 });
    await screen.findByLabelText(/^姓名\s*\*$/);
    await fireEvent.click(screen.getByRole('button', { name: '高' }));
    first.unmount();
    await waitFor(() => expect(drafts.size).toBe(1));

    cases[0] = { ...cases[0], case_status: '結案', case_close_date: '2026-12-19' };
    render(CaseForm, { caseId: 1 });
    expect(await screen.findByText('已帶入先前的草稿')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '高' })).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByRole('button', { name: '結案' })).toHaveAttribute('aria-pressed', 'true');
    expect((screen.getByLabelText('結案日期') as HTMLInputElement).value).toBe('2026-12-19');
  });

  it('取消時捨棄草稿並回到個案頁', async () => {
    render(CaseForm, { caseId: 1 });
    await screen.findByLabelText(/^姓名\s*\*$/);
    await fireEvent.click(screen.getByRole('button', { name: '低' }));
    // 個案狀態也有「取消」這個選項，下方那一個才是取消鈕
    await fireEvent.click(screen.getAllByRole('button', { name: '取消' }).at(-1)!);
    await waitFor(() => expect(String(goto.mock.calls.at(-1)?.[0])).toMatch(/\/cases\/1$/));
    expect(drafts.size).toBe(0);
    expect(calls('update_case')).toHaveLength(0);
  });
});
