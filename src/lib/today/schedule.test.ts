import { afterEach, describe, expect, it } from 'vitest';

import { dateDisplay } from '#lib/i18n/dateFormat.svelte.ts';
import type { Appointment, Case } from '#lib/types.ts';
import {
  addDays,
  buildToday,
  crossesSunday,
  dayIndex,
  excerpt,
  mondayOf,
  nextOccurrenceFor,
  planWeek,
  startOfWeek,
  todayRange,
  toYmd,
  weekdayDate,
  weekdaysInOrder,
  type TodayData
} from './schedule.ts';

afterEach(() => {
  dateDisplay.weekStart = 1;
});

// 2026-12-19 是週六；那一週的週一是 12-14，上週一是 12-07
const MONDAY = new Date(2026, 11, 14);

function makeCase(id: number, fields: Partial<Case> = {}): Case {
  return {
    id,
    client_id: `T${String(id).padStart(3, '0')}`,
    name: `測試個案${id}`,
    case_status: '進行中',
    risk_level: '低',
    case_open_date: null,
    recurr_day_of_week: null,
    recurr_start_time: null,
    is_flexible_time: 0,
    counseling_location: null,
    ...fields
  } as Case;
}

let nextAppointmentId = 1;
function makeAppointment(fields: Partial<Appointment>): Appointment {
  return {
    id: nextAppointmentId++,
    case_id: 1,
    appointment_date: '2026-12-19',
    appointment_time: '09:00',
    duration: 50,
    status: 'scheduled',
    is_from_recurring: false,
    notes: null,
    created_at: '',
    updated_at: '',
    ...fields
  };
}

const EMPTY: TodayData = { sessions: [], counts_before_today: [], dismissals: [] };

function at(hours: number, minutes = 0, day = 19) {
  return new Date(2026, 11, day, hours, minutes);
}

describe('日期', () => {
  it('一週從週一開始，週日算在同一週', () => {
    expect(toYmd(mondayOf(new Date(2026, 11, 19)))).toBe('2026-12-14');
    expect(toYmd(mondayOf(new Date(2026, 11, 20)))).toBe('2026-12-14');
    expect(toYmd(mondayOf(new Date(2026, 11, 14)))).toBe('2026-12-14');
  });

  it('讀取範圍從待補範圍最早那天所在的週一，到四週後的週日', () => {
    // 預設往回 14 天：12-05（週六）所在的週一是 11-30
    expect(todayRange(at(10))).toEqual({
      from: '2026-11-30',
      to: '2027-01-17',
      today: '2026-12-19'
    });
    expect(todayRange(at(10), 7).from).toBe('2026-12-07');
    expect(todayRange(at(10), 0).from).toBe('2026-12-14');
  });
});

describe('隔週的固定時段', () => {
  // 週六 14:00，2026-12-19 有晤談，下一次是 2027-01-02
  const fortnightly = makeCase(1, {
    recurr_day_of_week: 6,
    recurr_start_time: '14:00',
    recurr_interval_weeks: 2,
    recurr_anchor_date: '2026-12-19'
  });
  const datesOf = (appointments: Appointment[], firstDay: Date) =>
    planWeek([fortnightly], appointments, firstDay).occurrences.map((o) => o.date);

  it('每兩週一次，起算日之前也依同樣的間隔，跨年不錯位', () => {
    const weeks = Array.from({ length: 8 }, (_, index) => addDays(MONDAY, (index - 3) * 7));
    expect(weeks.flatMap((first) => datesOf([], first))).toEqual([
      '2026-12-05',
      '2026-12-19',
      '2027-01-02',
      '2027-01-16'
    ]);
  });

  it('改成每週從週日開始時，日期不變', () => {
    const sundayCase = makeCase(2, {
      recurr_day_of_week: 7,
      recurr_start_time: '10:00',
      recurr_interval_weeks: 2,
      recurr_anchor_date: '2026-12-20'
    });
    const dates = (start: Date) =>
      [0, 7, 14, 21].flatMap((offset) =>
        planWeek([sundayCase], [], addDays(start, offset)).occurrences.map((o) => o.date)
      );
    expect(dates(MONDAY)).toEqual(['2026-12-20', '2027-01-03']);
    expect(dates(new Date(2026, 11, 13))).toEqual(['2026-12-20', '2027-01-03']);
  });

  it('輪到的那一週可以請假與改期；沒輪到的那一週，請假不算、另外排定的照排', () => {
    const cancelled = (date: string) =>
      makeAppointment({ appointment_date: date, status: 'cancelled', is_from_recurring: true });
    expect(planWeek([fortnightly], [cancelled('2026-12-19')], MONDAY)).toEqual({
      occurrences: [],
      leaves: 1
    });
    const off = addDays(MONDAY, 7);
    expect(planWeek([fortnightly], [cancelled('2026-12-26')], off).leaves).toBe(0);
    const extra = makeAppointment({
      appointment_date: '2026-12-24',
      appointment_time: '15:00',
      status: 'scheduled',
      is_from_recurring: true,
      notes: '調整時間：從週6 14:00 調整至週4 15:00'
    });
    expect(planWeek([fortnightly], [extra], off).occurrences).toMatchObject([
      { date: '2026-12-24', time: '15:00', moved: false }
    ]);
  });

  it('沒有起算日時視為每週', () => {
    const item = { ...fortnightly, recurr_anchor_date: null };
    expect(planWeek([item], [], addDays(MONDAY, 7)).occurrences).toHaveLength(1);
  });

  it('下一場跳過沒輪到的那一週；請假一次時找得到四週後的那一場', () => {
    const now = new Date(2026, 11, 20, 9);
    expect(nextOccurrenceFor(fortnightly, [], now)?.date).toBe('2027-01-02');
    const leave = makeAppointment({
      appointment_date: '2027-01-02',
      status: 'cancelled',
      is_from_recurring: true
    });
    expect(nextOccurrenceFor(fortnightly, [leave], now)?.date).toBe('2027-01-16');
  });
});

