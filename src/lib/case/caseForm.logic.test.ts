import { describe, expect, it } from 'vitest';
import type { Case } from '#lib/types.ts';
import {
  clientIdTaken,
  emptyForm,
  fromCase,
  genderOptions,
  nextSlotDates,
  nextTurn,
  parseDraft,
  scheduleChanges,
  serialize,
  slotConflicts,
  suggestClientId,
  toAddArgs,
  visibleSections
} from './caseForm.ts';

function makeCase(overrides: Partial<Case> = {}): Case {
  return {
    id: 1,
    client_id: '114001',
    name: '測試甲',
    gender: '女',
    birth_date: '',
    identifier_no: '',
    case_status: '晤談中',
    recurr_day_of_week: 6,
    recurr_start_time: '10:00',
    is_flexible_time: 0,
    is_recorded: 0,
    ...overrides
  } as Case;
}

describe('新個案的預設值', () => {
  it('性別未填、晤談中、危機程度低、通報狀況不適用，開案日期為今天', () => {
    const form = emptyForm('2026-12-21', '115009');
    expect(form.client_id).toBe('115009');
    expect(form.text.gender).toBe('');
    expect(form.text.case_status).toBe('晤談中');
    expect(form.text.risk_level).toBe('低');
    expect(form.text.report_status).toBe('不適用');
    expect(form.text.case_open_date).toBe('2026-12-21');
  });

  it('個案代號建議為民國年加三位流水號', () => {
    const cases = Array.from({ length: 14 }, (_, index) => makeCase({ client_id: `A${index}` }));
    expect(suggestClientId(cases, new Date(2026, 11, 21))).toBe('115015');
    expect(suggestClientId([], new Date(2027, 0, 1))).toBe('116001');
  });

  it('刪除過個案時，不建議已有人使用的代號', () => {
    // 原本有三位，刪掉 115001 之後剩兩位
    const cases = [makeCase({ client_id: '115002' }), makeCase({ client_id: '115003' })];
    expect(suggestClientId(cases, new Date(2026, 11, 21))).toBe('115004');
  });
});

describe('性別選項', () => {
  it('照畫布的順序，最後是未填', () => {
    expect(genderOptions('')).toEqual(['女', '男', '非二元性別', '']);
  });

  it('舊資料的「其他」保留成一個選項', () => {
    expect(genderOptions('其他')).toEqual(['女', '男', '非二元性別', '其他', '']);
  });
});

describe('欄位顯示設定', () => {
  it('關閉的欄位不顯示，個案代號與姓名一定顯示', () => {
    const sections = visibleSections({ show_gender: false, show_birth_date: false });
    const basic = sections.find((section) => section.id === 'basic');
    expect(basic?.rows[0]).toEqual(['client_id', 'name']);
    expect(basic?.rows.flat()).not.toContain('gender');
    expect(basic?.rows.flat()).toContain('identifier_no');
  });

  it('整類都關閉時不列出這一類', () => {
    const sections = visibleSections({
      show_phone: false,
      show_email: false,
      show_address: false
    });
    expect(sections.map((section) => section.id)).not.toContain('contact');
  });
});

describe('送出前的整理', () => {
  it('新增：沒填的欄位送 null，性別、生日、身分證字號送空字串，附件先不送', () => {
    const form = emptyForm('2026-12-21', ' 115001 ');
    form.name = ' 測試乙 ';
    form.text.phone = '';
    form.text.family_genogram = 'attachment:9/a.pdf';
    form.recurr_day_of_week = 3;
    const args = toAddArgs(form);
    expect(args.clientId).toBe('115001');
    expect(args.name).toBe('測試乙');
    expect(args.gender).toBe('');
    expect(args.birthDate).toBe('');
    expect(args.identifierNo).toBe('');
    expect(args.phone).toBeNull();
    expect(args.caseStatus).toBe('晤談中');
    expect(args.recurrDayOfWeek).toBe(3);
    expect(args.isFlexibleTime).toBe(false);
    expect(args.isRecorded).toBe(false);
    expect(args.familyGenogram).toBeNull();
  });
});

describe('草稿', () => {
  it('讀回先前的內容', () => {
    const base = emptyForm('2026-12-21', '115001');
    const edited = emptyForm('2026-12-21', '115001');
    edited.name = '測試丙';
    edited.text.phone = '0911';
    edited.recurr_day_of_week = 2;
    expect(parseDraft(serialize(edited), base)).toEqual(edited);
  });

  it('家庭圖只從草稿帶回「已移除」，不帶回可能已不存在的附件', () => {
    const base = emptyForm('2026-12-21');
    base.text.family_genogram = 'attachment:8/新.png';
    const old = emptyForm('2026-12-21');
    old.text.family_genogram = 'attachment:3/舊.png';
    expect(parseDraft(serialize(old), base)?.text.family_genogram).toBe('attachment:8/新.png');
    old.text.family_genogram = '';
    expect(parseDraft(serialize(old), base)?.text.family_genogram).toBe('');
  });

  it('格式不對時回傳 null', () => {
    const base = emptyForm('2026-12-21');
    expect(parseDraft('不是 JSON', base)).toBeNull();
    expect(parseDraft('{"clientId":"1"}', base)).toBeNull();
  });
});

