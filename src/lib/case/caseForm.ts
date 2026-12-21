// 新增與編輯個案表單（畫布 A7、A41）的規則：分類與欄位的排列、預設值、送出前的整理。
// 這裡只做計算，不讀寫資料庫，方便測試。
import { FIELD_CONFIGS, snakeToCamel } from '#lib/fieldConfig.ts';
import type { MessageKey } from '#lib/i18n/index.svelte.ts';
import type { Case } from '#lib/types.ts';

export type Control = 'text' | 'seg' | 'select' | 'date' | 'time' | 'textarea' | 'file' | 'check';

/** 表單裡的值：文字欄位一律用字串，空字串代表沒有填 */
export interface CaseFormValues {
  client_id: string;
  name: string;
  /** 固定諮商日，1 是週一，7 是週日；沒有選是 null */
  recurr_day_of_week: number | null;
  is_flexible_time: boolean;
  is_recorded: boolean;
  text: Record<string, string>;
}

export interface FormSection {
  id: string;
  title: MessageKey;
  /** 一列一組欄位，照畫布的排法 */
  rows: string[][];
}

/** 分類的順序照畫布左邊的清單；畫布沒列出的三類接在其他資訊之前 */
export const FORM_SECTIONS: FormSection[] = [
  {
    id: 'basic',
    title: 'casePanel.basic',
    rows: [['client_id', 'name'], ['gender', 'birth_date', 'identifier_no'], ['department']]
  },
  {
    id: 'management',
    title: 'casePanel.management',
    rows: [
      ['case_status', 'risk_level', 'case_open_date'],
      ['case_source', 'report_status', 'case_manager'],
      ['case_close_date'],
      ['case_close_reason']
    ]
  },
  {
    id: 'sessions',
    title: 'casePanel.sessions',
    rows: [
      ['recurr_day_of_week', 'recurr_start_time', 'counseling_location'],
      ['is_flexible_time'],
      ['is_recorded']
    ]
  },
  { id: 'contact', title: 'casePanel.contact', rows: [['phone', 'email'], ['address']] },
  {
    id: 'emergency',
    title: 'casePanel.emergency',
    rows: [['emergency_contact_name', 'emergency_contact_relation', 'emergency_contact_phone']]
  },
  {
    id: 'clinical',
    title: 'casePanel.clinical',
    rows: [
      ['case_conceptualization'],
      ['psychiatric_diagnosis'],
      ['medication'],
      ['medical_history']
    ]
  },
  { id: 'family', title: 'casePanel.family', rows: [['family_situation'], ['family_genogram']] },
  { id: 'background', title: 'casePanel.background', rows: [['occupation', 'education_level']] },
  { id: 'service', title: 'casePanel.service', rows: [['service_plan']] },
  {
    id: 'related',
    title: 'casePanel.related',
    rows: [['related_person_name', 'related_person_role'], ['professional_contact']]
  },
  {
    id: 'other',
    title: 'casePanel.other',
    rows: [['case_tags'], ['remarks'], ['attachment_1'], ['attachment_2'], ['attachment_3']]
  }
];

const CONTROLS: Record<string, Control> = {
  gender: 'seg',
  case_status: 'seg',
  risk_level: 'seg',
  recurr_day_of_week: 'seg',
  report_status: 'select',
  education_level: 'select',
  birth_date: 'date',
  case_open_date: 'date',
  case_close_date: 'date',
  recurr_start_time: 'time',
  case_close_reason: 'textarea',
  family_situation: 'textarea',
  case_conceptualization: 'textarea',
  medication: 'textarea',
  medical_history: 'textarea',
  professional_contact: 'textarea',
  remarks: 'textarea',
  family_genogram: 'file',
  attachment_1: 'file',
  attachment_2: 'file',
  attachment_3: 'file',
  is_flexible_time: 'check',
  is_recorded: 'check'
};

