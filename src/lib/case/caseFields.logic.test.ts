import { describe, expect, it } from 'vitest';
import { FIELD_GROUPS } from '#lib/settings/formFields.ts';
import type { Case } from '#lib/types.ts';
import { choicesFrom, isFilled, toShown, withChoices } from './caseFields.ts';

const defaults = {
  show_phone: true,
  show_department: false,
  show_recurr_day_of_week: true,
  show_recurr_start_time: true
};
const option = (id: string) =>
  FIELD_GROUPS.flatMap((group) => group.options).find((own) => own.id === id)!;

describe('每位個案的欄位', () => {
  it('沒有調整過的跟著預設，調整過的用個案自己的', () => {
    const shown = withChoices(defaults, { department: true, schedule: false });
    expect(toShown(shown)).toMatchObject({
      phone: true,
      department: true,
      recurr_day_of_week: false,
      recurr_start_time: false
    });
  });

  it('只存與預設不同的；改回預設就不必存', () => {
    const current = withChoices(defaults, { department: true });
    expect(choicesFrom(defaults, current)).toEqual({ department: true });
    expect(choicesFrom(defaults, defaults)).toEqual({});
    // 調整之後預設也改成相同的內容
    expect(choicesFrom({ ...defaults, show_department: true }, current)).toEqual({});
  });

  it('已填寫：勾選類的欄位要有勾選才算，附件看數量', () => {
    const item = { is_recorded: 0, is_flexible_time: 1, leave_count: 0, phone: '1' } as Case;
    expect(isFilled(option('is_recorded'), item, 0)).toBe(false);
    expect(isFilled(option('is_flexible_time'), item, 0)).toBe(true);
    expect(isFilled(option('leave_count'), item, 0)).toBe(false);
    expect(isFilled(option('phone'), item, 0)).toBe(true);
    expect(isFilled(option('schedule'), item, 0)).toBe(true);
    expect(isFilled(option('attachments'), item, 0)).toBe(false);
    expect(isFilled(option('attachments'), item, 2)).toBe(true);
  });
});
