import { describe, expect, it } from 'vitest';

import {
  adjustOnce,
  isRepeatDate,
  moveSeries,
  nearestOccurrence,
  occurrencesOn,
  realignExceptions,
  restoreOnce
} from './repeat.ts';
import { addDays, parseYmd, toYmd } from '#lib/today/schedule.ts';
import type { CalendarEvent, EventException } from './week.ts';

// 2026-12-14（週一）到 12-20（週日）
const DATES = Array.from({ length: 7 }, (_, index) => `2026-12-${14 + index}`);

function makeEvent(fields: Partial<CalendarEvent> = {}): CalendarEvent {
  return {
    id: 1,
    title: '團體督導',
    event_date: '2026-12-16',
    start_time: '13:00',
    end_time: '14:00',
    repeat_rule: 'none',
    repeat_until: null,
    notes: null,
    exceptions: [],
    ...fields
  };
}

const exception = (original: string, date: string, start = '15:00'): EventException => ({
  original_date: original,
  event_date: date,
  start_time: start,
  end_time: '16:00'
});
describe('最近的一次', () => {
  const nearest = (fields: Partial<CalendarEvent>, today = '2026-12-23') =>
    nearestOccurrence(makeEvent(fields), today)?.date ?? null;

  it('不重複的行程就是那一天，不論過去或以後', () => {
    expect(nearest({})).toBe('2026-12-16');
    expect(nearest({ event_date: '2027-08-01' })).toBe('2027-08-01');
  });

  it('重複的行程是今天起的下一次；還沒開始時是第一次', () => {
    expect(nearest({ repeat_rule: 'weekly' })).toBe('2026-12-23');
    expect(nearest({ repeat_rule: 'weekly' }, '2026-12-24')).toBe('2026-12-30');
    expect(nearest({ repeat_rule: 'weekly', event_date: '2027-08-01' })).toBe('2027-08-01');
    // 每月 31 日：二月沒有，下一次在三月
    expect(nearest({ repeat_rule: 'monthly', event_date: '2026-10-31' }, '2027-02-01')).toBe(
      '2027-03-31'
    );
  });

  it('已經結束的系列是最後一次', () => {
    expect(
      nearest({ repeat_rule: 'weekly', event_date: '2026-10-07', repeat_until: '2026-11-13' })
    ).toBe('2026-11-11');
    expect(
      nearest({ repeat_rule: 'monthly', event_date: '2026-01-31', repeat_until: '2026-06-30' })
    ).toBe('2026-05-31');
  });

  it('單獨調整過的那一次依調整後的日期', () => {
    const exceptions = [exception('2026-12-23', '2026-12-25')];
    expect(nearest({ repeat_rule: 'weekly', exceptions })).toBe('2026-12-25');
    // 移到系列結束之後很久
    expect(
      nearest({
        repeat_rule: 'weekly',
        repeat_until: '2026-12-16',
        exceptions: [exception('2026-12-16', '2027-06-01')]
      })
    ).toBe('2027-06-01');
  });

  it('結束日期早於開始、一次也沒有時是 null', () => {
    expect(nearest({ repeat_rule: 'weekly', repeat_until: '2026-12-01' })).toBeNull();
  });
});

const dates = (fields: Partial<CalendarEvent>) =>
  occurrencesOn(makeEvent(fields), DATES).map((item) => item.date);