describe('planWeek', () => {
  it('固定時段的個案排在每週同一天，已結案與不固定時段的不排', () => {
    const cases = [
      makeCase(1, { recurr_day_of_week: 6, recurr_start_time: '14:00' }),
      makeCase(2, { recurr_day_of_week: 1, recurr_start_time: '9:10' }),
      makeCase(3, { recurr_day_of_week: 6, recurr_start_time: '10:00', case_status: '結案' }),
      makeCase(4, { recurr_day_of_week: 6, recurr_start_time: '11:00', is_flexible_time: 1 })
    ];
    const plan = planWeek(cases, [], MONDAY);
    expect(plan.occurrences.map((o) => [o.caseId, o.date, o.time])).toEqual([
      [2, '2026-12-14', '09:10'],
      [1, '2026-12-19', '14:00']
    ]);
    expect(plan.leaves).toBe(0);
  });

  it('請假的那一週沒有晤談，並計入請假場數', () => {
    const cases = [makeCase(1, { recurr_day_of_week: 6, recurr_start_time: '14:00' })];
    const leave = makeAppointment({ status: 'cancelled', appointment_time: '14:00' });
    const plan = planWeek(cases, [leave], MONDAY);
    expect(plan.occurrences).toEqual([]);
    expect(plan.leaves).toBe(1);
    // 別週的請假不影響這一週
    const other = makeAppointment({ status: 'cancelled', appointment_date: '2026-12-12' });
    expect(planWeek(cases, [other], MONDAY).occurrences).toHaveLength(1);
  });

  it('改期的晤談排在新的時間，並標為改期', () => {
    const cases = [makeCase(1, { recurr_day_of_week: 6, recurr_start_time: '14:00' })];
    const moved = makeAppointment({
      appointment_date: '2026-12-17',
      appointment_time: '19:00',
      is_from_recurring: true,
      notes: '從週6 14:00 調整'
    });
    const plan = planWeek(cases, [moved], MONDAY);
    expect(plan.occurrences).toEqual([
      { caseId: 1, date: '2026-12-17', time: '19:00', duration: 50, moved: true }
    ]);
  });

  it('不固定時段的個案只在當週排定時才有晤談，不算改期', () => {
    const cases = [makeCase(1, { is_flexible_time: 1 })];
    const placed = makeAppointment({ appointment_date: '2026-12-16', appointment_time: '10:00' });
    const plan = planWeek(cases, [placed], MONDAY);
    expect(plan.occurrences).toEqual([
      { caseId: 1, date: '2026-12-16', time: '10:00', duration: 50, moved: false }
    ]);
  });
});

