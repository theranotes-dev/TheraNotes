import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ ask: vi.fn(), open: vi.fn() }));

import BackupSettings from './BackupSettings.svelte';

let usage = { count: 3, totalBytes: 12.5 * 1024 * 1024 };

beforeEach(() => {
  usage = { count: 3, totalBytes: 12.5 * 1024 * 1024 };
  invoke.mockReset();
  invoke.mockImplementation(async (command: string) => {
    switch (command) {
      case 'get_backup_settings':
        return {
          enabled: true,
          backup_dir: '/backups',
          frequency: 'weekly',
          keep_days: 30,
          keep_count: 7,
          last_backup_time: null
        };
      case 'backup_summary':
        return usage;
      case 'cleanup_old_backups':
        usage = { count: 2, totalBytes: 8 * 1024 * 1024 };
        return 1;
      default:
        return null;
    }
  });
});

describe('BackupSettings 的保留份數', () => {
  it('以份數設定保留，並顯示目前份數與占用空間', async () => {
    render(BackupSettings);

    const input = await screen.findByLabelText('保留份數');
    expect(input).toHaveValue(7);
    expect(screen.queryByText('保留期限（天）')).not.toBeInTheDocument();
    expect(await screen.findByText('目前 3 份，共 12.5 MB')).toBeInTheDocument();
    expect(invoke).toHaveBeenCalledWith('backup_summary', { backupDir: '/backups' });
  });

  it('清理時傳入保留份數，完成後更新占用空間', async () => {
    render(BackupSettings);
    await screen.findByText('目前 3 份，共 12.5 MB');

    await fireEvent.click(screen.getByText('立即清理舊備份'));

    expect(invoke).toHaveBeenCalledWith('cleanup_old_backups', {
      backupDir: '/backups',
      keepCount: 7
    });
    expect(await screen.findByText('目前 2 份，共 8.0 MB')).toBeInTheDocument();
  });

  it('輸入超出範圍的份數時調整為 1 到 100 再儲存', async () => {
    render(BackupSettings);
    const input = await screen.findByLabelText('保留份數');

    await fireEvent.input(input, { target: { value: '0' } });
    await fireEvent.change(input);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('save_backup_settings', {
        settings: expect.objectContaining({ keep_count: 1 })
      })
    );

    await fireEvent.input(input, { target: { value: '250' } });
    await fireEvent.change(input);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('save_backup_settings', {
        settings: expect.objectContaining({ keep_count: 100 })
      })
    );
  });

  it('資料夾內沒有備份時如實說明', async () => {
    usage = { count: 0, totalBytes: 0 };
    render(BackupSettings);
    expect(await screen.findByText('備份資料夾內目前沒有備份')).toBeInTheDocument();
  });
});
