import { describe, expect, it } from 'vitest';

import { datesOf, matchesTime, readWhen } from './whenQuery.ts';

const date = (query: string) => readWhen(query)?.date ?? null;
const times = (query: string) =>
  readWhen(query)?.times?.map(({ from, to }) => [from / 60, to / 60]) ?? null;
const minute = 1 / 60;

describe('由搜尋的文字讀出日期', () => {
  it.each([
    ['2026-12-25', 2026, 12, 25],
    ['2026/1/5', 2026, 1, 5],
    ['115/12/25', 2026, 12, 25],
    ['民國115年12月25日', 2026, 12, 25],
    ['2026 年 12 月 25 日', 2026, 12, 25],
    ['20261225', 2026, 12, 25],
    ['１２／２５', null, 12, 25],
    ['12-25', null, 12, 25],
    ['12月25號', null, 12, 25],
    ['2/29', null, 2, 29],
    ['2026-12', 2026, 12, null],
    ['115年12月', 2026, 12, null],
    ['12月', null, 12, null]
  ])('%s', (query, year, month, day) => {
    expect(date(query)).toEqual({ year, month, day });
    expect(readWhen(query)?.text).toBe('');
  });

  it.each(['13/45', '2/30', '12/', '0912-345-678', 'C2026-12', '13月', '3 樓', '1225', '督導'])(
    '「%s」不是日期',
    (query) => {
      expect(readWhen(query)).toBeNull();
    }
  );
});

describe('由搜尋的文字讀出時間', () => {
  it.each([
    ['13:00', [[13, 13 + minute]]],
    ['9：05', [[9 + 5 * minute, 9 + 6 * minute]]],
    ['14點', [[14, 15]]],
    ['下午2點', [[14, 15]]],
    ['下午 2:30', [[14.5, 14.5 + minute]]],
    ['2:30 pm', [[14.5, 14.5 + minute]]],
    ['晚上7點半', [[19.5, 19.5 + minute]]],
    ['中午12點', [[12, 13]]],
    ['12am', null],
    ['12:00am', [[0, minute]]],
    // 沒有寫上午或下午，兩個都算
    [
      '2點',
      [
        [2, 3],
        [14, 15]
      ]
    ],
    ['13:00-15:00', [[13, 15]]],
    ['下午2點到4點', [[14, 16]]]
  ])('%s', (query, expected) => {
    const found = times(query);
    if (!expected) return expect(found).toBeNull();
    expect(found?.flat().map((value) => Math.round(value * 60))).toEqual(
      expected.flat().map((value) => Math.round(value * 60))
    );
  });

  it.each(['25:00', '13:75', '13:', '13:0', '99點'])('「%s」不是時間', (query) => {
    expect(readWhen(query)).toBeNull();
  });

  it('日期、時間與名稱可以寫在一起，順序不限', () => {
    const expected = { year: null, month: 12, day: 25 };
    for (const query of [
      '12/25 13:00 督導',
      '督導 12/25 13:00',
      '13:00 督導 12/25',
      '12/25督導 13:00'
    ])
      expect(readWhen(query)).toMatchObject({
        date: expected,
        times: [{ from: 780, to: 781 }],
        text: '督導'
      });
  });
});

describe('對照行程', () => {
  it('沒有寫年份時取離今天最近的一次；整個月列出每一天', () => {
    expect(datesOf({ year: null, month: 1, day: 5 }, '2026-12-23')).toEqual(['2027-01-05']);
    expect(datesOf({ year: null, month: 10, day: 3 }, '2026-12-23')).toEqual(['2026-10-03']);
    expect(datesOf({ year: null, month: 2, day: 29 }, '2026-12-23')).toEqual(['2028-02-29']);
    expect(datesOf({ year: 2025, month: 2, day: 28 }, '2026-12-23')).toEqual(['2025-02-28']);
    const february = datesOf({ year: null, month: 2, day: null }, '2026-12-23');
    expect([february[0], february.at(-1)]).toEqual(['2027-02-01', '2027-02-28']);
  });

  it('時間以進行中為準，結束的那一刻不算', () => {
    const at = (from: number, length = 1) =>
      matchesTime([{ from: from * 60, to: from * 60 + length }], '13:00', '14:30');
    expect([at(13), at(14), at(14.5), at(12), at(12, 60), at(12.5, 60)]).toEqual([
      true,
      true,
      false,
      false,
      false,
      true
    ]);
  });
});
