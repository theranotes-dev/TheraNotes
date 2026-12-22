import { describe, expect, it } from 'vitest';
import { backupsFolder, backupWhen, lastBackupAt } from './backup.ts';

describe('上次備份', () => {
  const auto = '2026-12-22T08:02:00+08:00';
  const manual = '2026-12-22T09:30:00+08:00';

  it('自動與手動取較晚的', () => {
    const at = (last: string | null, own: string | null) =>
      lastBackupAt({ last_backup_time: last, last_manual_backup_time: own })?.getTime() ?? null;
    expect(at(auto, manual)).toBe(new Date(manual).getTime());
    expect(at(manual, auto)).toBe(new Date(manual).getTime());
    expect(at(auto, null)).toBe(new Date(auto).getTime());
    expect(at(null, null)).toBeNull();
    expect(at('看不懂', auto)).toBe(new Date(auto).getTime());
  });

  it('今天與昨天直接說，更早的寫出日期', () => {
    const now = new Date(2026, 11, 22, 0, 5);
    expect(backupWhen(new Date(2026, 11, 22, 0, 2), now)).toBe('今天 00:02');
    expect(backupWhen(new Date(2026, 11, 21, 23, 58), now)).toBe('昨天 23:58');
    expect(backupWhen(new Date(2026, 11, 18, 8, 2), now)).toBe('2026-12-18 08:02');
  });
});

it('備份在所選資料夾底下的 backups', () => {
  expect(backupsFolder('/media/usb/')).toBe('/media/usb/backups');
  expect(backupsFolder('E:\\Backup')).toBe('E:\\Backup\\backups');
  expect(backupsFolder('E:\\')).toBe('E:\\backups');
});
