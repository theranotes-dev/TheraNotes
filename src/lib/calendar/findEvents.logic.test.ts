import { describe, expect, it } from 'vitest';

import { findEvents } from './findEvents.ts';
import type { CalendarEvent } from './week.ts';

const TODAY = '2026-12-23';
let id = 0;
const makeEvent = (fields: Partial<CalendarEvent> = {}): CalendarEvent => ({
  id: ++id,
  title: '團體督導',
  event_date: '2026-12-16',
  start_time: '13:00',
  end_time: '14:00',
  repeat_rule: 'none',
  repeat_until: null,
  notes: null,
  exceptions: [],
  ...fields
});
const found = (events: CalendarEvent[], query: string) =>
  findEvents(events, query, TODAY).map((hit) => [hit.event.title, hit.occurrence.date]);

describe('搜尋行程', () => {
  it('比對名稱與備註，不分大小寫與換行；只在備註找到時附上前後文', () => {
    const events = [
      makeEvent({ title: 'IFS 工作坊' }),
      makeEvent({
        title: '讀書會',
        notes: '地點在二樓會議室，記得帶 ifs\n講義與上次的作業，先讀前三章。'
      })
    ];
    const hits = findEvents(events, 'ifs', TODAY);
    expect(hits.map((hit) => hit.note)).toEqual([
      null,
      { before: '⋯點在二樓會議室，記得帶 ', hit: 'ifs', after: ' 講義與上次的作業，先讀前三章。' }
    ]);
    expect(found(events, 'IFS 講義')).toEqual([['讀書會', '2026-12-16']]);
  });

  it('空白與找標籤（#）時不列行程', () => {
    const events = [makeEvent({ title: '#督導' })];
    expect(found(events, '  ')).toEqual([]);
    expect(found(events, '#督導')).toEqual([]);
  });

  it('日期：不重複的不限年份，重複的列那一天的那一次', () => {
    const events = [
      makeEvent({ title: '年會', event_date: '2024-12-30' }),
      makeEvent({ title: '督導', repeat_rule: 'weekly' }), // 每週三
      makeEvent({ title: '讀書會', repeat_rule: 'weekly', event_date: '2026-12-17' }) // 每週四
    ];
    expect(found(events, '12/30')).toEqual([
      ['督導', '2026-12-30'],
      ['年會', '2024-12-30']
    ]);
    expect(found(events, '2027/01/07')).toEqual([['讀書會', '2027-01-07']]);
    expect(found(events, '115/12/31')).toEqual([['讀書會', '2026-12-31']]);
    expect(found(events, '2025-12-30')).toEqual([]);
    // 整個月：今天起最近的一次
    expect(found(events, '2026年12月')).toEqual([
      ['督導', '2026-12-23'],
      ['讀書會', '2026-12-24']
    ]);
  });

  it('單獨調整過的那一次依調整後的日期與時間', () => {
    const events = [
      makeEvent({
        repeat_rule: 'weekly',
        exceptions: [
          {
            original_date: '2026-12-30',
            event_date: '2026-12-31',
            start_time: '16:00',
            end_time: '17:00'
          }
        ]
      })
    ];
    expect(found(events, '12/30')).toEqual([]);
    expect(found(events, '12/31')).toEqual([['團體督導', '2026-12-31']]);
    expect(found(events, '16:00')).toEqual([['團體督導', '2026-12-31']]);
    expect(found(events, '13:00')).toEqual([['團體督導', '2026-12-23']]);
  });

  it('時間與名稱可以一起找，並標出符合的部分', () => {
    const events = [
      makeEvent({ title: '團體督導' }),
      makeEvent({ title: '行政會議', notes: '12/16 的督導紀錄' }),
      makeEvent({ title: '督導', start_time: '09:00', end_time: '10:00' })
    ];
    const hits = findEvents(events, '督導 12/16 13:30', TODAY);
    expect(
      hits.map(({ event, text, byDate, byTime }) => [event.title, text, byDate, byTime])
    ).toEqual([
      ['團體督導', '督導', true, true],
      ['行政會議', '督導', true, true]
    ]);
    expect(hits[1].note?.hit).toBe('督導');
    // 備註本身寫著這個日期
    const [own] = findEvents(
      [makeEvent({ title: '行政會議', event_date: '2026-11-02', notes: '延到 12/28 之後' })],
      '12/28',
      TODAY
    );
    expect([own.byDate, own.note?.hit, own.occurrence.date]).toEqual([
      false,
      '12/28',
      '2026-11-02'
    ]);
  });

  it('今天以後的由近到遠在前，過去的由近到遠在後', () => {
    const events = ['2026-12-01', '2027-01-05', '2026-12-22', '2026-12-23'].map((event_date) =>
      makeEvent({ event_date })
    );
    expect(found(events, '督導').map(([, date]) => date)).toEqual([
      '2026-12-23',
      '2027-01-05',
      '2026-12-22',
      '2026-12-01'
    ]);
  });
});