describe('隔週', () => {
  // 2026-12-22 是週二
  const now = new Date(2026, 11, 22, 10);

  it('可選的起點是今天起最近兩次的那個星期幾，今天也算', () => {
    expect(nextSlotDates(2, now)).toEqual(['2026-12-22', '2026-12-29']);
    expect(nextSlotDates(7, now)).toEqual(['2026-12-27', '2027-01-03']);
  });

  it('還沒選過時是最近的那一天；存入頻率與起算日', () => {
    const form = emptyForm('2026-12-22');
    form.recurr_day_of_week = 4;
    expect(toAddArgs(form, now)).toMatchObject({ recurrIntervalWeeks: 1, recurrAnchorDate: null });
    form.recurr_interval_weeks = 2;
    expect(toAddArgs(form, now)).toMatchObject({
      recurrIntervalWeeks: 2,
      recurrAnchorDate: '2026-12-24'
    });
    form.recurr_anchor_date = '2026-12-31';
    expect(toAddArgs(form, now)).toMatchObject({ recurrAnchorDate: '2026-12-31' });
  });

  it('開啟舊的隔週個案時，依起算日推算下一次；改了星期幾仍是同一週', () => {
    const item = makeCase({ recurr_interval_weeks: 2, recurr_anchor_date: '2026-12-05' });
    const form = fromCase(item);
    expect(nextTurn(form, now)).toBe('2027-01-02');
    form.recurr_day_of_week = 4;
    expect(nextTurn(form, now)).toBe('2026-12-31');
    expect(scheduleChanges(form, now)).toMatchObject({
      recurr_interval_weeks: 2,
      recurr_anchor_date: '2026-12-31'
    });
  });

  it('取消星期幾後不留下隔週；改回每週時清掉起算日', () => {
    const item = makeCase({ recurr_interval_weeks: 2, recurr_anchor_date: '2026-12-05' });
    const form = fromCase(item);
    form.recurr_day_of_week = null;
    expect(scheduleChanges(form, now)).toMatchObject({
      recurr_interval_weeks: 1,
      recurr_anchor_date: null
    });
    const weekly = { ...fromCase(item), recurr_interval_weeks: 1 };
    expect(scheduleChanges(weekly, now).recurr_anchor_date).toBeNull();
  });

  it('個案頁修改固定時段：沒有選星期幾就沒有固定時段，開始時間一併清空', () => {
    const form = fromCase(makeCase());
    expect(scheduleChanges(form, now)).toEqual({
      recurr_day_of_week: 6,
      recurr_start_time: '10:00',
      recurr_interval_weeks: 1,
      recurr_anchor_date: null,
      is_flexible_time: 0
    });
    form.recurr_day_of_week = null;
    form.is_flexible_time = true;
    expect(scheduleChanges(form, now)).toMatchObject({
      recurr_day_of_week: null,
      recurr_start_time: null,
      is_flexible_time: 1
    });
  });

  it('較早的草稿沒有這兩項時，沿用原本的值', () => {
    const base = fromCase(makeCase({ recurr_interval_weeks: 2, recurr_anchor_date: '2026-12-05' }));
    const saved = JSON.parse(serialize(base));
    delete saved.recurr_interval_weeks;
    delete saved.recurr_anchor_date;
    expect(parseDraft(JSON.stringify(saved), base)).toEqual(base);
  });

  it('兩位都是隔週而且錯開時不算重疊', () => {
    const other = makeCase({ id: 2, recurr_interval_weeks: 2, recurr_anchor_date: '2026-12-26' });
    const form = emptyForm('2026-12-22');
    form.recurr_day_of_week = 6;
    form.text.recurr_start_time = '10:00';
    expect(slotConflicts(form, [other], 50, undefined, now)).toHaveLength(1);
    form.recurr_interval_weeks = 2;
    expect(slotConflicts(form, [other], 50, undefined, now)).toHaveLength(1);
    form.recurr_anchor_date = '2027-01-02';
    expect(slotConflicts(form, [other], 50, undefined, now)).toEqual([]);
  });
});

describe('固定時段重疊', () => {
  const others = [
    makeCase({ id: 2, name: '測試丁' }),
    makeCase({ id: 3, name: '測試戊', case_status: '結案' }),
    makeCase({ id: 4, name: '測試己', is_flexible_time: 1 }),
    makeCase({ id: 5, name: '測試庚', recurr_start_time: '11:00' })
  ];

  function at(day: number, time: string) {
    const form = emptyForm('2026-12-21');
    form.recurr_day_of_week = day;
    form.text.recurr_start_time = time;
    return form;
  }

  it('同一天而且時間重疊才算，已結案與時間不固定的不算', () => {
    expect(slotConflicts(at(6, '10:00'), others, 50).map((item) => item.name)).toEqual(['測試丁']);
    expect(slotConflicts(at(6, '10:30'), others, 50).map((item) => item.name)).toEqual([
      '測試丁',
      '測試庚'
    ]);
    expect(slotConflicts(at(5, '10:00'), others, 50)).toEqual([]);
  });

  it('不把自己算進去；時間不固定時不檢查', () => {
    expect(slotConflicts(at(6, '10:00'), others, 50, 2)).toEqual([]);
    const flexible = at(6, '10:00');
    flexible.is_flexible_time = true;
    expect(slotConflicts(flexible, others, 50)).toEqual([]);
  });
});

describe('個案代號重複', () => {
  const others = [makeCase({ id: 2, client_id: '114002' })];

  it('其他個案用過的代號不能再用，自己的可以', () => {
    expect(clientIdTaken(' 114002 ', others)).toBe(true);
    expect(clientIdTaken('114002', others, 2)).toBe(false);
    expect(clientIdTaken('114003', others)).toBe(false);
  });
});
