import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
const openDialog = vi.fn();
const saveDialog = vi.fn();
let onProgress: ((event: { payload: number }) => void) | undefined;
const unlisten = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock('@tauri-apps/api/event', () => ({
  listen: async (_name: string, handler: typeof onProgress) => {
    onProgress = handler;
    return unlisten;
  }
}));
vi.mock('@tauri-apps/plugin-dialog', () => ({
  open: (...args: unknown[]) => openDialog(...args),
  save: (...args: unknown[]) => saveDialog(...args)
}));

import { dismissAllToasts, toasts } from '#lib/ui/toast.svelte.ts';
import type { BackupSettings as Settings, BackupSummary } from './backup.ts';
import BackupSettings from './BackupSettings.svelte';

const DEFAULT = 'C:\\Users\\測試\\.theranotes\\backups\\TheraNotes-01020304';

let stored: Settings;
let summary: BackupSummary;
let legacy: { path: string; count: number; notMoved: number; syncDeletion: boolean };
let fail: Record<string, unknown>;

beforeEach(() => {
  dismissAllToasts();
  const today = new Date();
  today.setHours(8, 2, 0, 0);
  stored = {
    enabled: true,
    backup_dir: 'E:\\Backup\\TheraNotes',
    default_folder: DEFAULT,
    frequency: 'on_exit',
    keep_count: 7,
    last_backup_time: today.toISOString(),
    last_manual_backup_time: null,
    last_failure: null
  };
  summary = { count: 7, totalBytes: 612 * 1024 * 1024, folderExists: true };
  legacy = { path: 'D:\\TheraNotes\\attachments', count: 0, notMoved: 0, syncDeletion: false };
  fail = {};
  openDialog.mockReset();
  saveDialog.mockReset();
  unlisten.mockReset();
  invoke.mockReset();
  invoke.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
    if (command in fail) throw fail[command];
    switch (command) {
      case 'get_backup_settings':
        return { ...stored };
      case 'save_backup_settings':
        stored = { ...stored, ...(args.settings as Partial<Settings>) };
        return { ...stored };
      case 'backup_summary':
        return summary;
      case 'legacy_attachment_folder':
        return legacy;
      case 'security_info':
        return {
          passwordChangedAt: '2026-09-02',
          recoveryIssuedAt: '2026-09-02',
          hasRecoveryCode: true
        };
      case 'database_location':
        return { path: 'D:\\TheraNotes\\TheraNotes.tndb' };
      case 'delete_legacy_attachment_originals': {
        const removed = legacy.count;
        legacy = { ...legacy, count: 0 };
        return removed;
      }
      default:
        return null;
    }
  });
});

const saves = () =>
  invoke.mock.calls
    .filter(([command]) => command === 'save_backup_settings')
    .map(([, args]) => args.settings);

async function open() {
  render(BackupSettings);
  await screen.findByRole('heading', { name: '自動備份' });
}

