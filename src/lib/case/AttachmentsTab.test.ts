import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
type DropHandler = (event: { payload: Record<string, unknown> }) => void;
let drop: DropHandler = () => {};
const unlisten = vi.fn();
vi.mock('@tauri-apps/api/webview', () => ({
  getCurrentWebview: () => ({
    onDragDropEvent: async (handler: DropHandler) => {
      drop = handler;
      return unlisten;
    }
  })
}));
const pick = vi.fn();
const save = vi.fn();
vi.mock('@tauri-apps/plugin-dialog', () => ({
  open: (...args: unknown[]) => pick(...args),
  save: (...args: unknown[]) => save(...args)
}));

import type { Session } from '#lib/types.ts';
import { problems, toasts } from '#lib/ui/toast.svelte.ts';
import type { Attachment } from './attachments.ts';
import AttachmentsTab from './AttachmentsTab.svelte';
import { forgetUploads, uploadsOf } from './uploads.svelte.ts';

const items: Attachment[] = [
  {
    reference: 'attachment:5/知情同意書.pdf',
    id: 5,
    sessionId: null,
    fileName: '知情同意書.pdf',
    mimeType: 'application/pdf',
    size: 312 * 1024,
    createdAt: '2026-11-21 14:05:00',
    original: true
  },
  {
    reference: 'attachment:6/家庭圖.png',
    id: 6,
    sessionId: 2,
    fileName: '家庭圖.png',
    mimeType: 'image/png',
    size: 148 * 1024,
    createdAt: '2026-11-28 14:05:00',
    original: false
  }
];
const sessions = [
  { id: 2, title: '第 2 次晤談', session_date: '2026-11-28' },
  { id: 1, title: '初談', session_date: '2026-11-21' }
] as Session[];

let refuse: Record<string, string>;
const onopen = vi.fn();
const onexternal = vi.fn();
const onchanged = vi.fn();

beforeEach(() => {
  refuse = {};
  toasts.length = 0;
  problems.length = 0;
  for (const mock of [invoke, pick, save, onopen, onexternal, onchanged, unlisten])
    mock.mockReset();
  invoke.mockImplementation(async (command: string, args: Record<string, unknown>) => {
    const reason = refuse[String(args.path ?? command)];
    if (reason) throw reason;
    return 'attachment:9/x';
  });
});

async function show(changes: Record<string, unknown> = {}) {
  const view = render(AttachmentsTab, {
    caseId: 1,
    caseName: '葉○珍',
    items,
    sessions,
    genogram: 'attachment:6/家庭圖.png',
    onopen,
    onexternal,
    onchanged,
    ...changes
  });
  await waitFor(() => expect(drop).toBeTypeOf('function'));
  return view;
}
const added = () =>
  invoke.mock.calls
    .filter(([command]) => command === 'add_attachment_file')
    .map(([, args]) => (args as { path: string }).path);