export function controlOf(field: string): Control {
  return CONTROLS[field] ?? 'text';
}

/** 個案代號與姓名必填，不受欄位顯示設定影響 */
export const REQUIRED_FIELDS = ['client_id', 'name'];

/** 存成附件的欄位 */
export const FILE_SLOTS = ['family_genogram', 'attachment_1', 'attachment_2', 'attachment_3'];

/** 性別的選項，照畫布的順序；空字串是「未填」 */
export const GENDER_OPTIONS = ['女', '男', '非二元性別', ''];

/**
 * 性別選項。舊資料若是清單以外的值（例如 1.x 的「其他」），把它排在「未填」之前，
 * 讓原本的值照樣顯示，不會因為開啟表單就被改掉。
 */
export function genderOptions(current: string): string[] {
  if (GENDER_OPTIONS.includes(current)) return GENDER_OPTIONS;
  return [...GENDER_OPTIONS.slice(0, -1), current, ''];
}

/** 下拉與分段選項：沿用現有的選項值 */
export function optionsOf(field: string): string[] {
  return FIELD_CONFIGS.find((item) => item.name === field)?.options ?? [];
}

/** 表單裡當成文字處理的欄位 */
const TEXT_FIELDS = FORM_SECTIONS.flatMap((section) => section.rows.flat()).filter(
  (field) =>
    !REQUIRED_FIELDS.includes(field) &&
    field !== 'recurr_day_of_week' &&
    controlOf(field) !== 'check'
);

export function isShown(field: string, visibility: Record<string, boolean>): boolean {
  if (REQUIRED_FIELDS.includes(field)) return true;
  return visibility[`show_${field}`] !== false;
}

/** 只留下啟用的欄位；整類都沒有啟用的欄位就不列出這一類 */
export function visibleSections(visibility: Record<string, boolean>): FormSection[] {
  return FORM_SECTIONS.map((section) => ({
    ...section,
    rows: section.rows
      .map((row) => row.filter((field) => isShown(field, visibility)))
      .filter((row) => row.length > 0)
  })).filter((section) => section.rows.length > 0);
}

/** 建議的個案代號：民國年加三位流水號（沿用 1.x 的規則） */
export function suggestClientId(caseCount: number, now: Date): string {
  return `${now.getFullYear() - 1911}${String(caseCount + 1).padStart(3, '0')}`;
}

/** 新個案的預設值：性別未填、晤談中、危機程度低、未通報，開案日期為今天 */
export function emptyForm(today: string, clientId = ''): CaseFormValues {
  const text: Record<string, string> = {};
  for (const field of TEXT_FIELDS) text[field] = '';
  text.case_status = '晤談中';
  text.risk_level = '低';
  text.report_status = '未通報';
  text.case_open_date = today;
  return {
    client_id: clientId,
    name: '',
    recurr_day_of_week: null,
    is_flexible_time: false,
    is_recorded: false,
    text
  };
}

export function fromCase(item: Case): CaseFormValues {
  const source = item as unknown as Record<string, unknown>;
  const text: Record<string, string> = {};
  for (const field of TEXT_FIELDS) {
    const value = source[field];
    text[field] = value === null || value === undefined ? '' : String(value);
  }
  return {
    client_id: item.client_id,
    name: item.name,
    recurr_day_of_week: item.recurr_day_of_week || null,
    is_flexible_time: Boolean(item.is_flexible_time),
    is_recorded: Boolean(item.is_recorded),
    text
  };
}

// 這幾欄在後端是必有文字的欄位，沒填時送空字串；其他欄位沒填時送 null
const NEVER_NULL = ['gender', 'birth_date', 'identifier_no'];

function cleaned(values: CaseFormValues): Record<string, string | null> {
  const result: Record<string, string | null> = {};
  for (const field of TEXT_FIELDS) {
    const value = values.text[field] ?? '';
    result[field] = value === '' && !NEVER_NULL.includes(field) ? null : value;
  }
  // 個案狀態一定要有值
  result.case_status = result.case_status || '晤談中';
  return result;
}