describe('設定「備份與加密」', () => {
  it('照畫布 A19 顯示各區塊與文字', async () => {
    await open();
    for (const name of ['自動備份', '備份與還原', '資料庫密碼']) {
      expect(await screen.findByRole('heading', { name })).toBeInTheDocument();
    }
    expect(screen.getByRole('checkbox', { name: '啟用自動備份' })).toBeChecked();
    const frequency = screen.getByRole('group', { name: '備份頻率' });
    expect(
      within(frequency)
        .getAllByRole('button')
        .map((button) => button.textContent?.trim())
    ).toEqual(['每次啟動時', '每次關閉時', '每天一次', '每週一次']);
    expect(within(frequency).getByRole('button', { name: '每次關閉時' })).toHaveAttribute(
      'aria-pressed',
      'true'
    );
    expect(screen.getByText('E:\\Backup\\TheraNotes')).toBeInTheDocument();
    expect(screen.getByText('建議選擇與資料庫不同的磁碟，例如外接硬碟。')).toBeInTheDocument();
    expect(screen.getByLabelText('保留份數')).toHaveValue('7');
    expect(screen.getByText('超過份數時，自動刪除最舊的備份。')).toBeInTheDocument();
    const backup = screen.getByRole('region', { name: '備份與還原' });
    expect(within(backup).getByText('上次備份 今天 08:02')).toBeInTheDocument();
    expect(await screen.findByText('目前保留 7 份備份，共占用 612 MB。')).toBeInTheDocument();
    expect(await screen.findByText('上次修改 2026-09-02')).toBeInTheDocument();
    expect(screen.getByText('還原碼 建立於 2026-09-02')).toBeInTheDocument();
    // 沒有舊附件時不顯示這一塊
    expect(screen.queryByText('舊版附件資料夾')).not.toBeInTheDocument();
  });

  it('改了就存；停用後收起選項但保留設定', async () => {
    await open();
    await fireEvent.click(screen.getByRole('button', { name: '每天一次' }));
    await waitFor(() => expect(stored.frequency).toBe('daily'));
    await fireEvent.click(screen.getByRole('checkbox', { name: '啟用自動備份' }));
    await waitFor(() => expect(stored.enabled).toBe(false));
    expect(screen.queryByText('備份頻率')).not.toBeInTheDocument();
    expect(saves().at(-1)).toEqual({
      enabled: false,
      backup_dir: 'E:\\Backup\\TheraNotes',
      frequency: 'daily',
      keep_count: 7
    });
  });

  it('還沒選過資料夾時顯示預設的位置，並說明解除安裝後仍會保留', async () => {
    stored = { ...stored, enabled: false, backup_dir: null };
    await open();
    await fireEvent.click(screen.getByRole('checkbox', { name: '啟用自動備份' }));
    expect(await screen.findByText(DEFAULT)).toBeInTheDocument();
    expect(screen.getByText(/解除安裝程式後仍會保留/)).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: '改用預設位置' })).not.toBeInTheDocument();
    await waitFor(() => expect(stored.enabled).toBe(true));
    expect(stored.backup_dir).toBeNull();
    expect(invoke).toHaveBeenCalledWith('backup_summary', { backupDir: null });
  });

  it('選過其他資料夾時可以改回預設的位置', async () => {
    await open();
    await fireEvent.click(screen.getByRole('button', { name: '改用預設位置' }));
    await waitFor(() => expect(stored.backup_dir).toBeNull());
    expect(await screen.findByText(DEFAULT)).toBeInTheDocument();
    expect(invoke).toHaveBeenLastCalledWith('backup_summary', { backupDir: null });
  });

  it('資料庫旁邊還有舊版的備份時說明位置', async () => {
    stored = { ...stored, backup_dir: null };
    summary = { ...summary, earlier: { folder: 'D:\\TheraNotes\\backups', count: 3 } };
    await open();
    expect(
      await screen.findByText(
        '另有 3 份先前的備份保留於 D:\\TheraNotes\\backups，程式不會更動或刪除。'
      )
    ).toBeInTheDocument();
  });

  it('選了資料夾就存，並讀取該資料夾的備份', async () => {
    openDialog.mockResolvedValue('F:\\USB');
    await open();
    summary = { count: 0, totalBytes: 0, folderExists: true };
    await fireEvent.click(screen.getByRole('button', { name: '瀏覽' }));
    await waitFor(() => expect(stored.backup_dir).toBe('F:\\USB'));
    expect(await screen.findByText('備份資料夾內目前沒有備份。')).toBeInTheDocument();
    expect(invoke).toHaveBeenLastCalledWith('backup_summary', { backupDir: 'F:\\USB' });
  });

  it('找不到備份資料夾時說明', async () => {
    summary = { count: 0, totalBytes: 0, folderExists: false };
    await open();
    expect(
      await screen.findByText('找不到備份資料夾。請確認磁碟已連接，或重新選擇資料夾。')
    ).toBeInTheDocument();
    expect(screen.queryByText('備份資料夾內目前沒有備份。')).not.toBeInTheDocument();
  });

  it('保留份數只接受 1 到 100 的整數', async () => {
    await open();
    const input = screen.getByLabelText('保留份數');
    for (const value of ['0', '101', '3.5', '', 'abc']) {
      await fireEvent.input(input, { target: { value } });
      await fireEvent.change(input);
      expect(input).toHaveAttribute('aria-invalid', 'true');
    }
    expect(screen.getByText('請輸入 1 至 100 之間的整數。')).toBeInTheDocument();
    expect(saves()).toHaveLength(0);
    await fireEvent.input(input, { target: { value: '30' } });
    await fireEvent.change(input);
    await waitFor(() => expect(stored.keep_count).toBe(30));
  });

  it('存不了時說明原因並回到原本的設定', async () => {
    fail.save_backup_settings = 'No space left on device (os error 28)';
    await open();
    const enabled = screen.getByRole('checkbox', { name: '啟用自動備份' });
    await fireEvent.click(enabled);
    expect(await screen.findByRole('alert')).toHaveTextContent('磁碟空間不足');
    expect(enabled).toBeChecked();
    const input = screen.getByLabelText('保留份數');
    await fireEvent.input(input, { target: { value: '3' } });
    await fireEvent.change(input);
    await waitFor(() => expect(input).toHaveValue('7'));
  });

  it('開著設定頁時自動備份完成，時間與份數跟著更新', async () => {
    await open();
    await screen.findByText('目前保留 7 份備份，共占用 612 MB。');
    summary = { ...summary, count: 8 };
    window.dispatchEvent(new CustomEvent('backup-finished'));
    expect(await screen.findByText('目前保留 8 份備份，共占用 612 MB。')).toBeInTheDocument();
  });

  it('自動備份沒有完成時說明時間與原因', async () => {
    const at = new Date();
    at.setHours(18, 40, 0, 0);
    stored.last_failure = { at: at.toISOString(), detail: '存取被拒。 (os error 5)' };
    await open();
    expect(await screen.findByText('今天 18:40 的自動備份未完成')).toBeInTheDocument();
    expect(screen.getByText(/^無法讀寫檔案。/)).toBeInTheDocument();
  });

  it('自動備份因為找不到資料夾而沒有完成時，說明磁碟可能未連接', async () => {
    stored.last_failure = { at: new Date().toISOString(), detail: 'BACKUP_FOLDER_MISSING' };
    await open();
    const title = await screen.findByText(/的自動備份未完成$/);
    const notice = title.closest('[role="status"]');
    expect(notice).toHaveTextContent('找不到備份資料夾。請確認磁碟已連接，或重新選擇資料夾。');
    expect(notice).not.toHaveTextContent('BACKUP_FOLDER_MISSING');
  });
});