describe('buildToday', () => {
  const cases = [
    makeCase(1, { recurr_day_of_week: 6, recurr_start_time: '09:10' }),
    makeCase(2, { recurr_day_of_week: 6, recurr_start_time: '11:00' }),
    makeCase(3, {
      recurr_day_of_week: 6,
      recurr_start_time: '14:00',
      risk_level: '中',
      counseling_location: '諮商室 B'
    }),
    makeCase(4, { recurr_day_of_week: 6, recurr_start_time: '17:00' }),
    makeCase(5, { recurr_day_of_week: 4, recurr_start_time: '19:00', risk_level: '高' }),
    makeCase(6, { recurr_day_of_week: 1, recurr_start_time: '09:10' })
  ];

  it('依時間與紀錄分出已完成、待補、下一場與之後的場次', () => {
    const data: TodayData = {
      sessions: [
        { id: 1, case_id: 1, session_date: '2026-12-19', session_time: '09:10' },
        { id: 2, case_id: 6, session_date: '2026-12-14', session_time: '09:10' }
      ],
      counts_before_today: [{ case_id: 3, count: 4 }],
      dismissals: []
    };
    const model = buildToday({ cases, appointments: [], data, now: at(13, 15) });

    expect(model.date).toBe('2026-12-19');
    expect(model.slots.map((s) => [s.caseId, s.time, s.state])).toEqual([
      [1, '09:10', 'done'],
      [2, '11:00', 'pending'],
      [3, '14:00', 'next'],
      [4, '17:00', 'later']
    ]);
    expect(model.doneCount).toBe(2);
    const next = model.slots[2];
    expect(next.minutesUntil).toBe(45);
    expect(next.risk).toBe('中');
    expect(next.number).toBe(5);
    expect(next.location).toBe('諮商室 B');
    expect(model.slots[3].number).toBe(1);
  });

  it('晤談進行中仍是下一場，結束後才變成待補', () => {
    const during = buildToday({ cases, appointments: [], data: EMPTY, now: at(14, 20) });
    expect(during.slots[2].state).toBe('next');
    expect(during.slots[2].minutesUntil).toBe(-20);
    const after = buildToday({ cases, appointments: [], data: EMPTY, now: at(14, 50) });
    expect(after.slots[2].state).toBe('pending');
    expect(after.slots[3].state).toBe('next');
  });

  it('待補紀錄包含今天與過去 14 天已結束的晤談，新的在前，已有紀錄的不列', () => {
    const data: TodayData = {
      sessions: [{ id: 1, case_id: 1, session_date: '2026-12-19', session_time: null }],
      counts_before_today: [],
      dismissals: []
    };
    const model = buildToday({ cases, appointments: [], data, now: at(13, 15) });
    expect(model.pending.map((p) => [p.caseId, p.date, p.time])).toEqual([
      [2, '2026-12-19', '11:00'],
      [5, '2026-12-17', '19:00'],
      [6, '2026-12-14', '09:10'],
      [4, '2026-12-12', '17:00'],
      [3, '2026-12-12', '14:00'],
      [2, '2026-12-12', '11:00'],
      [1, '2026-12-12', '09:10'],
      [5, '2026-12-10', '19:00'],
      [6, '2026-12-07', '09:10'],
      // 12-05 是往回第 14 天，仍在範圍內；再早的 12-03、11-30 不列
      [4, '2026-12-05', '17:00'],
      [3, '2026-12-05', '14:00'],
      [2, '2026-12-05', '11:00'],
      [1, '2026-12-05', '09:10']
    ]);
    expect(model.pending[1].risk).toBe('高');
  });

  it('待補紀錄的範圍可以調整，0 表示只看今天', () => {
    const week = buildToday({
      cases,
      appointments: [],
      data: EMPTY,
      now: at(13, 15),
      pendingDays: 7
    });
    expect(week.pending.map((p) => p.date).at(-1)).toBe('2026-12-12');
    const todayOnly = buildToday({
      cases,
      appointments: [],
      data: EMPTY,
      now: at(13, 15),
      pendingDays: 0
    });
    expect(todayOnly.pending.map((p) => [p.caseId, p.date])).toEqual([
      [2, '2026-12-19'],
      [1, '2026-12-19']
    ]);
  });

  it('晤談長度可以調整：固定時段依設定的長度判斷何時結束', () => {
    // 14:00 開始，設定 90 分鐘：15:00 還在進行，15:30 才結束
    const during = buildToday({
      cases,
      appointments: [],
      data: EMPTY,
      now: at(15, 0),
      sessionMinutes: 90
    });
    expect(during.slots[2].state).toBe('next');
    const after = buildToday({
      cases,
      appointments: [],
      data: EMPTY,
      now: at(15, 30),
      sessionMinutes: 90
    });
    expect(after.slots[2].state).toBe('pending');
  });

  it('被隱藏的待補紀錄在期限內不列出，過期後再出現；開案日之前的不算', () => {
    const only = [
      makeCase(2, {
        recurr_day_of_week: 6,
        recurr_start_time: '11:00',
        case_open_date: '2026-12-15'
      })
    ];
    const data: TodayData = {
      sessions: [],
      counts_before_today: [],
      dismissals: [{ case_id: 2, session_date: '2026-12-19', hidden_until: '2026-12-19T23:55' }]
    };
    const hidden = buildToday({ cases: only, appointments: [], data, now: at(13, 15) });
    expect(hidden.pending).toEqual([]);
    expect(hidden.slots[0].state).toBe('hidden');

    const later = buildToday({ cases: only, appointments: [], data, now: at(0, 5, 20) });
    expect(later.pending.map((p) => p.date)).toEqual(['2026-12-19']);

    const forever: TodayData = {
      ...data,
      dismissals: [{ case_id: 2, session_date: '2026-12-19', hidden_until: null }]
    };
    expect(
      buildToday({ cases: only, appointments: [], data: forever, now: at(0, 5, 20) }).pending
    ).toEqual([]);
  });

  it('本週的每日場數、請假與改期', () => {
    const appointments = [
      makeAppointment({ case_id: 6, status: 'cancelled', appointment_date: '2026-12-14' }),
      makeAppointment({
        case_id: 5,
        appointment_date: '2026-12-18',
        appointment_time: '10:00',
        is_from_recurring: true,
        notes: '從週4 19:00 調整'
      })
    ];
    const model = buildToday({ cases, appointments, data: EMPTY, now: at(8) });
    expect(model.week.perDay).toEqual([0, 0, 0, 0, 1, 4, 0]);
    expect(model.week.todayIndex).toBe(5);
    expect(model.week.total).toBe(6);
    expect(model.week.leaves).toBe(1);
    expect(model.week.moved).toBe(1);
  });

  it('今天沒有晤談時找出之後最近的一場', () => {
    const model = buildToday({ cases, appointments: [], data: EMPTY, now: at(10, 0, 20) });
    expect(model.slots).toEqual([]);
    expect(model.next).toEqual({
      caseId: 6,
      name: '測試個案6',
      date: '2026-12-21',
      time: '09:10'
    });
    expect(buildToday({ cases: [], appointments: [], data: EMPTY, now: at(10) }).next).toBeNull();
  });
});