/** add_case 指令的參數（欄位名稱轉成駝峰式） */
export function toAddArgs(values: CaseFormValues): Record<string, unknown> {
  const args: Record<string, unknown> = {
    clientId: values.client_id.trim(),
    name: values.name.trim(),
    isRecorded: values.is_recorded,
    isFlexibleTime: values.is_flexible_time,
    recurrDayOfWeek: values.recurr_day_of_week
  };
  for (const [field, value] of Object.entries(cleaned(values))) {
    // 附件要等個案建立後才能存入
    args[snakeToCamel(field)] = FILE_SLOTS.includes(field) ? null : value;
  }
  return args;
}

/** update_case 指令要的整筆個案資料；表單沒有的欄位（例如請假次數）保留原值 */
export function toCase(values: CaseFormValues, original: Case): Case {
  return {
    ...original,
    ...cleaned(values),
    client_id: values.client_id.trim(),
    name: values.name.trim(),
    recurr_day_of_week: values.recurr_day_of_week,
    is_flexible_time: values.is_flexible_time ? 1 : 0,
    is_recorded: values.is_recorded ? 1 : 0
  } as Case;
}

/** 草稿與「有沒有改過」的比對都用這個字串 */
export function serialize(values: CaseFormValues): string {
  return JSON.stringify(values);
}

/** 讀回草稿；格式不對時回傳 null */
export function parseDraft(saved: string, base: CaseFormValues): CaseFormValues | null {
  try {
    const data = JSON.parse(saved) as Partial<CaseFormValues>;
    if (!data || typeof data !== 'object' || typeof data.text !== 'object' || !data.text) {
      return null;
    }
    const text = { ...base.text };
    for (const field of Object.keys(text)) {
      const value = (data.text as Record<string, unknown>)[field];
      if (typeof value === 'string') text[field] = value;
    }
    return {
      client_id: typeof data.client_id === 'string' ? data.client_id : base.client_id,
      name: typeof data.name === 'string' ? data.name : base.name,
      recurr_day_of_week:
        typeof data.recurr_day_of_week === 'number' ? data.recurr_day_of_week : null,
      is_flexible_time: Boolean(data.is_flexible_time),
      is_recorded: Boolean(data.is_recorded),
      text
    };
  } catch {
    return null;
  }
}

function minutesOf(time: string): number | null {
  const match = /^(\d{1,2}):(\d{2})/.exec(time);
  return match ? Number(match[1]) * 60 + Number(match[2]) : null;
}

const OPEN_STATUSES = ['即將開案', '晤談中'];

/**
 * 同一個固定時段已有哪些個案：同一天，而且兩場晤談的時間重疊。
 * 已結案、取消、轉介，以及晤談時間不固定的個案不算。
 */
export function slotConflicts(
  values: CaseFormValues,
  cases: Case[],
  sessionMinutes: number,
  selfId?: number
): Case[] {
  const start = minutesOf(values.text.recurr_start_time ?? '');
  if (values.is_flexible_time || !values.recurr_day_of_week || start === null) return [];
  return cases.filter((other) => {
    if (other.id === selfId || other.is_flexible_time) return false;
    if (!OPEN_STATUSES.includes(other.case_status)) return false;
    if (other.recurr_day_of_week !== values.recurr_day_of_week) return false;
    const otherStart = minutesOf(other.recurr_start_time ?? '');
    return otherStart !== null && Math.abs(otherStart - start) < sessionMinutes;
  });
}

/** 個案代號是否已被其他個案使用 */
export function clientIdTaken(clientId: string, cases: Case[], selfId?: number): boolean {
  const wanted = clientId.trim();
  return wanted !== '' && cases.some((other) => other.id !== selfId && other.client_id === wanted);
}
