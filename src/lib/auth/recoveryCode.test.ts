import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
const save = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ save: (...args: unknown[]) => save(...args) }));

import {
  downloadRecoveryCode,
  recoveryFileContents,
  type RecoveryCodeInfo
} from './recoveryCode.ts';

const info: RecoveryCodeInfo = {
  code: 'K7QM-4XTR-9HWD-2BNF-6YJC-P3VA',
  path: 'D:\\TheraNotes\\TheraNotes.tndb',
  date: '2026-12-19',
  kind: 'created'
};

beforeEach(() => {
  invoke.mockReset();
  save.mockReset();
});

describe('還原碼文字檔', () => {
  it('內容包含還原碼、資料庫位置、日期與保存提醒', () => {
    const text = recoveryFileContents(info);
    expect(text).toContain('K7QM-4XTR-9HWD-2BNF-6YJC-P3VA');
    expect(text).toContain('資料庫　D:\\TheraNotes\\TheraNotes.tndb');
    expect(text).toContain('建立於 2026-12-19');
    expect(text).toContain('持有還原碼即可開啟資料庫，請與密碼分開保存。');
    expect(recoveryFileContents({ ...info, kind: 'updated' })).toContain('更新於 2026-12-19');
  });

  it('預設存到後端給的資料夾（不是資料庫資料夾），再把內容交給後端寫入', async () => {
    invoke.mockImplementation(async (command: string) =>
      command === 'recovery_code_save_dir' ? 'C:\\Users\\me\\Documents' : null
    );
    save.mockResolvedValue('C:\\Users\\me\\Documents\\code.txt');

    expect(await downloadRecoveryCode(info)).toBe(true);
    expect(save).toHaveBeenCalledWith(
      expect.objectContaining({
        defaultPath: 'C:\\Users\\me\\Documents\\TheraNotes 還原碼 2026-12-19.txt'
      })
    );
    expect(invoke).toHaveBeenCalledWith('save_recovery_code_file', {
      path: 'C:\\Users\\me\\Documents\\code.txt',
      contents: recoveryFileContents(info)
    });
  });

  it('沒有合適的預設資料夾時只給檔名；檔名沒有副檔名時補上 .txt', async () => {
    invoke.mockResolvedValue(null);
    save.mockResolvedValue('/home/me/code');

    await downloadRecoveryCode(info);
    expect(save).toHaveBeenCalledWith(
      expect.objectContaining({ defaultPath: 'TheraNotes 還原碼 2026-12-19.txt' })
    );
    expect(invoke).toHaveBeenCalledWith(
      'save_recovery_code_file',
      expect.objectContaining({ path: '/home/me/code.txt' })
    );
  });

  it('在儲存對話框按取消就不寫檔', async () => {
    invoke.mockResolvedValue('/home/me/Documents');
    save.mockResolvedValue(null);

    expect(await downloadRecoveryCode(info)).toBe(false);
    expect(invoke).not.toHaveBeenCalledWith('save_recovery_code_file', expect.anything());
  });
});