describe('每週從週日開始', () => {
  // 2026-12-20 是週日，那一週到 12-26（週六）
  const SUNDAY = new Date(2026, 11, 20);

  it('一週從週日算起，週六是最後一天', () => {
    expect(toYmd(startOfWeek(new Date(2026, 11, 19), 0))).toBe('2026-12-13');
    expect(toYmd(startOfWeek(new Date(2026, 11, 20), 0))).toBe('2026-12-20');
    expect(toYmd(startOfWeek(new Date(2026, 11, 26), 0))).toBe('2026-12-20');
    expect(dayIndex(new Date(2026, 11, 26), SUNDAY)).toBe(6);
    expect(toYmd(weekdayDate(7, SUNDAY))).toBe('2026-12-20');
    expect(toYmd(weekdayDate(1, SUNDAY))).toBe('2026-12-21');
    expect(weekdaysInOrder(0)).toEqual([7, 1, 2, 3, 4, 5, 6]);
    expect(weekdaysInOrder(1)).toEqual([1, 2, 3, 4, 5, 6, 7]);
  });

  it('沒有指定時照設定的每週起始日', () => {
    expect(toYmd(startOfWeek(new Date(2026, 11, 20)))).toBe('2026-12-14');
    dateDisplay.weekStart = 0;
    expect(toYmd(startOfWeek(new Date(2026, 11, 20)))).toBe('2026-12-20');
    expect(todayRange(new Date(2026, 11, 22), 14)).toEqual({
      from: '2026-12-06',
      to: '2027-01-23',
      today: '2026-12-22'
    });
  });

  it('固定時段在週日開始的一週裡排在正確的日期，週日排在第一天', () => {
    const cases = [
      makeCase(1, { recurr_day_of_week: 7, recurr_start_time: '10:00' }),
      makeCase(2, { recurr_day_of_week: 6, recurr_start_time: '10:00' })
    ];
    const { occurrences } = planWeek(cases, [], SUNDAY);
    expect(occurrences.map((o) => [o.caseId, o.date])).toEqual([
      [1, '2026-12-20'],
      [2, '2026-12-26']
    ]);
  });

  it('週內的改期與請假照常套用', () => {
    const cases = [makeCase(1, { recurr_day_of_week: 2, recurr_start_time: '13:00' })];
    const moved = makeAppointment({
      appointment_date: '2026-12-26',
      appointment_time: '15:00',
      is_from_recurring: true,
      notes: '調整時間：從週2 13:00 調整至週6 15:00'
    });
    const plan = planWeek(cases, [moved], SUNDAY);
    expect(plan.occurrences).toMatchObject([{ date: '2026-12-26', time: '15:00', moved: true }]);
  });

  it('今日頁的本週從週日算起', () => {
    dateDisplay.weekStart = 0;
    const cases = [
      makeCase(1, { recurr_day_of_week: 7, recurr_start_time: '10:00' }),
      makeCase(2, { recurr_day_of_week: 1, recurr_start_time: '10:00' }),
      makeCase(3, { recurr_day_of_week: 6, recurr_start_time: '10:00' })
    ];
    // 12-22 是週二
    const model = buildToday({
      cases,
      appointments: [],
      data: EMPTY,
      now: new Date(2026, 11, 22, 9, 0)
    });
    expect(model.week.perDay).toEqual([1, 1, 0, 0, 0, 0, 1]);
    expect(model.week.todayIndex).toBe(2);
    // 週日、週一已過、沒有紀錄，列為待補
    expect(model.pending.map((item) => item.date)).toEqual([
      '2026-12-21',
      '2026-12-20',
      '2026-12-19',
      '2026-12-14',
      '2026-12-13',
      '2026-12-12'
    ]);
  });

  it('下一場晤談跨過週日也找得到', () => {
    dateDisplay.weekStart = 0;
    const item = makeCase(1, { recurr_day_of_week: 7, recurr_start_time: '10:00' });
    expect(nextOccurrenceFor(item, [], new Date(2026, 11, 26, 12, 0))).toMatchObject({
      date: '2026-12-27'
    });
  });

  it('改到週日或從週日改出的改期需要確認，其他的不用', () => {
    const fromWednesdayToSunday = makeAppointment({
      appointment_date: '2026-12-20',
      is_from_recurring: true,
      notes: '調整時間：從週3 13:00 調整至週7 10:00'
    });
    const fromSundayToMonday = makeAppointment({
      appointment_date: '2026-12-14',
      is_from_recurring: true,
      notes: '調整時間：從週7 10:00 調整至週1 10:00'
    });
    const sundayLonger = makeAppointment({
      appointment_date: '2026-12-20',
      is_from_recurring: true,
      notes: '調整時間：從週7 10:00 調整至週7 10:00'
    });
    const withinWeek = makeAppointment({
      appointment_date: '2026-12-17',
      is_from_recurring: true,
      notes: '調整時間：從週2 13:00 調整至週4 14:00'
    });
    const leave = makeAppointment({
      appointment_date: '2026-12-20',
      status: 'cancelled',
      is_from_recurring: true,
      notes: '從週3 13:00'
    });
    const flexible = makeAppointment({
      appointment_date: '2026-12-20',
      notes: '排定時間：週7 10:00'
    });
    expect(crossesSunday(fromWednesdayToSunday)).toBe(true);
    expect(crossesSunday(fromSundayToMonday)).toBe(true);
    expect(crossesSunday(sundayLonger)).toBe(false);
    expect(crossesSunday(withinWeek)).toBe(false);
    expect(crossesSunday(leave)).toBe(false);
    expect(crossesSunday(flexible)).toBe(false);
  });
});

describe('excerpt', () => {
  it('去掉只有標題的行，其餘接成一段', () => {
    expect(
      excerpt('晤談內容：\n討論面對主管回饋時的想法。\n\n評估：\n\n後續計畫：\n持續記錄作息。')
    ).toBe('討論面對主管回饋時的想法。 持續記錄作息。');
    expect(excerpt('晤談內容：\n\n評估：\n')).toBe('');
    expect(excerpt(null)).toBe('');
  });
});