describe('附件分頁', () => {
  it('列出附件與所屬的紀錄，點選檔名可開啟', async () => {
    await show();
    expect(screen.getByRole('heading', { name: '附件 2' })).toBeInTheDocument();
    expect(screen.getByText('依加入時間排序')).toBeInTheDocument();
    const owner = screen.getByLabelText('家庭圖.png所屬的紀錄') as HTMLSelectElement;
    expect(owner.value).toBe('2');
    await fireEvent.click(screen.getByRole('button', { name: /^家庭圖\.png/ }));
    expect(onopen).toHaveBeenCalledWith(items[1]);
  });

  it('沒有附件時只有加入的區域', async () => {
    await show({ items: [] });
    expect(screen.getByText('拖曳檔案至此，或按 Ctrl V 貼上')).toBeInTheDocument();
    expect(screen.queryByText('依加入時間排序')).not.toBeInTheDocument();
  });

  it('一次選擇多個檔案，逐一加入', async () => {
    pick.mockResolvedValue(['/a/一.pdf', '/a/二.png']);
    await show();
    const refresh = vi.fn();
    const stop = uploadsOf(1).watch(refresh);
    await fireEvent.click(screen.getByRole('button', { name: '選擇檔案' }));
    await waitFor(() => expect(toasts.at(-1)?.message).toBe('已加入 2 個附件'));
    expect(added()).toEqual(['/a/一.pdf', '/a/二.png']);
    expect(refresh).toHaveBeenCalledTimes(1);
    stop();
  });

  it('拖曳多個檔案，其中一個不能加入時其他照常加入並說明原因', async () => {
    refuse['/a/影片.mp4'] = 'ATTACHMENT_TYPE';
    await show();
    drop({ payload: { type: 'enter', paths: ['/a/影片.mp4', '/a/二.png'] } });
    drop({ payload: { type: 'drop', paths: ['/a/影片.mp4', '/a/二.png'] } });
    const alert = await screen.findByRole('alert');
    expect(within(alert).getByText('1 個檔案未加入')).toBeInTheDocument();
    expect(alert).toHaveTextContent('「影片.mp4」：不支援此檔案類型');
    expect(added()).toHaveLength(2);
    expect(toasts.at(-1)?.message).toBe('已加入 1 個附件');
  });

  it('貼上檔案時加入；於輸入欄位貼上時不處理', async () => {
    await show();
    const clipboardData = { files: [new File(['x'], '家庭圖.png', { type: 'image/png' })] };
    const input = document.body.appendChild(document.createElement('input'));
    await fireEvent.paste(input, { clipboardData });
    input.remove();
    expect(invoke).not.toHaveBeenCalled();
    await fireEvent.paste(document.body, { clipboardData });
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith(
        'add_attachment_bytes',
        expect.anything(),
        expect.anything()
      )
    );
  });

  it('改變附件屬於哪一次紀錄', async () => {
    await show();
    const owner = screen.getByLabelText('家庭圖.png所屬的紀錄');
    expect(within(owner).getByText('初談（2026-11-21）')).toBeInTheDocument();
    await fireEvent.change(owner, { target: { value: '' } });
    expect(invoke).toHaveBeenLastCalledWith('set_attachment_session', { id: 6, sessionId: null });
    await waitFor(() => expect(onchanged).toHaveBeenCalled());
  });

  it('刪除前先確認；家庭圖另外說明', async () => {
    await show();
    await fireEvent.click(screen.getByRole('button', { name: '刪除附件 家庭圖.png' }));
    const dialog = screen.getByRole('alertdialog', { name: '刪除「家庭圖.png」？' });
    expect(dialog).toHaveTextContent('刪除後無法復原。個案資料的家庭圖將一併清空。');
    expect(invoke).not.toHaveBeenCalled();
    await fireEvent.click(within(dialog).getByRole('button', { name: '刪除附件' }));
    expect(invoke).toHaveBeenCalledWith('delete_attachment', {
      caseId: 1,
      reference: 'attachment:6/家庭圖.png'
    });
    await waitFor(() => expect(toasts.at(-1)?.message).toBe('已刪除附件'));

    // 1.x 留下的原檔會一併刪除時要說明
    await fireEvent.click(screen.getByRole('button', { name: '刪除附件 知情同意書.pdf' }));
    expect(screen.getByRole('alertdialog')).not.toHaveTextContent('家庭圖');
    expect(screen.getByRole('alertdialog')).toHaveTextContent(
      '刪除後無法復原。舊版附件資料夾中的原檔將一併刪除。'
    );
  });

  it('刪除失敗時對話框留著並說明', async () => {
    refuse.delete_attachment = 'ATTACHMENT_NOT_FOUND';
    await show();
    await fireEvent.click(screen.getByRole('button', { name: '刪除附件 知情同意書.pdf' }));
    const dialog = screen.getByRole('alertdialog');
    await fireEvent.click(within(dialog).getByRole('button', { name: '刪除附件' }));
    expect(await within(dialog).findByText('找不到檔案。')).toBeInTheDocument();
    expect(onchanged).not.toHaveBeenCalled();
  });

  it('另存檔案先選位置，取消時不寫入', async () => {
    await show();
    save.mockResolvedValueOnce(null);
    const button = screen.getByRole('button', { name: '另存檔案 知情同意書.pdf' });
    await fireEvent.click(button);
    await waitFor(() => expect(button).toBeEnabled());
    expect(invoke).not.toHaveBeenCalled();
    save.mockResolvedValueOnce('/b/同意書.pdf');
    await fireEvent.click(button);
    await waitFor(() => expect(toasts.at(-1)?.message).toBe('已另存檔案'));
    expect(invoke).toHaveBeenCalledWith('save_attachment_as', {
      reference: 'attachment:5/知情同意書.pdf',
      path: '/b/同意書.pdf'
    });
  });

  it('加入途中切換個案，剩下的檔案仍存到原本的個案，結果附上姓名', async () => {
    const release: (() => void)[] = [];
    invoke.mockImplementation(
      (_command: string, args: { path: string }) =>
        new Promise((done, refused) =>
          release.push(() => (args.path === '/a/三.pdf' ? refused('ATTACHMENT_ACCESS') : done('')))
        )
    );
    const view = await show({ caseId: 21 });
    drop({ payload: { type: 'drop', paths: ['/a/一.pdf', '/a/二.png'] } });
    await waitFor(() => expect(release).toHaveLength(1));
    // 加入途中又拖曳檔案：排到後面，不會被丟掉
    drop({ payload: { type: 'drop', paths: ['/a/三.pdf'] } });
    expect(await screen.findByText('正在加入附件 1 / 3')).toBeInTheDocument();

    // 外層的個案先變成另一位，分頁才移除
    await view.rerender({ caseId: 22, caseName: '林○明' });
    view.unmount();
    for (const count of [2, 3]) {
      release.at(-1)?.();
      await waitFor(() => expect(release).toHaveLength(count));
    }
    release.at(-1)?.();
    await waitFor(() => expect(problems).toHaveLength(1));
    const cases = invoke.mock.calls.map(([, args]) => (args as { caseId: number }).caseId);
    expect(cases).toEqual([21, 21, 21]);
    expect(toasts.map((toast) => toast.message)).toEqual(['已為「葉○珍」加入 2 個附件']);
    // 沒有加入的留在畫面上，不會自己消失
    expect(problems[0]).toMatchObject({
      title: '「葉○珍」有 1 個檔案未加入附件',
      body: '可於該個案的「附件」分頁查看原因。'
    });
    expect(onchanged).not.toHaveBeenCalled();

    // 回到原本的個案時仍看得到沒有加入的檔案
    await show({ caseId: 21 });
    expect(screen.getByRole('alert')).toHaveTextContent('「三.pdf」：無法讀寫檔案。');
  });

  it('個案刪除後，還沒加入的檔案不再處理也不再回報', async () => {
    let finish: () => void = () => {};
    invoke.mockImplementation(() => new Promise<void>((done) => (finish = done)));
    await show({ caseId: 25 });
    drop({ payload: { type: 'drop', paths: ['/a/一.pdf', '/a/二.png'] } });
    await waitFor(() => expect(invoke).toHaveBeenCalledTimes(1));
    forgetUploads(25);
    finish();
    await new Promise((done) => setTimeout(done));
    expect(added()).toEqual(['/a/一.pdf']);
    expect(toasts).toHaveLength(0);
    expect(uploadsOf(25).progress).toBeNull();
  });

  it('選擇檔案的視窗開著時切換個案，檔案存到原本的個案', async () => {
    let choose: (paths: string[]) => void = () => {};
    pick.mockReturnValue(new Promise((done) => (choose = done)));
    const view = await show({ caseId: 23 });
    await fireEvent.click(screen.getByRole('button', { name: '選擇檔案' }));
    await view.rerender({ caseId: 24 });
    view.unmount();
    choose(['/a/一.pdf']);
    await waitFor(() => expect(invoke).toHaveBeenCalled());
    expect(invoke).toHaveBeenCalledWith('add_attachment_file', {
      path: '/a/一.pdf',
      caseId: 23,
      slot: undefined
    });
  });

  it('離開分頁後不再接收拖曳', async () => {
    const view = await show();
    view.unmount();
    expect(unlisten).toHaveBeenCalled();
  });
});
