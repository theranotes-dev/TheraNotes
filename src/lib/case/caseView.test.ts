import { afterEach, describe, expect, it } from 'vitest';
import { dateDisplay } from '#lib/i18n/dateFormat.svelte.ts';
import { nextOccurrenceFor } from '#lib/today/schedule.ts';
import type { Appointment, Case, Session } from '#lib/types.ts';
import {
  ageOf,
  fieldText,
  fileName,
  hasValue,
  isVisible,
  maskValue,
  newestFirst,
  scheduleOf,
  scheduleText,
  sessionStamp,
  tagsOf
} from './caseView.ts';

afterEach(() => {
  dateDisplay.format = 'iso';
});

function makeCase(fields: Partial<Case> = {}): Case {
  return {
    id: 1,
    client_id: 'T001',
    name: '測試甲',
    case_status: '晤談中',
    is_recorded: 0,
    is_flexible_time: 0,
    recurr_day_of_week: 6,
    recurr_start_time: '14:00',
    ...fields
  } as Case;
}

describe('遮罩', () => {
  it('身分證留前兩碼與後兩碼', () => {
    expect(maskValue('identifier_no', 'A223456721')).toBe('A2●●●●●●21');
  });
  it('電話留前四碼與最後一碼，連字號保留', () => {
    expect(maskValue('phone', '0912-345-678')).toBe('0912-●●●-●●8');
  });
  it('Email 留帳號前兩個字與網域', () => {
    expect(maskValue('email', 'yeh.test@example.com')).toBe('ye●●@example.com');
  });
  it('地址留前六個字', () => {
    expect(maskValue('address', '臺北市大安區測試路一段 1 號')).toBe('臺北市大安區●●●');
  });
  it('太短的內容整個遮住，不洩漏長度以外的資訊', () => {
    expect(maskValue('identifier_no', 'A12')).toBe('●●●');
    expect(maskValue('phone', '')).toBe('');
  });
});

describe('時段與欄位文字', () => {
  it('固定時段寫成每週幾幾點', () => {
    expect(scheduleOf(makeCase())).toEqual({
      kind: 'fixed',
      weekday: '週六',
      time: '14:00',
      fortnightly: false
    });
    expect(scheduleText(makeCase())).toBe('每週六 14:00');
    expect(
      scheduleText(makeCase({ recurr_interval_weeks: 2, recurr_anchor_date: '2026-12-19' }))
    ).toBe('隔週六 14:00');
  });
  it('不固定與未設定', () => {
    expect(scheduleText(makeCase({ is_flexible_time: 1 }))).toBe('時間不固定');
    expect(scheduleText(makeCase({ recurr_day_of_week: null }))).toBe('');
  });
  it('生日附上足歲，生日還沒到要少一歲', () => {
    const now = new Date(2026, 11, 21);
    expect(ageOf('1996-03-12', now)).toBe(30);
    expect(ageOf('1996-12-22', now)).toBe(29);
    expect(ageOf('不是日期', now)).toBeNull();
    expect(fieldText(makeCase({ birth_date: '1996-03-12' }), 'birth_date', now)).toBe(
      '1996-03-12（30 歲）'
    );
  });
  it('日期依設定頁的日期格式顯示', () => {
    const now = new Date(2026, 11, 21);
    dateDisplay.format = 'roc';
    const item = makeCase({
      birth_date: '1996-03-12',
      case_open_date: '2026-09-01',
      case_close_date: ' 2026-12-20 '
    });
    expect(fieldText(item, 'birth_date', now)).toBe('85/03/12（30 歲）');
    expect(fieldText(item, 'case_open_date')).toBe('115/09/01');
    expect(fieldText(item, 'case_close_date')).toBe('115/12/20');
    dateDisplay.format = 'slash';
    expect(sessionStamp({ session_date: '2026-12-05', session_time: '14:00:00' })).toBe(
      '2026/12/05 14:00'
    );
  });
  it('同意錄音一律有值，請假 0 次視為未填', () => {
    expect(fieldText(makeCase({ is_recorded: 1 }), 'is_recorded')).toBe('是');
    expect(fieldText(makeCase(), 'is_recorded')).toBe('否');
    expect(hasValue(makeCase({ leave_count: 0 }), 'leave_count')).toBe(false);
    expect(fieldText(makeCase({ leave_count: 2 }), 'leave_count')).toBe('2 次');
  });
  it('空白字串視為未填', () => {
    expect(hasValue(makeCase({ phone: '  ' }), 'phone')).toBe(false);
    expect(fieldText(makeCase({ phone: null }), 'phone')).toBe('');
  });
  it('固定時段跟著「固定諮商日」的顯示設定', () => {
    expect(isVisible('schedule', { recurr_day_of_week: false })).toBe(false);
    expect(isVisible('schedule', {})).toBe(true);
    expect(isVisible('phone', null)).toBe(true);
  });
});

describe('標籤、附件與紀錄', () => {
  it('取出 # 標籤', () => {
    expect(tagsOf(makeCase({ case_tags: '#睡眠 #家庭' }))).toEqual(['睡眠', '家庭']);
    expect(tagsOf(makeCase({ case_tags: null }))).toEqual([]);
  });
  it('參照與舊版路徑只取檔名', () => {
    expect(fileName('x/同意書.pdf')).toBe('同意書.pdf');
    expect(fileName('attachment:3/家庭圖.png')).toBe('家庭圖.png');
  });
  it('紀錄由新到舊，同一天比時間', () => {
    const list = [
      { id: 1, session_date: '2026-12-05', session_time: '14:00' },
      { id: 2, session_date: '2026-12-12', session_time: '09:00' },
      { id: 3, session_date: '2026-12-12', session_time: '14:00' }
    ] as Session[];
    expect(newestFirst(list).map((s) => s.id)).toEqual([3, 2, 1]);
    expect(sessionStamp(list[0])).toBe('2026-12-05 14:00');
    expect(sessionStamp({ session_date: '2026-12-05', session_time: null })).toBe('2026-12-05');
  });
});

describe('下次晤談', () => {
  // 2026-12-21 是週一
  const now = new Date(2026, 11, 21, 10, 0);
  it('取本週的固定時段', () => {
    expect(nextOccurrenceFor(makeCase(), [], now)).toMatchObject({
      date: '2026-12-26',
      time: '14:00'
    });
  });
  it('今天那場已經結束就看下週', () => {
    const item = makeCase({ recurr_day_of_week: 1, recurr_start_time: '08:00' });
    expect(nextOccurrenceFor(item, [], now)?.date).toBe('2026-12-28');
  });
  it('本週請假就看下週；只算這位個案的調整', () => {
    const leave = {
      case_id: 1,
      appointment_date: '2026-12-26',
      appointment_time: '14:00',
      duration: 50,
      status: 'cancelled',
      is_from_recurring: true,
      notes: null
    } as Appointment;
    expect(nextOccurrenceFor(makeCase(), [leave], now)?.date).toBe('2027-01-02');
    expect(nextOccurrenceFor(makeCase(), [{ ...leave, case_id: 2 }], now)?.date).toBe('2026-12-26');
  });
  it('已結案或沒有時段的個案沒有下次', () => {
    expect(nextOccurrenceFor(makeCase({ case_status: '結案' }), [], now)).toBeNull();
    expect(nextOccurrenceFor(makeCase({ is_flexible_time: 1 }), [], now)).toBeNull();
  });
});
