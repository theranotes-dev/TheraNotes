import { describe, expect, it } from 'vitest';
import { firstInvalidDate, monthGrid, moveDay, shiftMonth, weekdayOrder, ymd } from './dateGrid.ts';

describe('月曆', () => {
  it('六週 42 天，週一開始時 2026 年 12 月從 11 月 30 日（週一）畫起', () => {
    const days = monthGrid(2026, 11);
    expect(days).toHaveLength(42);
    expect(ymd(days[0])).toBe('2026-11-30');
    expect(ymd(days[1])).toBe('2026-12-01');
    expect(ymd(days[41])).toBe('2027-01-10');
  });

  it('週日開始時從 11 月 29 日（週日）畫起', () => {
    expect(ymd(monthGrid(2026, 11, 0)[0])).toBe('2026-11-29');
    expect(weekdayOrder(0)).toEqual([0, 1, 2, 3, 4, 5, 6]);
    expect(weekdayOrder(1)).toEqual([1, 2, 3, 4, 5, 6, 0]);
  });

  it('1 日剛好是週一時，第一格就是 1 日', () => {
    // 2027 年 2 月 1 日是週一
    expect(ymd(monthGrid(2027, 1)[0])).toBe('2027-02-01');
  });

  it('換月會跨年', () => {
    expect(shiftMonth(2026, 11, 1)).toEqual({ year: 2027, month: 0 });
    expect(shiftMonth(2026, 0, -1)).toEqual({ year: 2025, month: 11 });
  });
});

describe('鍵盤移動', () => {
  const day = new Date(2026, 11, 16); // 週三

  it('方向鍵前後一天、上下一週', () => {
    expect(ymd(moveDay(day, 'ArrowLeft')!)).toBe('2026-12-15');
    expect(ymd(moveDay(day, 'ArrowRight')!)).toBe('2026-12-17');
    expect(ymd(moveDay(day, 'ArrowUp')!)).toBe('2026-12-09');
    expect(ymd(moveDay(day, 'ArrowDown')!)).toBe('2026-12-23');
  });

  it('Home、End 到這一週的第一天與最後一天', () => {
    expect(ymd(moveDay(day, 'Home')!)).toBe('2026-12-14');
    expect(ymd(moveDay(day, 'End')!)).toBe('2026-12-20');
    expect(ymd(moveDay(day, 'Home', 0)!)).toBe('2026-12-13');
    expect(ymd(moveDay(day, 'End', 0)!)).toBe('2026-12-19');
  });

  it('換月時日子超過該月天數就停在月底', () => {
    expect(ymd(moveDay(new Date(2026, 2, 31), 'PageUp')!)).toBe('2026-02-28');
    expect(ymd(moveDay(new Date(2026, 0, 31), 'PageDown')!)).toBe('2026-02-28');
  });

  it('其他按鍵不處理', () => {
    expect(moveDay(day, 'a')).toBeNull();
  });
});

describe('儲存前的檢查', () => {
  it('找出打了無法辨識日期的欄位', () => {
    const root = document.createElement('form');
    root.innerHTML = `
      <input data-date-field value="">
      <input data-date-field value="115/12/19">
      <input data-date-field value="12/40">
      <input value="不是日期欄位">`;
    const changed: string[] = [];
    root.addEventListener('change', (event) =>
      changed.push((event.target as HTMLInputElement).value)
    );
    expect(firstInvalidDate(root)?.value).toBe('12/40');
    expect(changed).toEqual(['12/40']);
  });

  it('都能辨識或沒填時回傳 null', () => {
    const root = document.createElement('div');
    root.innerHTML = '<input data-date-field value="2026/12/19"><input data-date-field value=" ">';
    expect(firstInvalidDate(root)).toBeNull();
    expect(firstInvalidDate(null)).toBeNull();
  });
});
