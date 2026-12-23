import { describe, expect, it } from 'vitest';
import { errorDetail, errorText } from './errors.ts';
import { t } from './i18n/index.svelte.ts';

describe('errorText', () => {
  it('後端的代碼換成說明', () => {
    expect(errorText('NOT_SIGNED_IN')).toBe(t('error.notSignedIn'));
    expect(errorText('BACKUP_FOLDER_MISSING')).toBe(t('settings.backup.folder.missing'));
  });

  it('認得磁碟已滿、資料庫與檔案無法讀寫', () => {
    expect(errorText('database or disk is full')).toBe(t('files.error.diskFull'));
    expect(errorText('No space left on device (os error 28)')).toBe(t('files.error.diskFull'));
    expect(errorText('attempt to write a readonly database')).toBe(t('error.databaseAccess'));
    // Windows 的說明是系統的語言，只認最後的代碼
    expect(errorText('存取被拒。 (os error 5)')).toBe(t('files.error.access'));
  });

  it('資料庫檔案損毀、資料已不存在', () => {
    expect(errorText('file is not a database')).toBe(t('error.databaseDamaged'));
    expect(errorText('database disk image is malformed')).toBe(t('error.databaseDamaged'));
    expect(errorText('Query returned no rows')).toBe(t('error.notFound'));
  });

  it('不認得的訊息不原樣顯示', () => {
    expect(errorText('UNIQUE constraint failed: cases.client_id')).toBe(t('error.unexpected'));
    expect(errorText(new Error('boom'))).toBe(t('error.unexpected'));
    expect(errorText(undefined)).toBe(t('error.unexpected'));
  });
});

describe('errorDetail', () => {
  it('認得的代碼換成說明，其他的照原樣，方便查問題', () => {
    expect(errorDetail('DATABASE_PENDING_WRITES')).toBe(t('error.databasePendingWrites'));
    expect(errorDetail('disk I/O error')).toBe('disk I/O error');
  });
});
