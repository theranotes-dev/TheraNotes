import { describe, expect, it } from 'vitest';

import type { Appointment, Case } from '#lib/types.ts';
import {
  blockBox,
  buildWeek,
  dateOfWeekday,
  endTime,
  isoWeek,
  leaveRows,
  overlapping,
  placeDay,
  rescheduleRows,
  type Block,
  type CalendarEvent,
  type SessionBlock
} from './week.ts';

// 2026-12-14 是週一，那一週到 12-20（週日）
const MONDAY = new Date(2026, 11, 14);
const DATES = [
  '2026-12-14',
  '2026-12-15',
  '2026-12-16',
  '2026-12-17',
  '2026-12-18',
  '2026-12-19',
  '2026-12-20'
];
const SATURDAY_NOON = new Date(2026, 11, 19, 12, 0);

function makeCase(id: number, fields: Partial<Case> = {}): Case {
  return {
    id,
    client_id: `T${String(id).padStart(3, '0')}`,
    name: `測試個案${id}`,
    case_status: '晤談中',
    risk_level: '低',
    case_open_date: null,
    recurr_day_of_week: null,
    recurr_start_time: null,
    is_flexible_time: 0,
    counseling_location: null,
    ...fields
  } as Case;
}

let nextId = 1;
function makeAppointment(fields: Partial<Appointment>): Appointment {
  return {
    id: nextId++,
    case_id: 1,
    appointment_date: '2026-12-15',
    appointment_time: '13:00',
    duration: 50,
    status: 'scheduled',
    is_from_recurring: false,
    notes: null,
    created_at: '',
    updated_at: '',
    ...fields
  };
}

