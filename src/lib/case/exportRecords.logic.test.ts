import { describe, expect, it } from 'vitest';
import type { Session } from '#lib/types.ts';
import {
  dateRange,
  exportErrorText,
  exportFileName,
  formatOf,
  idsBetween,
  recentIds,
  sameIds
} from './exportRecords.ts';

function session(id: number, date: string, title = `第 ${id} 次晤談`, time = '14:00'): Session {
  return { id, case_id: 1, session_date: date, session_time: time, title } as Session;
}

const sessions = [
  session(1, '2026-11-21', '初談'),
  session(4, '2026-12-12'),
  session(2, '2026-11-28'),
  session(3, '2026-12-05'),
  session(5, '2026-12-19')
];

describe('匯出紀錄的選擇', () => {
  it('最近幾次依晤談日期，不依建立順序', () => {
    expect(recentIds(sessions)).toEqual([5, 4, 3]);
    expect(recentIds(sessions.slice(0, 2))).toEqual([4, 1]);
  });

  it('自訂範圍包含起日與迄日當天，沒填的一邊不限制', () => {
    expect(idsBetween(sessions, '2026-11-28', '2026-12-05').sort()).toEqual([2, 3]);
    expect(idsBetween(sessions, '', '2026-11-28').sort()).toEqual([1, 2]);
    expect(idsBetween(sessions, '2026-12-12', '').sort()).toEqual([4, 5]);
    expect(idsBetween(sessions, '2026-12-19', '2026-11-21')).toEqual([]);
  });

  it('找出最早與最晚的日期', () => {
    expect(dateRange(sessions)).toEqual({ from: '2026-11-21', to: '2026-12-19' });
    expect(dateRange([])).toEqual({ from: '', to: '' });
  });

  it('比較選擇是否相同，不管順序', () => {
    expect(sameIds(new Set([1, 2]), [2, 1])).toBe(true);
    expect(sameIds(new Set([1, 2]), [1])).toBe(false);
    expect(sameIds(new Set([1]), [2])).toBe(false);
  });
});

describe('預設的檔名', () => {
  const item = { client_id: 'T001', name: '測試甲' };
  const today = new Date(2026, 11, 22);

  it('一筆時用該筆的標題，多筆時用最早與最晚的標題', () => {
    expect(exportFileName(item, [sessions[0]], 'pdf', today)).toBe(
      'T001_測試甲_初談_2026-12-22.pdf'
    );
    expect(exportFileName(item, sessions, 'docx', today)).toBe(
      'T001_測試甲_初談-第 5 次晤談_2026-12-22.docx'
    );
  });

  it('換掉檔名不接受的字元，太長的標題截短', () => {
    const long = session(9, '2026-12-01', 'A/B:C?' + '很'.repeat(80));
    const name = exportFileName({ client_id: '113\\02', name: '測"試' }, [long], 'txt', today);
    expect(name).toBe(`113_02_測_試_A_B_C_${'很'.repeat(24)}_2026-12-22.txt`);
  });

  it('沒有標題的紀錄寫未命名', () => {
    expect(exportFileName(item, [session(1, '2026-12-01', '  ')], 'txt', today)).toBe(
      'T001_測試甲_未命名_2026-12-22.txt'
    );
  });
});

it('在儲存視窗改了副檔名時，照檔名的格式匯出', () => {
  expect(formatOf('/a/紀錄.pdf', 'docx')).toBe('pdf');
  expect(formatOf('D:\\a\\紀錄.TXT', 'docx')).toBe('txt');
  expect(formatOf('/a/紀錄', 'docx')).toBe('docx');
  expect(formatOf('/a.pdf/紀錄', 'docx')).toBe('docx');
  expect(formatOf('/a/紀錄.doc', 'txt')).toBe('txt');
});

it('失敗的原因說明下一步，不顯示代碼', () => {
  expect(exportErrorText('EXPORT_FOLDER')).toBe('找不到選擇的資料夾，請重新選擇儲存位置。');
  expect(exportErrorText('EXPORT_ACCESS')).toMatch(/未於其他程式中開啟/);
  expect(exportErrorText('Something else')).toBe('檔案未能產生，請再試一次。');
});
