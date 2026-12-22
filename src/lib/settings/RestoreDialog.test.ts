import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
const openDialog = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock('@tauri-apps/plugin-dialog', () => ({
  open: (...args: unknown[]) => openDialog(...args)
}));

import RestoreDialog from './RestoreDialog.svelte';

const FILE = 'E:\\Backup\\backups\\TheraNotes_backup_20261218_080200.tndb';
const reload = vi.fn();
let info: {
  createdAt: string | null;
  cases: number | null;
  sessions: number | null;
  otherDatabase?: boolean;
  newLocation?: string;
};
let inspectError: string | null;
let restoreError: unknown;
let keptAt: string | null;

beforeEach(() => {
  info = { createdAt: '2026-12-18T08:02:00', cases: 27, sessions: 214 };
  inspectError = null;
  restoreError = null;
  keptAt = null;
  reload.mockReset();
  vi.stubGlobal('location', { reload });
  openDialog.mockReset();
  openDialog.mockResolvedValue(FILE);
  invoke.mockReset();
  invoke.mockImplementation(async (command: string) => {
    switch (command) {
      case 'get_backup_settings':
        return { backup_dir: 'E:\\Backup' };
      case 'backup_summary':
        return { count: 3, totalBytes: 1, folderExists: true };
      case 'inspect_backup':
        if (inspectError) throw inspectError;
        return info;
      case 'restore_database':
        if (restoreError) throw restoreError;
        return keptAt;
      default:
        return null;
    }
  });
});

afterEach(() => {
  vi.unstubAllGlobals();
});

const button = (name: string) => screen.getByRole('button', { name });

describe('還原資料庫（畫布 A29）', () => {
  it('從備份資料夾選檔，顯示備份時間與內容，還原後回到登入畫面', async () => {
    render(RestoreDialog, { open: true });
    await fireEvent.click(button('瀏覽'));
    expect(await screen.findByText('27 位個案、214 筆紀錄')).toBeInTheDocument();
    expect(openDialog.mock.calls[0][0].defaultPath).toBe('E:\\Backup\\backups');
    expect(screen.getByText('2026-12-18 08:02')).toBeInTheDocument();
    expect(
      screen.getByText('還原後，資料將回到此備份當時的內容。目前的資料會先自動備份，之後仍可復原。')
    ).toBeInTheDocument();
    expect(screen.getByText('還原完成後需重新登入。')).toBeInTheDocument();

    await fireEvent.click(button('還原'));
    await waitFor(() => expect(reload).toHaveBeenCalledTimes(1));
    expect(invoke).toHaveBeenCalledWith('restore_database', { backupPath: FILE });
  });

  it('原本的資料夾不在時，先說明將還原至哪裡', async () => {
    info = { ...info, cases: null, sessions: null, newLocation: 'C:\\預設\\TheraNotes.tndb' };
    render(RestoreDialog, { open: true, signedIn: false, hasCurrent: false });
    await fireEvent.click(button('瀏覽'));
    expect(await screen.findByText(/資料將還原至 C:\\預設\\TheraNotes.tndb/)).toBeInTheDocument();
  });

  it('備份來自另一個資料庫時先說明', async () => {
    info = { ...info, cases: null, sessions: null, otherDatabase: true };
    render(RestoreDialog, { open: true });
    await fireEvent.click(button('瀏覽'));
    expect(await screen.findByText(/此備份來自另一個資料庫/)).toBeInTheDocument();
  });

  it('沒看過內容之前不會還原', async () => {
    render(RestoreDialog, { open: true });
    await fireEvent.click(button('還原'));
    expect(screen.getByText('請選擇備份檔')).toBeInTheDocument();

    // 直接輸入路徑後送出：先顯示內容，再按一次才還原
    await fireEvent.input(screen.getByLabelText('備份檔'), { target: { value: FILE } });
    await fireEvent.click(button('還原'));
    expect(await screen.findByText('27 位個案、214 筆紀錄')).toBeInTheDocument();
    expect(invoke).not.toHaveBeenCalledWith('restore_database', expect.anything());
  });

  it('不能還原的檔案說明原因', async () => {
    render(RestoreDialog, { open: true });
    for (const [code, message] of [
      ['BACKUP_NOT_FOUND', '找不到此檔案。'],
      ['NOT_A_BACKUP', '此檔案不是 TheraNotes 的資料庫，或檔案不完整。'],
      ['BACKUP_IS_CURRENT', '此檔案是目前使用中的資料庫。']
    ]) {
      inspectError = code;
      await fireEvent.click(button('瀏覽'));
      expect(await screen.findByText(message)).toBeInTheDocument();
    }
    await fireEvent.click(button('還原'));
    expect(invoke).not.toHaveBeenCalledWith('restore_database', expect.anything());
  });

  it('換過密碼或尚未登入而讀不到內容時，提醒使用備份當時的密碼', async () => {
    info = { ...info, cases: null, sessions: null };
    const { unmount } = render(RestoreDialog, { open: true });
    await fireEvent.click(button('瀏覽'));
    expect(await screen.findByText('無法以目前的密碼讀取')).toBeInTheDocument();
    expect(screen.getByText('還原完成後需重新登入，並使用備份當時的密碼。')).toBeInTheDocument();
    unmount();

    render(RestoreDialog, { open: true, signedIn: false, hasCurrent: false });
    await fireEvent.click(button('瀏覽'));
    expect(await screen.findByText('登入後方可查看')).toBeInTheDocument();
    // 找不到資料庫時沒有目前的資料，不說會先備份
    expect(screen.getByText('還原後，資料將回到此備份當時的內容。')).toBeInTheDocument();
  });

  it('備份資料夾無法使用時，說明還原前的資料放在哪裡，再重新登入', async () => {
    keptAt = 'D:\\TheraNotes\\backups\\TheraNotes_before_restore_20261222_080200.tndb';
    render(RestoreDialog, { open: true });
    await fireEvent.click(button('瀏覽'));
    await screen.findByText('27 位個案、214 筆紀錄');
    await fireEvent.click(button('還原'));
    expect(await screen.findByRole('dialog', { name: '還原完成' })).toBeInTheDocument();
    expect(screen.getByText(keptAt)).toBeInTheDocument();
    expect(reload).not.toHaveBeenCalled();
    expect(button('重新登入')).toHaveFocus();
    await fireEvent.click(button('重新登入'));
    expect(reload).toHaveBeenCalledTimes(1);
  });

  it('還原失敗時說明資料沒有變動；連線已關閉時只能重新登入', async () => {
    restoreError = {
      code: 'RESTORE_FAILED',
      detail: 'No space left on device (os error 28)',
      signedOut: false
    };
    render(RestoreDialog, { open: true });
    await fireEvent.click(button('瀏覽'));
    await screen.findByText('27 位個案、214 筆紀錄');
    await fireEvent.click(button('還原'));
    const alert = await screen.findByRole('alert');
    expect(alert).toHaveTextContent('目前的資料沒有變動。');
    expect(alert).toHaveTextContent('磁碟空間不足');
    expect(reload).not.toHaveBeenCalled();

    restoreError = { code: 'RESTORE_FAILED', detail: '檔案使用中', signedOut: true };
    await fireEvent.click(button('還原'));
    await fireEvent.click(await screen.findByRole('button', { name: '重新登入' }));
    expect(screen.queryByRole('button', { name: '取消' })).not.toBeInTheDocument();
    expect(reload).toHaveBeenCalledTimes(1);
  });
});