function makeEvent(id: number, fields: Partial<CalendarEvent> = {}): CalendarEvent {
  return {
    id,
    title: `行程${id}`,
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

function sessions(model: ReturnType<typeof buildWeek>): SessionBlock[] {
  return model.days
    .flat()
    .filter(
      (block): block is SessionBlock & { lane: number; lanes: number } => block.type === 'session'
    );
}

const tuesday = makeCase(1, { recurr_day_of_week: 2, recurr_start_time: '13:00' });

describe('隔週的固定時段', () => {
  const fortnightly = makeCase(3, {
    recurr_day_of_week: 2,
    recurr_start_time: '13:00',
    recurr_interval_weeks: 2,
    recurr_anchor_date: '2026-12-15'
  });
  const week = (firstDay: Date, appointments: Appointment[] = []) =>
    buildWeek({
      cases: [fortnightly],
      appointments,
      events: [],
      firstDay,
      now: SATURDAY_NOON
    });
  const thisMonday = new Date(2026, 11, 14);
  const nextMonday = new Date(2026, 11, 21);

  it('只出現在輪到的那一週，也不列入時間不固定的個案', () => {
    expect(week(thisMonday).days.flat()).toMatchObject([{ caseId: 3, date: '2026-12-15' }]);
    expect(week(nextMonday).days.flat()).toEqual([]);
    expect(week(nextMonday).flexible).toEqual([]);
  });

  it('沒輪到的那一週：留下的請假不顯示，另外排定的可以取消', () => {
    const leave = makeAppointment({
      case_id: 3,
      appointment_date: '2026-12-22',
      status: 'cancelled',
      is_from_recurring: true
    });
    expect(week(nextMonday, [leave]).days.flat()).toEqual([]);
    const extra = makeAppointment({
      case_id: 3,
      appointment_date: '2026-12-24',
      appointment_time: '15:00',
      status: 'scheduled',
      is_from_recurring: true,
      notes: '調整時間：從週2 13:00 調整至週4 15:00'
    });
    const model = week(nextMonday, [extra]);
    expect(model.days.flat()).toMatchObject([{ date: '2026-12-24', hasSlot: false }]);
    expect(model.adjustments).toEqual([]);
  });
});

describe('每週從週日開始', () => {
  // 2026-12-13 是週日，那一週到 12-19（週六）
  const SUNDAY = new Date(2026, 11, 13);

  it('七天從週日排起，週日的固定時段在第一欄', () => {
    const sundayCase = makeCase(2, { recurr_day_of_week: 7, recurr_start_time: '10:00' });
    const model = buildWeek({
      cases: [tuesday, sundayCase],
      appointments: [],
      events: [],
      firstDay: SUNDAY,
      now: SATURDAY_NOON
    });
    expect(model.dates[0]).toBe('2026-12-13');
    expect(model.dates[6]).toBe('2026-12-19');
    expect(model.days[0]).toMatchObject([{ caseId: 2, date: '2026-12-13' }]);
    expect(model.days[2]).toMatchObject([{ caseId: 1, date: '2026-12-15' }]);
  });

  it('改期的原時段寫的是這一週的那一天', () => {
    const model = buildWeek({
      cases: [tuesday],
      appointments: [
        makeAppointment({
          appointment_date: '2026-12-19',
          appointment_time: '10:00',
          is_from_recurring: true,
          notes: '調整時間：從週2 13:00 調整至週6 10:00'
        })
      ],
      events: [],
      firstDay: SUNDAY,
      now: SATURDAY_NOON
    });
    expect(model.adjustments).toMatchObject([
      { kind: 'moved', from: { date: '2026-12-15', time: '13:00' }, to: { date: '2026-12-19' } }
    ]);
  });

  it('依星期幾找到這一週的日期', () => {
    const dates = ['2026-12-13', ...DATES.slice(0, 6)];
    expect(dateOfWeekday(dates, 7)).toBe('2026-12-13');
    expect(dateOfWeekday(dates, 1)).toBe('2026-12-14');
    expect(dateOfWeekday(DATES, 7)).toBe('2026-12-20');
  });
});

describe('一週的晤談', () => {
  it('固定時段排在該週的那一天，長度用設定的預設長度', () => {
    const model = buildWeek({
      cases: [tuesday],
      appointments: [],
      events: [],
      firstDay: MONDAY,
      now: SATURDAY_NOON,
      sessionMinutes: 60
    });
    expect(model.dates).toEqual(DATES);
    expect(model.days[1]).toMatchObject([
      {
        type: 'session',
        caseId: 1,
        date: '2026-12-15',
        time: '13:00',
        duration: 60,
        kind: 'fixed',
        adjusted: false
      }
    ]);
    expect(model.adjustments).toEqual([]);
  });

  it('改期移到新的時間，列在本週調整', () => {
    const model = buildWeek({
      cases: [tuesday],
      appointments: [
        makeAppointment({
          appointment_date: '2026-12-17',
          appointment_time: '14:00',
          duration: 80,
          is_from_recurring: true,
          notes: '調整時間：從週2 13:00 調整至週4 14:00'
        })
      ],
      events: [],
      firstDay: MONDAY,
      now: SATURDAY_NOON
    });
    expect(model.days[1]).toEqual([]);
    expect(model.days[3]).toMatchObject([{ kind: 'moved', time: '14:00', duration: 80 }]);
    expect(model.adjustments).toEqual([
      {
        caseId: 1,
        name: '測試個案1',
        kind: 'moved',
        from: { date: '2026-12-15', time: '13:00' },
        to: { date: '2026-12-17', time: '14:00', duration: 80 }
      }
    ]);
  });

  it('只改長度時算「調整長度」', () => {
    const model = buildWeek({
      cases: [tuesday],
      appointments: [
        makeAppointment({
          duration: 90,
          is_from_recurring: true,
          notes: '調整時間：從週2 13:00 調整至週2 13:00'
        })
      ],
      events: [],
      firstDay: MONDAY,
      now: SATURDAY_NOON
    });
    expect(model.days[1]).toMatchObject([{ kind: 'fixed', duration: 90, adjusted: true }]);
    expect(model.adjustments).toMatchObject([{ kind: 'length', from: null, to: { duration: 90 } }]);
  });

  it('請假留在原本的位置，以請假顯示', () => {
    const model = buildWeek({
      cases: [tuesday],
      appointments: [makeAppointment({ status: 'cancelled', is_from_recurring: true })],
      events: [],
      firstDay: MONDAY,
      now: SATURDAY_NOON
    });
    expect(model.days[1]).toMatchObject([{ kind: 'leave', time: '13:00', adjusted: true }]);
    expect(model.adjustments).toMatchObject([
      { kind: 'leave', from: { date: '2026-12-15', time: '13:00' }, to: null }
    ]);
  });

  it('結案的個案不顯示', () => {
    const closed = makeCase(2, {
      recurr_day_of_week: 2,
      recurr_start_time: '15:00',
      case_status: '結案'
    });
    const model = buildWeek({
      cases: [closed],
      appointments: [],
      events: [],
      firstDay: MONDAY,
      now: SATURDAY_NOON
    });
    expect(sessions(model)).toEqual([]);
  });

  it('本週還沒結束的第一場標成下一場，看別週時不標', () => {
    const cases = [
      tuesday,
      makeCase(2, { recurr_day_of_week: 6, recurr_start_time: '11:30' }),
      makeCase(3, { recurr_day_of_week: 6, recurr_start_time: '14:00' })
    ];
    const model = buildWeek({
      cases,
      appointments: [],
      events: [],
      firstDay: MONDAY,
      now: SATURDAY_NOON
    });
    expect(
      sessions(model)
        .filter((block) => block.next)
        .map((block) => block.caseId)
    ).toEqual([2]);

    const later = buildWeek({
      cases,
      appointments: [],
      events: [],
      firstDay: new Date(2026, 11, 21),
      now: SATURDAY_NOON
    });
    expect(sessions(later).some((block) => block.next)).toBe(false);
  });
});

describe('時間不固定的個案', () => {
  const flexible = makeCase(4, { is_flexible_time: 1 });

  it('還沒排、已排、請假', () => {
    const unscheduled = buildWeek({
      cases: [flexible],
      appointments: [],
      events: [],
      firstDay: MONDAY,
      now: SATURDAY_NOON
    });
    expect(unscheduled.flexible).toEqual([
      { caseId: 4, name: '測試個案4', clientId: 'T004', state: 'unscheduled', slot: null }
    ]);

    const scheduled = buildWeek({
      cases: [flexible],
      appointments: [
        makeAppointment({ case_id: 4, appointment_date: '2026-12-14', appointment_time: '15:00' })
      ],
      events: [],
      firstDay: MONDAY,
      now: SATURDAY_NOON
    });
    expect(scheduled.flexible[0]).toMatchObject({
      state: 'scheduled',
      slot: { date: '2026-12-14', time: '15:00' }
    });
    expect(scheduled.days[0]).toMatchObject([{ kind: 'flexible', hasSlot: false }]);
    // 不固定時段的個案不列在本週調整
    expect(scheduled.adjustments).toEqual([]);

    const leave = buildWeek({
      cases: [flexible],
      appointments: [
        makeAppointment({
          case_id: 4,
          appointment_date: '2026-12-14',
          appointment_time: '15:00',
          status: 'cancelled'
        })
      ],
      events: [],
      firstDay: MONDAY,
      now: SATURDAY_NOON
    });
    expect(leave.flexible[0].state).toBe('leave');
    expect(leave.adjustments).toEqual([]);
  });
});

describe('其他行程', () => {
  it('行程的長度取自開始與結束', () => {
    const model = buildWeek({
      cases: [],
      appointments: [],
      events: [makeEvent(1, { start_time: '12:00', end_time: '14:00' })],
      firstDay: MONDAY,
      now: SATURDAY_NOON
    });
    expect(model.days[2]).toMatchObject([{ type: 'event', time: '12:00', duration: 120 }]);
  });

  it('單獨調整過的那一次顯示在調整後的時間', () => {
    const model = buildWeek({
      cases: [],
      appointments: [],
      events: [
        makeEvent(1, {
          event_date: '2026-11-04',
          repeat_rule: 'weekly',
          exceptions: [
            {
              original_date: '2026-12-16',
              event_date: '2026-12-18',
              start_time: '15:00',
              end_time: '15:30'
            }
          ]
        })
      ],
      firstDay: MONDAY,
      now: SATURDAY_NOON
    });
    expect(model.days[2]).toEqual([]);
    expect(model.days[4]).toMatchObject([
      {
        key: 'event-1-2026-12-16',
        original: '2026-12-16',
        adjusted: true,
        date: '2026-12-18',
        time: '15:00',
        duration: 30
      }
    ]);
  });
});

describe('版面', () => {
  function block(key: string, time: string, duration = 50): Block {
    return {
      type: 'event',
      key,
      event: makeEvent(1),
      original: '2026-12-16',
      adjusted: false,
      date: '2026-12-16',
      time,
      duration
    };
  }

  it('重疊的行程並排，不重疊的各自一欄', () => {
    const placed = placeDay([block('a', '13:00'), block('b', '13:30'), block('c', '15:00')]);
    expect(placed.map(({ key, lane, lanes }) => ({ key, lane, lanes }))).toEqual([
      { key: 'a', lane: 0, lanes: 2 },
      { key: 'b', lane: 1, lanes: 2 },
      { key: 'c', lane: 0, lanes: 1 }
    ]);
  });

  it('接在後面的行程不算重疊', () => {
    const placed = placeDay([block('a', '13:00', 60), block('b', '14:00', 60)]);
    expect(placed.map((item) => item.lanes)).toEqual([1, 1]);
  });

  it('格線預設 08:00 到 24:00，有更早的行程時往前延伸', () => {
    const normal = buildWeek({
      cases: [tuesday],
      appointments: [],
      events: [],
      firstDay: MONDAY,
      now: SATURDAY_NOON
    });
    expect([normal.startHour, normal.endHour]).toEqual([8, 24]);
    const early = buildWeek({
      cases: [makeCase(2, { recurr_day_of_week: 1, recurr_start_time: '07:30' })],
      appointments: [],
      events: [],
      firstDay: MONDAY,
      now: SATURDAY_NOON
    });
    expect(early.startHour).toBe(7);
  });

  it('位置與畫布相同：每小時 58px', () => {
    // 高度比時長少 3px，相鄰的兩場才分得開
    expect(blockBox(block('a', '09:10', 50), 8)).toEqual({ top: 68, height: 45 });
    expect(blockBox(block('b', '09:00', 60), 8)).toEqual({ top: 58, height: 55 });
    // 很短的行程仍看得到一行字
    expect(blockBox(block('c', '09:00', 10), 8).height).toBe(21);
    expect(endTime('23:30', 60)).toBe('24:00');
  });

  it('ISO 週次', () => {
    expect(isoWeek(MONDAY)).toEqual({ year: 2026, week: 51 });
    expect(isoWeek(new Date(2026, 11, 31))).toEqual({ year: 2026, week: 53 });
    expect(isoWeek(new Date(2027, 0, 4))).toEqual({ year: 2027, week: 1 });
  });
});

describe('寫入的資料', () => {
  it('固定時段改期附上原時段的註記，今日頁才認得', () => {
    const rows = rescheduleRows(makeCase(1, { recurr_day_of_week: 2, recurr_start_time: '9:00' }), {
      date: '2026-12-17',
      time: '14:00',
      duration: 60
    });
    expect(rows).toEqual([
      {
        appointment_date: '2026-12-17',
        appointment_time: '14:00',
        duration: 60,
        status: 'scheduled',
        is_from_recurring: true,
        notes: '調整時間：從週2 09:00 調整至週4 14:00'
      }
    ]);
    // 寫入後在那一週確實顯示成改期
    const model = buildWeek({
      cases: [makeCase(1, { recurr_day_of_week: 2, recurr_start_time: '9:00' })],
      appointments: [makeAppointment({ ...rows[0] })],
      events: [],
      firstDay: MONDAY,
      now: SATURDAY_NOON
    });
    expect(model.days[3]).toMatchObject([{ kind: 'moved', duration: 60 }]);
  });

  it('時間不固定的個案寫成排定', () => {
    const rows = rescheduleRows(makeCase(4, { is_flexible_time: 1 }), {
      date: '2026-12-20',
      time: '10:00',
      duration: 50
    });
    expect(rows[0]).toMatchObject({ is_from_recurring: false, notes: '排定時間：週7 10:00' });
  });

  it('請假記在那一場的位置', () => {
    const model = buildWeek({
      cases: [tuesday],
      appointments: [],
      events: [],
      firstDay: MONDAY,
      now: SATURDAY_NOON
    });
    const [session] = sessions(model);
    expect(leaveRows(tuesday, session)).toEqual([
      {
        appointment_date: '2026-12-15',
        appointment_time: '13:00',
        duration: 50,
        status: 'cancelled',
        is_from_recurring: true,
        notes: '標記請假'
      }
    ]);
  });

  it('重疊提醒不含自己與請假', () => {
    const cases = [tuesday, makeCase(2, { recurr_day_of_week: 2, recurr_start_time: '13:30' })];
    const model = buildWeek({
      cases,
      appointments: [],
      events: [makeEvent(9, { event_date: '2026-12-15', start_time: '14:00', end_time: '15:00' })],
      firstDay: MONDAY,
      now: SATURDAY_NOON
    });
    const hits = overlapping(model.days, { date: '2026-12-15', time: '13:00', duration: 50 }, 1);
    expect(hits.map((hit) => hit.key)).toEqual(['case-2']);
    const later = overlapping(model.days, { date: '2026-12-15', time: '13:40', duration: 60 }, 1);
    expect(later.map((hit) => hit.key)).toEqual(['case-2', 'event-9-2026-12-15']);
  });
});
