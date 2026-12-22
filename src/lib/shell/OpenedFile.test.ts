import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
let arrive: () => void;
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock('@tauri-apps/api/event', () => ({
  listen: async (_name: string, handler: () => void) => {
    arrive = handler;
    return () => {};
  }
}));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }));
const startOver = vi.fn();
vi.mock('./startOver.ts', () => ({ startOver: () => startOver() }));

import { authFlow, holdScreen } from '#lib/auth/authFlow.svelte.ts';
import { createDraft } from '#lib/drafts.ts';
import { isAuthenticated } from '#lib/stores/authStore.ts';
import { problems } from '#lib/ui/toast.svelte.ts';
import { withoutClosing } from './closeGuard.ts';
import OpenedFile from './OpenedFile.svelte';

const file = (fields: Record<string, unknown> = {}) => ({
  path: '/資料/工作用.tndb',
  name: '工作用.tndb',
  current: false,
  refusal: null,
  ...fields
});
let opened: ReturnType<typeof file> | null;
let failing: string | null;

beforeEach(() => {
  opened = null;
  failing = null;
  authFlow.occupied = authFlow.missing = false;
  problems.length = 0;
  isAuthenticated.set(false);
  startOver.mockReset();
  invoke.mockReset();
  invoke.mockImplementation(async (command: string) => {
    if (command === failing) throw '失敗';
    if (command === 'take_opened_file') {
      const found = opened;
      opened = null;
      return found;
    }
    if (command === 'database_location') return { exists: true };
    if (command === 'inspect_backup') {
      return { createdAt: '2026-12-22T09:30:00', cases: null, sessions: null };
    }
    return null;
  });
});

const switched = () =>
  invoke.mock.calls
    .filter(([command]) => command === 'set_existing_db_path')
    .map(([, args]) => args);

