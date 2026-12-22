import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
const save = vi.fn();
vi.mock('@tauri-apps/plugin-dialog', () => ({ save: (...args: unknown[]) => save(...args) }));

import type { Session } from '#lib/types.ts';
import ExportDialog from './ExportDialog.svelte';

const item = { id: 1, client_id: 'T001', name: '測試甲' };
const sessions = [
  ['初談', '2026-11-21'],
  ['第 2 次晤談', '2026-11-28'],
  ['第 3 次晤談', '2026-12-05'],
  ['第 4 次晤談', '2026-12-12'],
  ['第 5 次晤談', '2026-12-19']
].map(([title, date], index) => ({
  id: index + 1,
  case_id: 1,
  session_date: date,
  session_time: '14:00',
  title
})) as Session[];

const onclose = vi.fn();
const onexported = vi.fn();

beforeEach(() => {
  for (const mock of [invoke, save, onclose, onexported]) mock.mockReset();
  save.mockResolvedValue('/tmp/紀錄.docx');
  invoke.mockImplementation(async (_command, { request }) => request.session_ids.length);
});

function open(props: { beforeDelete?: boolean; sessions?: Session[] } = {}) {
  render(ExportDialog, { item, sessions, onclose, onexported, ...props });
  return screen.getByRole('dialog', { name: '匯出諮商紀錄' });
}

const pressed = (name: string) =>
  screen.getByRole('button', { name }).getAttribute('aria-pressed') === 'true';
const checked = () =>
  within(screen.getByRole('group', { name: '諮商紀錄' }))
    .queryAllByRole('checkbox')
    .map((box) => (box as HTMLInputElement).checked);
const request = () => invoke.mock.calls.at(-1)?.[1].request;
const submit = () => fireEvent.click(screen.getByRole('button', { name: '匯出' }));

describe('匯出諮商紀錄', () => {
  it('照畫布 A27：預設最近 3 次、含個案基本資料、不含札記、Word', async () => {
    const dialog = open();
    expect(dialog).toHaveTextContent('共 5 筆');
    expect(dialog).toHaveTextContent('匯出的檔案不會加密，請留意存放位置。');
    expect(dialog).toHaveTextContent('已選擇 3 / 5 筆');
    expect(pressed('最近 3 次')).toBe(true);
    expect(screen.getByRole('checkbox', { name: '個案基本資料' })).toBeChecked();
    expect(screen.getByRole('checkbox', { name: '心理師札記' })).not.toBeChecked();
    expect(pressed('Word')).toBe(true);
    await submit();
    await waitFor(() => expect(onexported).toHaveBeenCalledWith(3, '/tmp/紀錄.docx'));
    expect(request()).toEqual({
      case_id: 1,
      session_ids: [3, 4, 5],
      format: 'docx',
      include_case_info: true,
      include_private_notes: false,
      include_hidden_fields: false,
      locale: 'zh-TW',
      output_path: '/tmp/紀錄.docx'
    });
    expect(onclose).toHaveBeenCalled();
  });

  it('全選、再按一次清空，個別勾選後按鈕不再標示', async () => {
    open();
    await fireEvent.click(screen.getByRole('button', { name: '全選' }));
    expect(pressed('全選')).toBe(true);
    expect(pressed('最近 3 次')).toBe(false);
    await fireEvent.click(screen.getByRole('button', { name: '全選' }));
    expect(screen.getByText('已選擇 0 / 5 筆')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '匯出' })).toBeDisabled();
    await fireEvent.click(screen.getByRole('checkbox', { name: /初談/ }));
    expect(screen.getByText('已選擇 1 / 5 筆')).toBeInTheDocument();
    expect(pressed('全選') || pressed('最近 3 次')).toBe(false);
  });

  it('自訂範圍由目前的選擇帶入日期，改日期後選擇跟著改', async () => {
    open();
    await fireEvent.click(screen.getByRole('button', { name: '自訂範圍' }));
    const from = screen.getByLabelText('起日') as HTMLInputElement;
    const to = screen.getByLabelText('迄日') as HTMLInputElement;
    expect([from.value, to.value]).toEqual(['2026-12-05', '2026-12-19']);
    await fireEvent.input(from, { target: { value: '2026-11-28' } });
    await fireEvent.change(from);
    await fireEvent.input(to, { target: { value: '2026-12-12' } });
    await fireEvent.change(to);
    expect(checked()).toEqual([false, true, true, true, false]);

    await fireEvent.input(to, { target: { value: '2026-11-01' } });
    await fireEvent.change(to);
    expect(screen.getByText('迄日不可早於起日。')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '匯出' })).toBeDisabled();
  });

  it('刪除個案前開啟時，預設全部紀錄並包含札記', async () => {
    save.mockResolvedValue('/tmp/紀錄.pdf');
    open({ beforeDelete: true });
    expect(pressed('全選')).toBe(true);
    expect(screen.getByRole('checkbox', { name: '心理師札記' })).toBeChecked();
    await fireEvent.click(screen.getByRole('button', { name: 'PDF' }));
    await submit();
    await waitFor(() => expect(onexported).toHaveBeenCalled());
    expect(request()).toMatchObject({
      format: 'pdf',
      include_private_notes: true,
      include_hidden_fields: true
    });
    expect(save.mock.calls[0][0].defaultPath).toMatch(/^T001_測試甲_初談-第 5 次晤談_.*\.pdf$/);
  });

  it('沒選儲存位置時留在視窗，不匯出', async () => {
    open();
    save.mockResolvedValue(null);
    const button = screen.getByRole('button', { name: '匯出' });
    button.focus();
    await submit();
    await waitFor(() => expect(button).toBeEnabled());
    expect(button).toHaveFocus();
    expect(invoke).not.toHaveBeenCalled();
    expect(onclose).not.toHaveBeenCalled();
  });

  it('選擇儲存位置的期間改變選擇，不影響這次匯出', async () => {
    open();
    let choose: (path: string) => void = () => {};
    save.mockReturnValue(new Promise((done) => (choose = done)));
    await submit();
    await fireEvent.click(screen.getByRole('checkbox', { name: '心理師札記' }));
    await fireEvent.click(screen.getByRole('button', { name: '全選' }));
    await fireEvent.click(screen.getByRole('button', { name: 'PDF' }));
    choose('/tmp/紀錄.docx');
    await waitFor(() => expect(onexported).toHaveBeenCalled());
    expect(request()).toMatchObject({
      session_ids: [3, 4, 5],
      format: 'docx',
      include_private_notes: false
    });
  });

  it('失敗時留在視窗並說明，選擇不變，可以再試', async () => {
    open();
    invoke.mockRejectedValueOnce('EXPORT_DISK_FULL');
    await submit();
    expect(await screen.findByText('無法匯出紀錄')).toBeInTheDocument();
    expect(screen.getByText('磁碟空間不足，請清出空間後再試。')).toBeInTheDocument();
    expect(screen.getByText('已選擇 3 / 5 筆')).toBeInTheDocument();
    await submit();
    await waitFor(() => expect(onexported).toHaveBeenCalled());
  });

  it('沒有紀錄時說明，不能匯出', () => {
    open({ sessions: [] });
    expect(screen.getByText('尚無諮商紀錄。')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '匯出' })).toBeDisabled();
  });
});