describe('立即備份（畫布 A28）', () => {
  async function openBackup() {
    await open();
    await screen.findByText('目前保留 7 份備份，共占用 612 MB。');
    await fireEvent.click(screen.getByRole('button', { name: '立即備份' }));
    return screen.findByRole('dialog', { name: '備份資料庫' });
  }

  it('帶入設定的資料夾，備份時顯示進度，完成後更新份數', async () => {
    let finish = () => {};
    const dialog = await openBackup();
    expect(within(dialog).getByLabelText('備份資料夾')).toHaveValue('E:\\Backup\\TheraNotes');
    expect(
      within(dialog).getByText('備份檔將加上時間戳記，不會覆蓋先前的備份。')
    ).toBeInTheDocument();

    const original = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (command: string, args: never) => {
      if (command === 'backup_database') {
        await new Promise<void>((resolve) => (finish = resolve));
        summary = { ...summary, count: 8 };
        return 'E:\\Backup\\TheraNotes\\backups\\x.tndb';
      }
      return original(command, args);
    });
    await fireEvent.click(within(dialog).getByRole('button', { name: '開始備份' }));
    const bar = await screen.findByRole('progressbar', { name: '正在備份' });
    onProgress?.({ payload: 60 });
    await waitFor(() => expect(bar).toHaveAttribute('aria-valuenow', '60'));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('backup_database', {
        backupDir: 'E:\\Backup\\TheraNotes'
      })
    );
    finish();
    await waitFor(() => expect(toasts.map((toast) => toast.message)).toEqual(['備份完成']));
    expect(await screen.findByText('目前保留 8 份備份，共占用 612 MB。')).toBeInTheDocument();
    expect(unlisten).toHaveBeenCalledTimes(1);
  });

  it('沒有改資料夾時備份到預設的位置，由程式建立', async () => {
    stored = { ...stored, backup_dir: null };
    const dialog = await openBackup();
    expect(within(dialog).getByLabelText('備份資料夾')).toHaveValue(DEFAULT);
    await fireEvent.click(within(dialog).getByRole('button', { name: '開始備份' }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('backup_database', { backupDir: null })
    );
  });

  it('失敗時留在對話框說明，可以改資料夾再試', async () => {
    fail.backup_database = 'No space left on device (os error 28)';
    const dialog = await openBackup();
    await fireEvent.click(within(dialog).getByRole('button', { name: '開始備份' }));
    expect(await within(dialog).findByRole('alert')).toHaveTextContent('磁碟空間不足');
    expect(within(dialog).getByLabelText('備份資料夾')).toHaveFocus();
    expect(within(dialog).getByRole('button', { name: '開始備份' })).toBeEnabled();
    expect(toasts).toHaveLength(0);
  });

  it('找不到資料夾時在欄位下方說明', async () => {
    fail.backup_database = 'BACKUP_FOLDER_MISSING';
    const dialog = await openBackup();
    await fireEvent.click(within(dialog).getByRole('button', { name: '開始備份' }));
    expect(
      await within(dialog).findByText('找不到備份資料夾。請確認磁碟已連接，或重新選擇資料夾。')
    ).toBeInTheDocument();
    expect(within(dialog).queryByRole('alert')).not.toBeInTheDocument();
  });

  it('磁碟空間不足時說明可以怎麼做', async () => {
    fail.backup_database = 'BACKUP_DISK_FULL';
    const dialog = await openBackup();
    await fireEvent.click(within(dialog).getByRole('button', { name: '開始備份' }));
    expect(await within(dialog).findByRole('alert')).toHaveTextContent(
      '磁碟空間不足。請清出空間，或改選其他資料夾。'
    );
  });

  it('沒有資料夾時不送出', async () => {
    const dialog = await openBackup();
    await fireEvent.input(within(dialog).getByLabelText('備份資料夾'), { target: { value: ' ' } });
    await fireEvent.click(within(dialog).getByRole('button', { name: '開始備份' }));
    expect(within(dialog).getByText('請選擇備份資料夾')).toBeInTheDocument();
    expect(invoke).not.toHaveBeenCalledWith('backup_database', expect.anything());
  });
});

