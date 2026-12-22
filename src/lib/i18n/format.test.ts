import { afterEach, describe, expect, it } from 'vitest';
import { dateDisplay } from './dateFormat.svelte.ts';
import { setLocale } from './index.svelte.ts';
import {
  datePattern,
  formatBytes,
  formatDate,
  formatDateTime,
  formatDayHeading,
  formatList,
  formatMonth,
  formatNumber,
  formatTime,
  formatWeekday,
  formatWeekdayBrief,
  formatYmd,
  parseDateText,
  toDate
} from './format.ts';

afterEach(() => {
  setLocale('zh-TW');
  dateDisplay.format = 'iso';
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
    expect(formatDateTime(afternoon)).toBe('2026-12-21 14:05');
    expect(formatWeekday('2026-12-21')).toBe('週一');
  });

  it('切換英文後跟著改，時間維持 24 小時制', () => {
    setLocale('en');
    expect(formatDate('2026-12-21')).toBe('Dec 21, 2026');
    expect(formatTime(afternoon)).toBe('14:05');
    expect(formatWeekday('2026-12-21', 'long')).toBe('Monday');
  });

  it('月份、星期與並列項目依語言換寫法', () => {
    expect(formatDayHeading('2026-12-21')).toBe('12 月 21 日　週一');
    expect(formatMonth('2026-12-21')).toBe('12');
    expect(formatWeekdayBrief('2026-12-22')).toBe('二');
    expect(formatList(['甲', '乙'])).toBe('甲、乙');
    setLocale('en');
    expect(formatDayHeading('2026-12-21')).toBe('Mon, Dec 21');
    expect(formatMonth('2026-12-21')).toBe('Dec');
    expect(formatMonth('2026-12-21', 'long')).toBe('December');
    // 單一字母分不出週二（Tue）與週四（Thu）
    expect(formatWeekdayBrief('2026-12-22')).toBe('Tue');
    expect(formatList(['A', 'B'])).toBe('A, B');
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
    expect(formatBytes(8 * 1024 * 1024)).toBe('8 MB');
    expect(formatBytes(1.5 * 1024 * 1024 * 1024)).toBe('1.50 GB');
  });
});

describe('設定頁的日期格式', () => {
  it('三種寫法，預設與 1.x 相同', () => {
    expect(formatYmd('2026-12-19')).toBe('2026-12-19');
    expect(formatYmd('2026-12-19', 'slash')).toBe('2026/12/19');
    expect(formatYmd('2026-12-19', 'roc')).toBe('115/12/19');
    expect(formatYmd(new Date(2026, 0, 5), 'roc')).toBe('115/01/05');
  });

  it('跟著目前選的格式，日期加時間也一樣', () => {
    dateDisplay.format = 'slash';
    expect(formatYmd('2026-12-19')).toBe('2026/12/19');
    expect(formatDateTime(afternoon)).toBe('2026/12/21 14:05');
    dateDisplay.format = 'roc';
    expect(formatDateTime(afternoon)).toBe('115/12/21 14:05');
  });

  it('民國元年以前寫西元年，無法解析的字串原樣顯示', () => {
    expect(formatYmd('1911-12-31', 'roc')).toBe('1911/12/31');
    expect(formatYmd('1912-01-01', 'roc')).toBe('1/01/01');
    expect(formatYmd('不明')).toBe('不明');
    expect(formatYmd('')).toBe('');
    expect(formatYmd(Number.NaN)).toBe('');
  });

  it('日期欄位的提示', () => {
    expect(datePattern('roc')).toBe('民國年/月/日');
    dateDisplay.format = 'slash';
    expect(datePattern()).toBe('年/月/日');
  });
});

describe('辨識使用者打的日期', () => {
  it('西元年與各種分隔', () => {
    for (const text of ['2026-12-19', '2026/12/19', '2026.12.19', '2026 12 19', ' 2026/12/19 ']) {
      expect(parseDateText(text)).toBe('2026-12-19');
    }
    expect(parseDateText('2026/1/5')).toBe('2026-01-05');
    expect(parseDateText('2026年1月5日')).toBe('2026-01-05');
    expect(parseDateText('20261219')).toBe('2026-12-19');
  });

  it('三位數以內的年份當作民國年，不論目前的格式', () => {
    expect(parseDateText('115/12/19')).toBe('2026-12-19');
    expect(parseDateText('115-1-5')).toBe('2026-01-05');
    expect(parseDateText('民國115年12月19日')).toBe('2026-12-19');
    expect(parseDateText('1151219')).toBe('2026-12-19');
    expect(parseDateText('99/12/31')).toBe('2010-12-31');
  });

  it('無法辨識或不存在的日期回傳 null', () => {
    for (const text of [
      '',
      '2026/12',
      '12/19/2026',
      '2026-02-30',
      '2026-13-01',
      '115/0/1',
      'abc',
      '1850-01-01'
    ]) {
      expect(parseDateText(text)).toBeNull();
    }
    expect(parseDateText('2028-02-29')).toBe('2028-02-29');
    expect(parseDateText('2027-02-29')).toBeNull();
  });
});
