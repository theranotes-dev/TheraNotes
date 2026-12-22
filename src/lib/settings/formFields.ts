// 設定「表單欄位」（畫布 A18）的分類、選項與快速套用，純函式。
// 設定是後端的 FieldVisibilitySettings，鍵是「show_欄位名」，與個案表單、個案頁、匯出共用。
import type { MessageKey } from '#lib/i18n/index.svelte.ts';

export type Visibility = Record<string, boolean>;

export type FieldOption = {
  id: string;
  label: MessageKey;
  /** 這個選項控制哪些欄位；必填的選項沒有設定可改 */
  fields: string[];
  required?: boolean;
};

export type FieldGroup = { id: string; title: MessageKey; options: FieldOption[] };

const option = (id: string, label: MessageKey, fields: string[] = [id]): FieldOption => ({
  id,
  label,
  fields
});

/** 照畫布 A18 的 10 類與順序 */
export const FIELD_GROUPS: FieldGroup[] = [
  {
    id: 'basic',
    title: 'casePanel.basic',
    options: [
      { id: 'client_id', label: 'settings.form.client_id', fields: [], required: true },
      { id: 'name', label: 'settings.form.name', fields: [], required: true },
      option('gender', 'caseField.gender'),
      option('birth_date', 'settings.form.birth_date'),
      option('identifier_no', 'caseField.identifier_no'),
      option('department', 'caseField.department')
    ]
  },
  {
    id: 'contact',
    title: 'casePanel.contact',
    options: [
      option('phone', 'caseField.phone'),
      option('email', 'caseField.email'),
      option('address', 'caseField.address')
    ]
  },
  {
    id: 'management',
    title: 'casePanel.management',
    options: [
      option('case_status', 'caseField.case_status'),
      option('risk_level', 'caseField.risk_level'),
      option('report_status', 'caseField.report_status'),
      option('case_source', 'caseField.case_source'),
      option('case_manager', 'settings.form.case_manager'),
      option('case_open_date', 'caseField.case_open_date'),
      option('case_close_date', 'caseField.case_close_date'),
      option('case_close_reason', 'caseField.case_close_reason'),
      option('leave_count', 'caseField.leave_count')
    ]
  },
  {
    id: 'sessions',
    title: 'casePanel.sessions',
    options: [
      option('schedule', 'caseField.schedule', ['recurr_day_of_week', 'recurr_start_time']),
      option('is_flexible_time', 'settings.form.is_flexible_time'),
      option('counseling_location', 'caseField.counseling_location'),
      option('is_recorded', 'settings.form.is_recorded')
    ]
  },
  {
    id: 'emergency',
    title: 'casePanel.emergency',
    options: [
      option('emergency_contact_name', 'caseField.emergency_contact_name'),
      option('emergency_contact_relation', 'caseField.emergency_contact_relation'),
      option('emergency_contact_phone', 'caseField.emergency_contact_phone')
    ]
  },
  {
    id: 'background',
    title: 'casePanel.background',
    options: [
      option('occupation', 'caseField.occupation'),
      option('education_level', 'caseField.education_level')
    ]
  },
  {
    id: 'family',
    title: 'casePanel.family',
    options: [
      option('family_situation', 'caseField.family_situation'),
      option('family_genogram', 'caseField.family_genogram')
    ]
  },
  {
    id: 'clinical',
    title: 'casePanel.clinical',
    options: [
      option('case_conceptualization', 'caseField.case_conceptualization'),
      option('psychiatric_diagnosis', 'caseField.psychiatric_diagnosis'),
      option('medication', 'caseField.medication'),
      option('medical_history', 'caseField.medical_history')
    ]
  },
  {
    id: 'related',
    title: 'casePanel.related',
    options: [
      option('related_person_name', 'caseField.related_person_name'),
      option('related_person_role', 'caseField.related_person_role'),
      option('professional_contact', 'caseField.professional_contact')
    ]
  },
  {
    id: 'other',
    title: 'casePanel.other',
    options: [
      option('case_tags', 'caseField.case_tags'),
      option('remarks', 'caseField.remarks'),
      option('attachments', 'settings.form.attachments', [
        'attachment_1',
        'attachment_2',
        'attachment_3'
      ]),
      option('service_plan', 'caseField.service_plan')
    ]
  }
];

const OPTIONS = FIELD_GROUPS.flatMap((group) => group.options).filter((item) => !item.required);

export type PresetId = 'school' | 'community' | 'medical' | 'minimal';
export const PRESET_IDS: readonly PresetId[] = ['school', 'community', 'medical', 'minimal'];

const RELATED = ['related_person_name', 'related_person_role', 'professional_contact'];
/** 不是每個場域都用得到的欄位：學校、社區與醫療各自加上需要的，其餘欄位三種都有 */
const EXTRA = [
  'department',
  'case_manager',
  'occupation',
  'education_level',
  'service_plan',
  ...RELATED
];
const COMMON = OPTIONS.map((item) => item.id).filter((id) => !EXTRA.includes(id));

/** 快速套用各自勾選的選項 */
export const PRESETS: Record<PresetId, readonly string[]> = {
  school: [...COMMON, 'department', 'case_manager', ...RELATED],
  community: [...COMMON, 'occupation', 'education_level', 'service_plan'],
  medical: [...COMMON, ...RELATED],
  minimal: ['gender', 'phone', 'case_status', 'risk_level', 'schedule']
};

export function isOn(item: FieldOption, settings: Visibility): boolean {
  return item.required || item.fields.some((field) => settings[`show_${field}`]);
}

/** 開關一個選項，回傳新的設定 */
export function withOption(settings: Visibility, item: FieldOption, on: boolean): Visibility {
  return { ...settings, ...Object.fromEntries(item.fields.map((field) => [`show_${field}`, on])) };
}

/** 只開啟列出的選項，其他都關閉 */
export function withOnly(settings: Visibility, ids: readonly string[]): Visibility {
  return OPTIONS.reduce((next, item) => withOption(next, item, ids.includes(item.id)), settings);
}

export function allOn(settings: Visibility): Visibility {
  return withOnly(
    settings,
    OPTIONS.map((item) => item.id)
  );
}

export function allOff(settings: Visibility): Visibility {
  return withOnly(settings, []);
}

export function countOn(group: FieldGroup, settings: Visibility): number {
  return group.options.filter((item) => isOn(item, settings)).length;
}

/** 兩份設定的勾選是否相同 */
export function sameChoices(a: Visibility, b: Visibility): boolean {
  return OPTIONS.every((item) => isOn(item, a) === isOn(item, b));
}

/** 目前的勾選與哪一個快速套用完全相同；都不同時是 null */
export function matchingPreset(settings: Visibility): PresetId | null {
  return (
    PRESET_IDS.find((id) =>
      OPTIONS.every((item) => isOn(item, settings) === PRESETS[id].includes(item.id))
    ) ?? null
  );
}
