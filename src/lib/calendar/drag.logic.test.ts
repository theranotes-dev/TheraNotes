import { describe, expect, it } from 'vitest';

import {
  clickedSpan,
  drawnSpan,
  minutesAt,
  movedSpan,
  resizedSpan,
  sameSpan,
  spanEnd,
  type Span,
  untilMidnight
} from './drag.ts';

const DAY = '2026-12-16';
const span = (time: string, duration = 50, date = DAY): Span => ({ date, time, duration });

describe('移動色塊', () => {
  it('每 15 分鐘一格，長度不變', () => {
    expect(movedSpan(span('13:00'), DAY, 40)).toEqual(span('13:45'));
    expect(movedSpan(span('13:00'), DAY, -20)).toEqual(span('12:45'));
  });

  it('只換日期時保留原本的時間', () => {
    expect(movedSpan(span('09:10'), '2026-12-18', 5)).toEqual(span('09:10', 50, '2026-12-18'));
    // 上下移動時才對齊
    expect(movedSpan(span('09:10'), DAY, 20)).toEqual(span('09:30'));
  });

  it('不會超出當天', () => {
    expect(movedSpan(span('00:30'), DAY, -300)).toEqual(span('00:00'));
    expect(movedSpan(span('22:00'), DAY, 600)).toEqual(span('23:00'));
    expect(movedSpan(span('22:00', 60), DAY, 600)).toEqual(span('23:00', 60));
  });
});

describe('調整上下緣', () => {
  it('上緣改開始時間，下緣改結束時間', () => {
    expect(resizedSpan(span('13:00', 60), 'start', -30)).toEqual(span('12:30', 90));
    expect(resizedSpan(span('13:00', 60), 'end', 30)).toEqual(span('13:00', 90));
    expect(resizedSpan(span('13:00', 60), 'end', 3)).toEqual(span('13:00', 60));
  });

  it('最短 15 分鐘，不會拉過另一邊', () => {
    expect(resizedSpan(span('13:00', 60), 'start', 300)).toEqual(span('13:45', 15));
    expect(resizedSpan(span('13:00', 60), 'end', -300)).toEqual(span('13:00', 15));
  });

  it('接近平常的長度時對齊，例如 50 分鐘', () => {
    const usual = { usual: 50 };
    expect(resizedSpan(span('13:00', 75), 'end', -24, usual)).toEqual(span('13:00', 50));
    expect(resizedSpan(span('13:00', 75), 'end', -29, usual)).toEqual(span('13:00', 45));
    expect(resizedSpan(span('13:00', 60), 'start', 9, usual)).toEqual(span('13:10', 50));
    expect(resizedSpan(span('00:00', 30), 'start', -30, usual)).toEqual(span('00:00', 30));
  });

  it('不超過上限與當天', () => {
    expect(resizedSpan(span('13:00', 60), 'end', 600, { max: 240 })).toEqual(span('13:00', 240));
    expect(resizedSpan(span('13:00', 60), 'start', -600, { max: 240 })).toEqual(span('10:00', 240));
    expect(resizedSpan(span('23:00', 30), 'end', 600)).toEqual(span('23:00', 60));
  });

  it('原本就跨過午夜的晤談可以縮短，往後拉時長度不變', () => {
    expect(resizedSpan(span('23:30', 50), 'end', 15)).toEqual(span('23:30', 50));
    expect(resizedSpan(span('23:30', 50), 'end', -20)).toEqual(span('23:30', 30));
    expect(resizedSpan(span('23:30', 50), 'start', 40)).toEqual(span('23:45', 35));
  });
});

it('到 23:59 的行程當作到午夜，移動後仍是整點', () => {
  const event = untilMidnight(span('23:00', 59));
  expect(event).toEqual(span('23:00', 60));
  expect(spanEnd(event)).toBe('23:59');
  expect(spanEnd(movedSpan(event, DAY, -60))).toBe('23:00');
  expect(untilMidnight(span('22:00', 59))).toEqual(span('22:00', 59));
});

describe('在空白處新增', () => {
  it('從哪裡拉到哪裡都可以，涵蓋碰到的每一格', () => {
    expect(drawnSpan(DAY, 8 * 60 + 32, 9 * 60 + 50)).toEqual(span('08:30', 90));
    expect(drawnSpan(DAY, 9 * 60 + 50, 8 * 60 + 32)).toEqual(span('08:30', 90));
    expect(drawnSpan(DAY, 600, 600)).toEqual(span('10:00', 15));
  });

  it('點按時預設一小時，靠近午夜時到當天結束', () => {
    expect(clickedSpan(DAY, 8 * 60 + 40)).toEqual(span('08:30', 60));
    expect(clickedSpan(DAY, 23 * 60 + 40)).toEqual(span('23:30', 30));
    expect(spanEnd(clickedSpan(DAY, 23 * 60 + 40))).toBe('23:59');
    expect(spanEnd(clickedSpan(DAY, 8 * 60 + 40))).toBe('09:30');
  });

  it('格線的高度換成時間：每小時 58px', () => {
    expect(minutesAt(0, 8)).toBe(480);
    expect(minutesAt(116, 8)).toBe(600);
  });
});

it('沒有真的改變時看得出來', () => {
  expect(sameSpan(span('9:00'), span('09:00'))).toBe(true);
  expect(sameSpan(span('09:00'), span('09:00', 60))).toBe(false);
});