describe('匯出為 .db', () => {
  it('取消選擇時不做事，完成後說明', async () => {
    await open();
    saveDialog.mockResolvedValueOnce(null).mockResolvedValueOnce('D:\\out.db');
    await fireEvent.click(screen.getByRole('button', { name: '匯出' }));
    expect(invoke).not.toHaveBeenCalledWith('export_database_as_db', expect.anything());
    await fireEvent.click(screen.getByRole('button', { name: '匯出' }));
    await waitFor(() => expect(toasts.map((toast) => toast.message)).toEqual(['已匯出為 .db']));
    expect(invoke).toHaveBeenCalledWith('export_database_as_db', { destPath: 'D:\\out.db' });
  });

  it('失敗時說明原因', async () => {
    fail.export_database_as_db = '匯出的檔案請使用 .db 副檔名';
    saveDialog.mockResolvedValue('D:\\out.tndb');
    await open();
    await fireEvent.click(screen.getByRole('button', { name: '匯出' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('無法匯出資料庫');
  });
});

describe('舊版附件資料夾', () => {
  it('仍有舊檔案時才顯示，確認後才清除', async () => {
    legacy.count = 38;
    await open();
    expect(
      await screen.findByText('38 個附件已移入資料庫，舊資料夾內的檔案已不再需要。')
    ).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: '清除舊檔案' }));
    const dialog = await screen.findByRole('alertdialog', { name: '附件已移入資料庫' });
    expect(within(dialog).getByText('D:\\TheraNotes\\attachments')).toBeInTheDocument();
    expect(invoke).not.toHaveBeenCalledWith('delete_legacy_attachment_originals');
    await fireEvent.click(within(dialog).getByRole('button', { name: '清除舊檔案' }));
    await waitFor(() =>
      expect(toasts.map((toast) => toast.message)).toEqual(['已清除 38 個舊檔案'])
    );
    await waitFor(() => expect(screen.queryByText('舊版附件資料夾')).not.toBeInTheDocument());
  });

  it('還有附件沒移入時，不說舊資料夾內的檔案都不再需要', async () => {
    legacy = { ...legacy, count: 38, notMoved: 1 };
    await open();
    // 設定頁的說明與（還沒開啟的）清除視窗各一處
    expect(
      await screen.findAllByText('1 個附件未能移入，仍留在舊資料夾，清除時不會刪除。')
    ).toHaveLength(2);
    expect(screen.queryByText(/檔案已不再需要/)).not.toBeInTheDocument();
  });

  it('「同步刪除舊檔案」預設關閉，存不了時回到原本的設定', async () => {
    legacy.count = 38;
    await open();
    const sync = await screen.findByRole('checkbox', { name: '同步刪除舊檔案' });
    expect(sync).not.toBeChecked();
    expect(sync).toHaveAccessibleDescription('刪除附件或個案時，一併刪除舊資料夾內的原檔。');
    await fireEvent.click(sync);
    expect(invoke).toHaveBeenCalledWith('set_legacy_sync_deletion', { enabled: true });
    expect(sync).toBeChecked();

    fail.set_legacy_sync_deletion = 'NOT_SIGNED_IN';
    await fireEvent.click(sync);
    expect(await screen.findByRole('alert')).toHaveTextContent('請重新登入');
    expect(sync).toBeChecked();
  });
});