describe('從檔案總管或 Finder 開啟 .tndb', () => {
  it('還沒登入時直接改用，回到登入頁', async () => {
    opened = file();
    render(OpenedFile);
    await waitFor(() => expect(startOver).toHaveBeenCalledOnce());
    expect(switched()).toEqual([{ dbFilePath: '/資料/工作用.tndb' }]);
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });

  it('正在解鎖或保存還原碼時先等，做完才處理', async () => {
    authFlow.occupied = true;
    opened = file();
    render(OpenedFile);
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(invoke).not.toHaveBeenCalled();
    authFlow.occupied = false;
    await waitFor(() => expect(startOver).toHaveBeenCalledOnce());
  });

  it('已登入時先詢問：取消就維持原樣，確認才改用', async () => {
    isAuthenticated.set(true);
    render(OpenedFile);
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('take_opened_file'));
    opened = file();
    arrive();
    let dialog = within(await screen.findByRole('dialog', { name: '改用另一個資料庫？' }));
    expect(dialog.getByText('/資料/工作用.tndb')).toBeInTheDocument();
    await fireEvent.click(dialog.getByRole('button', { name: '取消' }));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(switched()).toEqual([]);

    opened = file();
    arrive();
    dialog = within(await screen.findByRole('dialog'));
    await fireEvent.click(dialog.getByRole('button', { name: '改用此資料庫' }));
    await waitFor(() => expect(startOver).toHaveBeenCalledOnce());
    expect(switched()).toHaveLength(1);
  });

  it('剛輸入的內容存不成草稿時不改用，並說明', async () => {
    isAuthenticated.set(true);
    failing = 'save_draft';
    const draft = createDraft({ kind: 'new_session', caseId: 1 });
    draft.save('寫到一半');
    opened = file();
    render(OpenedFile);
    await fireEvent.click(await screen.findByRole('button', { name: '改用此資料庫' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('尚未改用其他資料庫');
    expect(switched()).toEqual([]);
    expect(startOver).not.toHaveBeenCalled();
    failing = null;
    await draft.discard();
  });

  it('匯出、備份等工作進行時不改用', async () => {
    isAuthenticated.set(true);
    opened = file();
    render(OpenedFile);
    const button = await screen.findByRole('button', { name: '改用此資料庫' });
    let done = () => {};
    const work = withoutClosing(() => new Promise<void>((resolve) => (done = resolve)));
    await fireEvent.click(button);
    expect(await screen.findByRole('alert')).toHaveTextContent('有工作正在進行');
    expect(switched()).toEqual([]);
    done();
    await work;
    await fireEvent.click(button);
    await waitFor(() => expect(startOver).toHaveBeenCalledOnce());
  });

  it('備份檔改以還原的方式處理，並先帶入檔案', async () => {
    opened = file({ path: '/備份/TheraNotes_backup_20261222_093000.tndb', refusal: 'BACKUP' });
    render(OpenedFile);
    const dialog = within(await screen.findByRole('dialog', { name: '還原資料庫' }));
    expect(dialog.getByText(/此檔案是備份/)).toBeInTheDocument();
    expect(dialog.getByRole('textbox')).toHaveValue('/備份/TheraNotes_backup_20261222_093000.tndb');
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('inspect_backup', {
        path: '/備份/TheraNotes_backup_20261222_093000.tndb'
      })
    );
    expect(switched()).toEqual([]);
  });

  it('還原視窗開著時再開啟另一個備份，改為讀取後面這一個', async () => {
    // 瀏覽器關閉 <dialog> 後，close 事件晚一步才到
    HTMLDialogElement.prototype.showModal = function () {
      this.setAttribute('open', '');
    };
    HTMLDialogElement.prototype.close = function () {
      this.removeAttribute('open');
      setTimeout(() => this.dispatchEvent(new Event('close')));
    };
    opened = file({ path: '/備份/週一.tndb', refusal: 'BACKUP' });
    render(OpenedFile);
    expect(await screen.findByRole('textbox')).toHaveValue('/備份/週一.tndb');
    opened = file({ path: '/備份/週二.tndb', refusal: 'BACKUP' });
    arrive();
    await waitFor(() => expect(screen.getByRole('textbox')).toHaveValue('/備份/週二.tndb'));
    expect(invoke).toHaveBeenLastCalledWith('inspect_backup', { path: '/備份/週二.tndb' });
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(screen.getByRole('textbox')).toHaveValue('/備份/週二.tndb');
    Reflect.deleteProperty(HTMLDialogElement.prototype, 'showModal');
    Reflect.deleteProperty(HTMLDialogElement.prototype, 'close');
  });

  it('草稿存不進去時先說明，再開啟一次才進入還原', async () => {
    isAuthenticated.set(true);
    failing = 'save_draft';
    const draft = createDraft({ kind: 'new_session', caseId: 1 });
    draft.save('寫到一半');
    opened = file({ refusal: 'BACKUP' });
    render(OpenedFile);
    await waitFor(() => expect(problems).toHaveLength(1));
    expect(problems[0].body).toContain('請先複製至其他地方');
    // 看完說明、關閉訊息之後再開啟一次也要能繼續
    problems.length = 0;
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    opened = file({ refusal: 'BACKUP' });
    arrive();
    expect(await screen.findByRole('dialog', { name: '還原資料庫' })).toBeInTheDocument();
    failing = null;
    await draft.discard();
  });

  it('還原碼還在畫面上時先等，收起後才處理', async () => {
    isAuthenticated.set(true);
    const release = holdScreen();
    opened = file();
    render(OpenedFile);
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    release();
    expect(await screen.findByRole('dialog', { name: '改用另一個資料庫？' })).toBeInTheDocument();
  });

  it('原本找不到的資料庫回來後再開啟，重新讀取', async () => {
    authFlow.missing = true;
    opened = file({ current: true });
    render(OpenedFile);
    await waitFor(() => expect(startOver).toHaveBeenCalledOnce());
    expect(switched()).toEqual([]);
  });

  it.each([
    ['NOT_A_DATABASE', '不是 TheraNotes 資料庫'],
    ['TEMPORARY', '位於暫存資料夾'],
    ['UNREADABLE', '無法讀取此檔案'],
    ['NOT_WRITABLE', '無法寫入'],
    ['NOT_FOUND', '找不到此檔案'],
    ['UNFINISHED_UPGRADE', '升級未完成']
  ])('不能開啟時說明原因，不變更位置：%s', async (refusal, text) => {
    opened = file({ refusal });
    render(OpenedFile);
    const dialog = within(await screen.findByRole('dialog', { name: '無法開啟「工作用.tndb」' }));
    expect(dialog.getByText(new RegExp(text))).toBeInTheDocument();
    expect(dialog.getByText('資料庫位置沒有變更。')).toBeInTheDocument();
    await fireEvent.click(dialog.getByRole('button', { name: '關閉' }));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(switched()).toEqual([]);
    expect(startOver).not.toHaveBeenCalled();
  });

  it('就是目前的資料庫時不做任何事；改用失敗時說明', async () => {
    opened = file({ current: true });
    render(OpenedFile);
    await waitFor(() => expect(opened).toBeNull());
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(startOver).not.toHaveBeenCalled();
    failing = 'set_existing_db_path';
    opened = file();
    arrive();
    expect(
      await screen.findByRole('dialog', { name: '無法開啟「工作用.tndb」' })
    ).toHaveTextContent('無法變更資料庫位置');
    expect(startOver).not.toHaveBeenCalled();
  });
});
