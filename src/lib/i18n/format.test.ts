import { afterEach, describe, expect, it } from 'vitest';
import { setLocale } from './index.svelte.ts';
import {
  formatBytes,
  formatDate,
  formatDateTime,
  formatNumber,
  formatTime,
  formatWeekday,
  toDate
} from './format.ts';

afterEach(() => {
  setLocale('zh-TW');
});

const afternoon = new Date(2026, 11, 21, 14, 5);

// Intl 會用不換行空白分隔日期與時間，比對時視為一般空白
const plain = (text: string) => text.replace(/\s/g, ' ');

describe('日期與時間', () => {
  it('資料庫的 YYYY-MM-DD 當作本地的那一天', () => {
    const date = toDate('2026-12-21');
    expect(date?.getFullYear()).toBe(2026);
    expect(date?.getMonth()).toBe(11);
    expect(date?.getDate()).toBe(21);
  });

  it('不存在的日期與無法解析的字串回傳空白', () => {
    expect(toDate('2026-02-30')).toBeNull();
    expect(toDate('不是日期')).toBeNull();
    expect(formatDate('不是日期')).toBe('');
  });

  it('繁體中文的格式', () => {
    expect(formatDate('2026-12-21', 'short')).toBe('2026/12/21');
    expect(formatDate('2026-12-21')).toBe('2026年12月21日');
    expect(plain(formatDate('2026-12-21', 'long'))).toBe('2026年12月21日 星期一');
    expect(formatTime(afternoon)).toBe('14:05');
    expect(plain(formatDateTime(afternoon))).toBe('2026/12/21 14:05');
    expect(formatWeekday('2026-12-21')).toBe('週一');
  });

  it('切換英文後跟著改，時間維持 24 小時制', () => {
    setLocale('en');
    expect(formatDate('2026-12-21')).toBe('Dec 21, 2026');
    expect(formatTime(afternoon)).toBe('14:05');
    expect(formatWeekday('2026-12-21', 'long')).toBe('Monday');
  });
});

describe('數字與檔案大小', () => {
  it('千分位', () => {
    expect(formatNumber(1234567)).toBe('1,234,567');
  });

  it('依大小選單位', () => {
    expect(formatBytes(10)).toBe('1 KB');
    expect(formatBytes(300 * 1024)).toBe('300 KB');
    expect(formatBytes(12.5 * 1024 * 1024)).toBe('12.5 MB');
    expect(formatBytes(8 * 1024 * 1024)).toBe('8.0 MB');
    expect(formatBytes(1.5 * 1024 * 1024 * 1024)).toBe('1.50 GB');
  });
});
