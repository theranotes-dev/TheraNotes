import { describe, expect, it } from 'vitest';

import { FORM_SECTIONS, REQUIRED_FIELDS } from '#lib/case/caseForm.ts';
import {
  allOff,
  allOn,
  countOn,
  FIELD_GROUPS,
  isOn,
  matchingPreset,
  PRESET_IDS,
  PRESETS,
  withOnly,
  withOption,
  type PresetId,
  type Visibility
} from './formFields.ts';

const options = FIELD_GROUPS.flatMap((group) => group.options);
const find = (id: string) => options.find((item) => item.id === id)!;
const onIds = (settings: Record<string, boolean>) =>
  options.filter((item) => !item.required && isOn(item, settings)).map((item) => item.id);

describe('表單欄位的分類', () => {
  it('每個表單欄位剛好對應一個選項，請假次數與附件只在個案頁', () => {
    const fields = options.flatMap((item) => item.fields);
    expect(new Set(fields).size).toBe(fields.length);
    const form = FORM_SECTIONS.flatMap((section) => section.rows.flat()).filter(
      (field) => !REQUIRED_FIELDS.includes(field)
    );
    expect([...fields].sort()).toEqual([...form, 'leave_count', 'attachments'].sort());
  });

  it('分類的數量照畫布 A18', () => {
    expect(FIELD_GROUPS.map((group) => group.options.length)).toEqual([
      6, 3, 9, 4, 3, 2, 2, 4, 3, 4
    ]);
  });
});

describe('開關選項', () => {
  it('固定時段與附件一次改整組，不動其他欄位', () => {
    const start: Visibility = { ...allOff({}), show_gender: true };
    const next = withOption(start, find('schedule'), true);
    expect(next.show_recurr_day_of_week).toBe(true);
    expect(next.show_recurr_start_time).toBe(true);
    expect(next.show_gender).toBe(true);
    expect(onIds(next)).toEqual(['gender', 'schedule']);
    expect(onIds(withOption(next, find('attachments'), true))).toContain('attachments');
    // 原本的設定不變
    expect(start.show_recurr_day_of_week).toBe(false);
  });

  it('全選、取消全選與筆數，必填的一律算進去', () => {
    const basic = FIELD_GROUPS[0];
    expect(countOn(basic, allOn({}))).toBe(6);
    expect(countOn(basic, allOff({}))).toBe(2);
    expect(onIds(allOff(allOn({})))).toEqual([]);
  });
});

describe('快速套用', () => {
  it('只列出認得的選項', () => {
    for (const id of PRESET_IDS) {
      for (const field of PRESETS[id]) expect(find(field), field).toBeDefined();
    }
  });

  it('三種場域各自加上需要的欄位，最精簡只留五項', () => {
    const beyond = (id: PresetId, other: PresetId) =>
      PRESETS[id].filter((field) => !PRESETS[other].includes(field));
    const related = ['related_person_name', 'related_person_role', 'professional_contact'];
    expect(beyond('school', 'medical')).toEqual(['department', 'case_manager']);
    expect(beyond('medical', 'community')).toEqual(related);
    expect(beyond('community', 'medical')).toEqual([
      'occupation',
      'education_level',
      'service_plan'
    ]);
    // 醫療院所含臨床資訊全部
    const clinical = FIELD_GROUPS.find((group) => group.id === 'clinical')!;
    expect(PRESETS.medical).toEqual(
      expect.arrayContaining(clinical.options.map((item) => item.id))
    );
    expect(PRESETS.minimal).toEqual(['gender', 'phone', 'case_status', 'risk_level', 'schedule']);
  });

  it('認出目前的勾選符合哪一個', () => {
    for (const id of PRESET_IDS) {
      const settings = withOnly(allOn({}), PRESETS[id]);
      expect(matchingPreset(settings)).toBe(id);
      expect(matchingPreset(withOption(settings, find('address'), id === 'minimal'))).toBeNull();
    }
    expect(matchingPreset(allOn({}))).toBeNull();
  });
});
