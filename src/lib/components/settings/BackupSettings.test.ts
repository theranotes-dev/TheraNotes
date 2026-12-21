import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
const ask = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock('@tauri-apps/plugin-dialog', () => ({
  ask: (...args: unknown[]) => ask(...args),
  open: vi.fn()
}));

import BackupSettings from './BackupSettings.svelte';

let originals = 0;

beforeEach(() => {
  originals = 0;
  invoke.mockReset();
  ask.mockReset();
  invoke.mockImplementation(async (command: string) => {
    switch (command) {
      case 'get_backup_settings':
        return {
          enabled: false,
          backup_dir: '/backups',
          frequency: 'weekly',
          keep_days: 7,
          keep_count: 7,
          last_backup_time: null
        };
      case 'count_legacy_attachment_originals':
        return originals;
      case 'delete_legacy_attachment_originals': {
        const removed = originals;
        originals = 0;
        return removed;
      }
      default:
        return null;
    }
  });
});

describe('BackupSettings 的舊版附件原檔', () => {
  it('沒有原檔時不顯示', async () => {
    render(BackupSettings);
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('count_legacy_attachment_originals'));
    expect(screen.queryByText('舊版附件原檔')).not.toBeInTheDocument();
  });

  it('確認後刪除原檔，完成後區塊消失', async () => {
    originals = 3;
    ask.mockResolvedValue(true);
    render(BackupSettings);

    await fireEvent.click(await screen.findByText('刪除原檔'));
    expect(ask.mock.calls[0][0]).toContain('3 個');
    await waitFor(() => expect(screen.getByText('已刪除 3 個舊版附件原檔')).toBeInTheDocument());
    expect(screen.queryByText('舊版附件原檔')).not.toBeInTheDocument();
  });

  it('取消時不刪除', async () => {
    originals = 2;
    ask.mockResolvedValue(false);
    render(BackupSettings);

    await fireEvent.click(await screen.findByText('刪除原檔'));
    await waitFor(() => expect(ask).toHaveBeenCalled());
    expect(invoke).not.toHaveBeenCalledWith('delete_legacy_attachment_originals');
    expect(screen.getByText('舊版附件原檔')).toBeInTheDocument();
  });
});
