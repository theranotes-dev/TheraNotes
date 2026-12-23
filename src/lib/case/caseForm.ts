// 新增與編輯個案表單（畫布 A7、A41）的規則：分類與欄位的排列、預設值、送出前的整理。
// 這裡只做計算，不讀寫資料庫，方便測試。
import type { MessageKey } from '#lib/i18n/index.svelte.ts';
import {
  addDays,
  isFortnightly,
  isOnWeek,
  parseYmd,
  startOfWeek,
  toYmd,
  weekdayDate
} from '#lib/today/schedule.ts';
import type { Case } from '#lib/types.ts';

export type Control = 'text' | 'seg' | 'select' | 'date' | 'time' | 'textarea' | 'file' | 'check';

/** 表單裡的值：文字欄位一律用字串，空字串代表沒有填 */
export interface CaseFormValues {
  client_id: string;
  name: string;
  /** 固定諮商日，1 是週一，7 是週日；沒有選是 null */
  recurr_day_of_week: number | null;
  /** 每幾週一次：1 是每週，2 是隔週 */
  recurr_interval_weeks: number;
  /** 隔週時，其中一次有晤談的日期 */
  recurr_anchor_date: string | null;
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

/** 分類的順序照畫布左邊的清單；畫布沒列出的兩類接在其他資訊之前 */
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
  {
    id: 'related',
    title: 'casePanel.related',
    rows: [['related_person_name', 'related_person_role'], ['professional_contact']]
  },
  {
    id: 'other',
    title: 'casePanel.other',
    rows: [['case_tags'], ['remarks'], ['service_plan']]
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
  is_flexible_time: 'check',
  is_recorded: 'check'
};

export function controlOf(field: string): Control {
  return CONTROLS[field] ?? 'text';
}

/** 個案代號與姓名必填，不受欄位顯示設定影響 */
export const REQUIRED_FIELDS = ['client_id', 'name'];

/** 內容是一份附件的欄位；其他附件在個案頁的附件分頁加入，不在表單裡 */
export const FILE_SLOTS = ['family_genogram'];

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
    recurr_interval_weeks: 1,
    recurr_anchor_date: null,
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
    recurr_interval_weeks: isFortnightly(item) ? 2 : 1,
    recurr_anchor_date: isFortnightly(item) ? item.recurr_anchor_date : null,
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

/** 隔週可選的兩個起點：今天起最近兩次的那個星期幾 */
export function nextSlotDates(weekday: number, now: Date): string[] {
  const first = addDays(now, ((weekday % 7) - now.getDay() + 7) % 7);
  return [toYmd(first), toYmd(addDays(first, 7))];
}

/**
 * 隔週的下一次晤談是哪一天（nextSlotDates 的其中一個）。還沒選過時是最近的那一天。
 * 改了星期幾時，維持原本輪到的那一週。
 */
export function nextTurn(values: CaseFormValues, now: Date): string | null {
  if (!values.recurr_day_of_week) return null;
  const dates = nextSlotDates(values.recurr_day_of_week, now);
  const anchor = parseYmd(values.recurr_anchor_date ?? '');
  if (!anchor) return dates[0];
  const aligned = toYmd(weekdayDate(values.recurr_day_of_week, startOfWeek(anchor)));
  return dates.find((date) => isOnWeek(aligned, parseYmd(date) ?? now)) ?? dates[0];
}

/** 要存入的頻率與起算日。沒有選星期幾就沒有隔週可言 */
function repeatOf(
  values: CaseFormValues,
  now: Date
): Pick<Case, 'recurr_interval_weeks' | 'recurr_anchor_date'> {
  const next = values.recurr_interval_weeks === 2 ? nextTurn(values, now) : null;
  return { recurr_interval_weeks: next ? 2 : 1, recurr_anchor_date: next };
}

function snakeToCamel(name: string): string {
  return name.replace(/_([a-z])/g, (_, letter: string) => letter.toUpperCase());
}

/** add_case 指令的參數（欄位名稱轉成駝峰式） */
export function toAddArgs(values: CaseFormValues, now = new Date()): Record<string, unknown> {
  const repeat = repeatOf(values, now);
  const args: Record<string, unknown> = {
    clientId: values.client_id.trim(),
    name: values.name.trim(),
    isRecorded: values.is_recorded,
    isFlexibleTime: values.is_flexible_time,
    recurrDayOfWeek: values.recurr_day_of_week,
    recurrIntervalWeeks: repeat.recurr_interval_weeks,
    recurrAnchorDate: repeat.recurr_anchor_date
  };
  for (const [field, value] of Object.entries(cleaned(values))) {
    // 附件要等個案建立後才能存入
    args[snakeToCamel(field)] = FILE_SLOTS.includes(field) ? null : value;
  }
  return args;
}

/** update_case 指令要的整筆個案資料；表單沒有的欄位（例如請假次數）保留原值 */
export function toCase(values: CaseFormValues, original: Case, now = new Date()): Case {
  return {
    ...original,
    ...cleaned(values),
    client_id: values.client_id.trim(),
    name: values.name.trim(),
    recurr_day_of_week: values.recurr_day_of_week,
    ...repeatOf(values, now),
    is_flexible_time: values.is_flexible_time ? 1 : 0,
    is_recorded: values.is_recorded ? 1 : 0
  } as Case;
}

/** 「有沒有改過」的比對用這個字串 */
export function serialize(values: CaseFormValues): string {
  return JSON.stringify(values);
}

/** 不必開啟表單就能改的欄位：在個案頁或右鍵選單直接變更狀態 */
const STATUS_FIELDS = ['case_status', 'case_close_date'];

/**
 * 狀態在別處改過（opened 變成 latest）時，表單裡沒有動過的就跟著更新，
 * 儲存表單才不會改回去。使用者在表單裡改過其中一項時，兩項都保留表單的內容。
 */
export function followStatus(
  values: CaseFormValues,
  opened: Record<string, unknown>,
  latest: CaseFormValues
): CaseFormValues {
  if (STATUS_FIELDS.some((field) => values.text[field] !== opened[field])) return values;
  const text = { ...values.text };
  for (const field of STATUS_FIELDS) text[field] = latest.text[field];
  return { ...values, text };
}

/** 草稿的內容。連同開啟表單時的狀態一起存，帶回時才知道使用者有沒有在表單裡改過 */
export function serializeDraft(values: CaseFormValues, opened: CaseFormValues): string {
  const status = Object.fromEntries(STATUS_FIELDS.map((field) => [field, opened.text[field]]));
  return JSON.stringify({ ...values, opened: status });
}

/** 讀回草稿；格式不對時回傳 null */
export function parseDraft(saved: string, base: CaseFormValues): CaseFormValues | null {
  try {
    const data = JSON.parse(saved) as Partial<CaseFormValues> & {
      opened?: Record<string, unknown>;
    };
    if (!data || typeof data !== 'object' || typeof data.text !== 'object' || !data.text) {
      return null;
    }
    const text = { ...base.text };
    for (const field of Object.keys(text)) {
      const value = (data.text as Record<string, unknown>)[field];
      if (typeof value !== 'string') continue;
      // 檔案欄位只接受「已移除」：草稿存下之後，那份附件可能已在附件頁刪除或更換
      if (FILE_SLOTS.includes(field) && value !== '') continue;
      text[field] = value;
    }
    const values: CaseFormValues = {
      client_id: typeof data.client_id === 'string' ? data.client_id : base.client_id,
      name: typeof data.name === 'string' ? data.name : base.name,
      recurr_day_of_week:
        typeof data.recurr_day_of_week === 'number' ? data.recurr_day_of_week : null,
      // 2.0 較早的草稿沒有這兩項，沿用原本的值
      recurr_interval_weeks:
        typeof data.recurr_interval_weeks === 'number'
          ? data.recurr_interval_weeks === 2
            ? 2
            : 1
          : base.recurr_interval_weeks,
      recurr_anchor_date:
        data.recurr_anchor_date === undefined
          ? base.recurr_anchor_date
          : parseYmd(String(data.recurr_anchor_date))
            ? String(data.recurr_anchor_date)
            : null,
      is_flexible_time: Boolean(data.is_flexible_time),
      is_recorded: Boolean(data.is_recorded),
      text
    };
    // 較早的草稿沒有記下開啟時的狀態
    return data.opened ? followStatus(values, data.opened, base) : values;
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
 * 已結案、取消、轉介，以及晤談時間不固定的個案不算；兩位都是隔週而且錯開的也不算。
 */
export function slotConflicts(
  values: CaseFormValues,
  cases: Case[],
  sessionMinutes: number,
  selfId?: number,
  now = new Date()
): Case[] {
  const start = minutesOf(values.text.recurr_start_time ?? '');
  if (values.is_flexible_time || !values.recurr_day_of_week || start === null) return [];
  const turn = values.recurr_interval_weeks === 2 ? parseYmd(nextTurn(values, now) ?? '') : null;
  return cases.filter((other) => {
    if (other.id === selfId || other.is_flexible_time) return false;
    if (!OPEN_STATUSES.includes(other.case_status)) return false;
    if (other.recurr_day_of_week !== values.recurr_day_of_week) return false;
    if (turn && isFortnightly(other) && !isOnWeek(other.recurr_anchor_date ?? '', turn))
      return false;
    const otherStart = minutesOf(other.recurr_start_time ?? '');
    return otherStart !== null && Math.abs(otherStart - start) < sessionMinutes;
  });
}

/** 個案代號是否已被其他個案使用 */
export function clientIdTaken(clientId: string, cases: Case[], selfId?: number): boolean {
  const wanted = clientId.trim();
  return wanted !== '' && cases.some((other) => other.id !== selfId && other.client_id === wanted);
}
