import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
const exit = vi.fn();
type CloseEvent = { preventDefault: () => void };
let requestClose: (event: CloseEvent) => Promise<void>;
let onProgress: (event: { payload: number }) => void;
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock('@tauri-apps/api/event', () => ({
  listen: async (_name: string, handler: typeof onProgress) => {
    onProgress = handler;
    return () => {};
  }
}));
vi.mock('@tauri-apps/api/window', () => ({
  getCurrentWindow: () => ({
    onCloseRequested: async (handler: typeof requestClose) => {
      requestClose = handler;
      return () => {};
    }
  })
}));
vi.mock('@tauri-apps/plugin-process', () => ({ exit: (...args: unknown[]) => exit(...args) }));

import ClosingBackup from './ClosingBackup.svelte';
import { createDraft } from '#lib/drafts.ts';
import { problems, toasts } from '#lib/ui/toast.svelte.ts';
import { withoutClosing } from './closeGuard.ts';

let due: boolean;
let finish: () => void;
let failBackup: () => void;

beforeEach(() => {
  due = true;
  exit.mockReset();
  invoke.mockReset();
  invoke.mockImplementation((command: string) => {
    if (command === 'backup_due_on_exit') return Promise.resolve(due);
    return new Promise<void>((resolve, reject) => {
      finish = resolve;
      failBackup = () => reject('找不到路徑');
    });
  });
});

function close() {
  const event = { preventDefault: vi.fn() };
  const handled = requestClose(event);
  return { event, handled };
}

describe('關閉時備份（畫布 A46）', () => {
  it('不需要備份時直接關閉', async () => {
    due = false;
    render(ClosingBackup);
    const { event, handled } = close();
    await handled;
    expect(event.preventDefault).not.toHaveBeenCalled();
    expect(screen.queryByText('備份完成後將自動關閉 TheraNotes。')).not.toBeInTheDocument();
  });

  it('關閉前先存好草稿；存不進去時先說明，再關閉一次才關閉', async () => {
    due = false;
    render(ClosingBackup);
    const draft = createDraft({ kind: 'new_case' });
    const usual = invoke.getMockImplementation()!;
    let broken = false;
    const written: unknown[] = [];
    invoke.mockImplementation((command: string, args?: { content: string }) => {
      if (command === 'discard_draft') return Promise.resolve(null);
      if (command !== 'save_draft') return usual(command);
      if (broken) return Promise.reject('database is locked');
      written.push(args?.content);
      return Promise.resolve(null);
    });

    draft.save('剛輸入的內容');
    const first = close();
    await first.handled;
    expect(written).toEqual(['剛輸入的內容']);
    expect(first.event.preventDefault).not.toHaveBeenCalled();

    broken = true;
    draft.save('存不進去的內容');
    const second = close();
    await second.handled;
    expect(second.event.preventDefault).toHaveBeenCalled();
    expect(problems.map((problem) => problem.title)).toEqual(['草稿無法儲存']);

    const third = close();
    await third.handled;
    expect(third.event.preventDefault).not.toHaveBeenCalled();
    problems.splice(0);
    await draft.discard();
  });

  it('備份期間顯示進度，完成後關閉；期間再按關閉不會重複備份', async () => {
    render(ClosingBackup);
    const { event, handled } = close();
    expect(await screen.findByText('備份完成後將自動關閉 TheraNotes。')).toBeInTheDocument();
    expect(event.preventDefault).toHaveBeenCalled();
    expect(screen.getByRole('dialog', { name: '正在備份' })).toBeInTheDocument();
    onProgress({ payload: 60 });
    await waitFor(() =>
      expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '60')
    );
    const again = close();
    await again.handled;
    expect(again.event.preventDefault).toHaveBeenCalled();
    expect(exit).not.toHaveBeenCalled();
    finish();
    await handled;
    expect(exit).toHaveBeenCalledWith(0);
    expect(invoke.mock.calls.filter(([command]) => command === 'auto_backup_on_exit')).toHaveLength(
      1
    );
  });

  it('還原或修改密碼進行到一半時不關閉，做完後才可以', async () => {
    due = false;
    render(ClosingBackup);
    let done = () => {};
    const work = withoutClosing(() => new Promise<void>((resolve) => (done = resolve)));
    const during = close();
    await during.handled;
    expect(during.event.preventDefault).toHaveBeenCalled();
    done();
    await work;
    // 工作失敗也要放行
    await withoutClosing(() => Promise.reject(new Error('失敗'))).catch(() => {});
    const after = close();
    await after.handled;
    expect(after.event.preventDefault).not.toHaveBeenCalled();
  });

  it('在背景加入附件時不關閉，並說明原因', async () => {
    due = false;
    toasts.length = 0;
    render(ClosingBackup);
    let done = () => {};
    const work = withoutClosing(
      () => new Promise<void>((resolve) => (done = resolve)),
      '正在加入附件，完成後即可關閉。'
    );
    for (let times = 0; times < 2; times++) {
      const { event, handled } = close();
      await handled;
      expect(event.preventDefault).toHaveBeenCalled();
    }
    expect(toasts.map((toast) => toast.message)).toEqual(['正在加入附件，完成後即可關閉。']);
    done();
    await work;
    const { event, handled } = close();
    await handled;
    expect(event.preventDefault).not.toHaveBeenCalled();
  });

  it('可以略過備份；備份失敗也照樣關閉', async () => {
    render(ClosingBackup);
    const { handled } = close();
    await fireEvent.click(await screen.findByRole('button', { name: '略過備份並關閉' }));
    expect(exit).toHaveBeenCalledTimes(1);
    failBackup();
    await handled;
    expect(exit).toHaveBeenCalledTimes(2);
  });
});