describe('重複的行程在哪幾天', () => {
  it('不重複、每週、每月與結束重複', () => {
    expect(dates({})).toEqual(['2026-12-16']);
    expect(dates({ event_date: '2026-11-04', repeat_rule: 'weekly' })).toEqual(['2026-12-16']);
    expect(
      dates({ event_date: '2026-11-04', repeat_rule: 'weekly', repeat_until: '2026-12-15' })
    ).toEqual([]);
    expect(dates({ event_date: '2026-10-18', repeat_rule: 'monthly' })).toEqual(['2026-12-18']);
    // 還沒開始的重複行程不顯示
    expect(dates({ event_date: '2026-12-21', repeat_rule: 'weekly' })).toEqual([]);
    // 31 日每月一次：12 月 31 日不在這一週
    expect(dates({ event_date: '2026-10-31', repeat_rule: 'monthly' })).toEqual([]);
  });

  it('單次調整：離開原本的日期，出現在新的日期', () => {
    const weekly = { event_date: '2026-11-04', repeat_rule: 'weekly' as const };
    expect(dates({ ...weekly, exceptions: [exception('2026-12-16', '2026-12-18')] })).toEqual([
      '2026-12-18'
    ]);
    // 移到別週：這一週沒有；從別週移進來：這一週有兩次
    expect(dates({ ...weekly, exceptions: [exception('2026-12-16', '2026-12-22')] })).toEqual([]);
    expect(dates({ ...weekly, exceptions: [exception('2026-12-23', '2026-12-17')] })).toEqual([
      '2026-12-16',
      '2026-12-17'
    ]);
    // 對不上重複規則的調整不顯示
    expect(dates({ ...weekly, exceptions: [exception('2026-12-15', '2026-12-17')] })).toEqual([
      '2026-12-16'
    ]);
  });
});

describe('僅調整這一次', () => {
  const event = makeEvent({ event_date: '2026-11-04', repeat_rule: 'weekly' });
  const moved = { date: '2026-12-18', start: '15:00', end: '16:00' };

  it('只加上一筆調整，系列不變；再改一次時取代原本那筆', () => {
    const first = adjustOnce(event, '2026-12-16', moved);
    expect(first).toMatchObject({ event_date: '2026-11-04', start_time: '13:00' });
    expect(first.exceptions).toEqual([exception('2026-12-16', '2026-12-18')]);
    const second = adjustOnce({ ...event, ...first }, '2026-12-16', { ...moved, start: '15:30' });
    expect(second.exceptions).toEqual([exception('2026-12-16', '2026-12-18', '15:30')]);
  });

  it('改回原本的時間，或還原，就沒有調整', () => {
    const adjusted = makeEvent({
      ...event,
      exceptions: [exception('2026-12-09', '2026-12-10'), exception('2026-12-16', '2026-12-18')]
    });
    const rest = [exception('2026-12-09', '2026-12-10')];
    const back = { date: '2026-12-16', start: '13:00', end: '14:00' };
    expect(adjustOnce(adjusted, '2026-12-16', back).exceptions).toEqual(rest);
    expect(restoreOnce(adjusted, '2026-12-16').exceptions).toEqual(rest);
  });

  it('改過重複規則後，只留下對得上的調整', () => {
    const kept = [exception('2026-12-16', '2026-12-18')];
    const series = { ...event, exceptions: kept };
    expect(realignExceptions(series, event)).toEqual(kept);
    expect(realignExceptions(series, { ...event, repeat_rule: 'none' })).toEqual([]);
    expect(realignExceptions(series, { ...event, repeat_rule: 'monthly' })).toEqual([]);
    expect(realignExceptions(series, { ...event, repeat_until: '2026-12-10' })).toEqual([]);
  });

  it('只改系列的日期時，調整跟到同一週的新日期', () => {
    const series = { ...event, exceptions: [exception('2026-12-16', '2026-12-18')] };
    const dateAfter = (event_date: string) =>
      realignExceptions(series, { ...event, event_date }).map((item) => item.original_date);
    // 週三改成週四、週二；下一週的週四也是同一週的前後一天
    const first = parseYmd(event.event_date)!;
    expect(dateAfter(toYmd(addDays(first, 1)))).toEqual(['2026-12-17']);
    expect(dateAfter(toYmd(addDays(first, -1)))).toEqual(['2026-12-15']);
    expect(dateAfter(toYmd(addDays(first, 8)))).toEqual(['2026-12-17']);
    // 延後一週開始，已調整的那一次不變；開始前的不再是其中一次
    expect(dateAfter(toYmd(addDays(first, 7)))).toEqual(['2026-12-16']);
    expect(dateAfter('2026-12-23')).toEqual([]);
  });

  it('每月的系列改日期時，調整跟到同一個月；該月沒有那一天就不留', () => {
    const monthly = makeEvent({
      event_date: '2026-10-30',
      repeat_rule: 'monthly',
      exceptions: [exception('2026-11-30', '2026-11-27'), exception('2026-12-30', '2026-12-28')]
    });
    const next = { ...monthly, event_date: '2026-10-31' };
    expect(realignExceptions(monthly, next)).toEqual([exception('2026-12-31', '2026-12-28')]);
  });
});

describe('移動所有重複的行程', () => {
  const slot = (date: string, start = '17:00', end = '18:00') => ({ date, start, end });

  it('不重複的行程就是改日期與時間', () => {
    expect(moveSeries(makeEvent(), '2026-12-16', slot('2026-12-18'))).toMatchObject({
      event_date: '2026-12-18',
      start_time: '17:00',
      end_time: '18:00',
      repeat_until: null
    });
  });

  it('每週：第一次也移動一樣的天數，過去的次數仍在', () => {
    const event = makeEvent({ event_date: '2026-11-04', repeat_rule: 'weekly' });
    const moved = moveSeries(event, '2026-12-16', slot('2026-12-18'));
    expect(moved.event_date).toBe('2026-11-06');
    expect(isRepeatDate(moved, '2026-12-18')).toBe(true);
    expect(isRepeatDate(moved, '2026-12-16')).toBe(false);
  });

  it('其他單獨調整過的維持在調整後的時間，被移動的那一次不再是例外', () => {
    const event = makeEvent({
      event_date: '2026-11-04',
      repeat_rule: 'weekly',
      exceptions: [exception('2026-12-09', '2026-12-10'), exception('2026-12-16', '2026-12-17')]
    });
    const moved = moveSeries(event, '2026-12-16', slot('2026-12-18'));
    expect(moved.exceptions).toEqual([exception('2026-12-11', '2026-12-10')]);
  });

  it('有結束日期時，移動前後的次數相同', () => {
    const count = (series: Parameters<typeof isRepeatDate>[0]) => {
      let total = 0;
      for (let day = new Date(2026, 9, 1); day < new Date(2027, 5, 1);) {
        const month = String(day.getMonth() + 1).padStart(2, '0');
        const text = `${day.getFullYear()}-${month}-${String(day.getDate()).padStart(2, '0')}`;
        if (isRepeatDate(series, text)) total += 1;
        day = new Date(day.getFullYear(), day.getMonth(), day.getDate() + 1);
      }
      return total;
    };
    for (const until of ['2026-12-16', '2026-12-18', '2026-12-22', '2026-12-23']) {
      const event = makeEvent({
        event_date: '2026-11-04',
        repeat_rule: 'weekly',
        repeat_until: until
      });
      for (const target of ['2026-12-14', '2026-12-18', '2026-12-20']) {
        const moved = moveSeries(event, '2026-12-16', slot(target));
        expect(count(moved), `${until} → ${target}`).toBe(count(event));
      }
    }
  });

  it('每月：改的是每月幾號；沒有那一天的月份略過', () => {
    const event = makeEvent({ event_date: '2026-10-15', repeat_rule: 'monthly' });
    expect(moveSeries(event, '2026-12-15', slot('2026-12-18')).event_date).toBe('2026-10-18');
    // 改到 31 日：11 月沒有 31 日，從 10 月 31 日開始
    expect(moveSeries(event, '2026-12-15', slot('2026-12-31')).event_date).toBe('2026-10-31');
    // 第一次所在的月份沒有 31 日時，從下一個有的月份開始
    const november = makeEvent({ event_date: '2026-11-15', repeat_rule: 'monthly' });
    const moved = moveSeries(november, '2026-12-15', slot('2026-12-31'));
    expect(moved.event_date).toBe('2026-12-31');
    expect(isRepeatDate(moved, '2026-12-31')).toBe(true);
  });
});
