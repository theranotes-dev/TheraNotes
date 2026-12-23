// 個案頁（畫布 A1、A10、A11）怎麼整理要顯示的資料：分頁、區塊、遮罩與幾行摘要文字。
// 這裡只有純函式，畫面在 CasePage.svelte 等元件。
import { formatWeekday, formatYmd, formatList } from '#lib/i18n/format.ts';
import { t, type MessageKey } from '#lib/i18n/index.svelte.ts';
import { addDays, isFortnightly, mondayOf } from '#lib/today/schedule.ts';
import type { Case, Session } from '#lib/types.ts';
import { parseHashTags } from '#lib/utils/tagUtils.ts';
import { valueText } from './values.ts';

export type CaseTab = 'records' | 'basic' | 'clinical' | 'files';
export const CASE_TABS: CaseTab[] = ['records', 'basic', 'clinical', 'files'];

/** 個案資料的欄位名稱（Case 的鍵），加上兩個由多個欄位合成的顯示項目 */
export type FieldName = keyof Case | 'schedule';

/** 一個區塊：標題用的字串鍵與裡面的欄位，sub 是區塊內的小節（例如晤談資訊裡的緊急聯絡人） */
export type Panel = {
  id: string;
  fields: FieldName[];
  /** 長文字：不排成「名稱、內容」兩欄，直接整段顯示 */
  prose?: boolean;
  sub?: { id: string; fields: FieldName[] };
};

/** 一個區塊的所有欄位，包括小節 */
export function fieldsOf(panel: Panel): FieldName[] {
  return [...panel.fields, ...(panel.sub?.fields ?? [])];
}

/** 基本資料分頁的區塊，兩個一列（畫布 A10） */
export const BASIC_PANELS: Panel[] = [
  { id: 'basic', fields: ['gender', 'birth_date', 'identifier_no', 'department'] },
  { id: 'contact', fields: ['phone', 'email', 'address'] },
  {
    id: 'management',
    fields: [
      'case_status',
      'case_source',
      'case_open_date',
      'case_close_date',
      'case_close_reason',
      'case_manager',
      'leave_count'
    ]
  },
  {
    id: 'sessions',
    fields: ['schedule', 'counseling_location', 'is_recorded'],
    sub: {
      id: 'emergency',
      fields: ['emergency_contact_name', 'emergency_contact_relation', 'emergency_contact_phone']
    }
  },
  { id: 'background', fields: ['occupation', 'education_level'] },
  { id: 'other', fields: ['case_tags', 'remarks', 'service_plan'] }
];

/** 臨床資訊分頁：左邊較寬的一欄與右邊一欄（畫布 A11） */
export const CLINICAL_MAIN: Panel[] = [
  { id: 'conceptualization', fields: ['case_conceptualization'], prose: true },
  { id: 'history', fields: ['medical_history'], prose: true },
  { id: 'family', fields: ['family_situation', 'family_genogram'] }
];
export const CLINICAL_SIDE: Panel[] = [
  { id: 'diagnosis', fields: ['psychiatric_diagnosis', 'medication'] },
  { id: 'risk', fields: ['risk_level', 'report_status'] },
  {
    id: 'related',
    fields: ['related_person_name', 'related_person_role', 'professional_contact']
  }
];

/** 個案摘要（紀錄分頁右邊）列出的項目 */
const SUMMARY_FIELDS: FieldName[] = [
  'schedule',
  'counseling_location',
  'risk_level',
  'report_status',
  'case_open_date',
  'case_close_date',
  'leave_count'
];

/** 預設遮住、按「顯示」才看得到的欄位 */
const MASKED = new Set<FieldName>([
  'identifier_no',
  'phone',
  'email',
  'address',
  'emergency_contact_phone',
  'professional_contact'
]);

export function isMasked(field: FieldName): boolean {
  return MASKED.has(field);
}

const DOT = '●';

/** 留下前 head 個與後 tail 個字，中間換成圓點；連字號與空白保留，方便辨認格式 */
function maskMiddle(value: string, head: number, tail: number): string {
  const chars = Array.from(value);
  if (chars.length <= head + tail) return DOT.repeat(Math.max(chars.length, 2));
  return chars
    .map((char, index) =>
      index < head || index >= chars.length - tail || /[-\s]/.test(char) ? char : DOT
    )
    .join('');
}

/** 把敏感欄位的內容遮住一部分 */
export function maskValue(field: FieldName, value: string): string {
  const text = value.trim();
  if (!text) return '';
  switch (field) {
    case 'identifier_no':
      return maskMiddle(text, 2, 2);
    case 'email': {
      const at = text.lastIndexOf('@');
      if (at <= 0) return maskMiddle(text, 2, 0);
      return `${Array.from(text.slice(0, at)).slice(0, 2).join('')}${DOT}${DOT}${text.slice(at)}`;
    }
    case 'address':
      return `${Array.from(text).slice(0, 6).join('')}${DOT}${DOT}${DOT}`;
    case 'professional_contact':
      return maskMiddle(text, 3, 2);
    default:
      // 電話
      return maskMiddle(text, 4, 1);
  }
}

/** 欄位設定（設定頁的表單欄位）裡，合成項目對應到哪個開關 */
function visibilityKey(field: FieldName): string {
  return field === 'schedule' ? 'recurr_day_of_week' : field;
}

/** 這個欄位在設定裡是否開啟；設定讀不到時一律顯示 */
export function isVisible(field: FieldName, visibility: Record<string, boolean> | null): boolean {
  if (!visibility) return true;
  return visibility[visibilityKey(field)] !== false;
}

/**
 * 個案頁要不要顯示這個欄位。結案日期預設在設定中關閉，但改成結案時會自動填入，
 * 所以有日期就一定顯示，否則看不到填了什麼。
 */
export function isShown(
  item: Case,
  field: FieldName,
  visibility: Record<string, boolean> | null
): boolean {
  return isVisible(field, visibility) || (field === 'case_close_date' && hasValue(item, field));
}

/** 個案摘要列出的欄位。結案日期在結案後，或已有日期時才列出 */
export function summaryFields(item: Case, visibility: Record<string, boolean> | null): FieldName[] {
  return SUMMARY_FIELDS.filter((field) =>
    field === 'case_close_date'
      ? hasValue(item, field) || item.case_status === '結案'
      : isVisible(field, visibility)
  );
}

/** 摘要收成一列時的文字（畫布 A161）：「每週六 14:00、諮商室 B、危機程度 中」，沒填的不寫 */
export function summaryLine(item: Case, visibility: Record<string, boolean> | null): string {
  const parts: string[] = [];
  for (const field of ['schedule', 'counseling_location', 'risk_level'] as const) {
    if (!isVisible(field, visibility) || !hasValue(item, field)) continue;
    const text = fieldText(item, field);
    parts.push(field === 'risk_level' ? `${fieldLabel(field)} ${text}` : text);
  }
  return formatList(parts);
}

/** 固定時段的星期幾（1 是週一），例如「週六」 */
export function weekdayName(dayOfWeek: number): string {
  return formatWeekday(addDays(mondayOf(new Date(2026, 0, 5)), dayOfWeek - 1));
}

export type ScheduleInfo =
  | { kind: 'fixed'; weekday: string; time: string; fortnightly: boolean }
  | { kind: 'flexible' }
  | null;

/** 個案的晤談時段：固定（每週或隔週的週幾幾點）、不固定，或還沒設定 */
export function scheduleOf(item: Case): ScheduleInfo {
  if (item.is_flexible_time) return { kind: 'flexible' };
  if (item.recurr_day_of_week && item.recurr_start_time) {
    return {
      kind: 'fixed',
      weekday: weekdayName(item.recurr_day_of_week),
      time: item.recurr_start_time.slice(0, 5),
      fortnightly: isFortnightly(item)
    };
  }
  return null;
}

/** 由生日算足歲；日期不合理時回傳 null */
export function ageOf(birthDate: string | null | undefined, now: Date): number | null {
  const match = /^(\d{4})-(\d{2})-(\d{2})/.exec(birthDate ?? '');
  if (!match) return null;
  const [year, month, day] = [Number(match[1]), Number(match[2]), Number(match[3])];
  let age = now.getFullYear() - year;
  if (now.getMonth() + 1 < month || (now.getMonth() + 1 === month && now.getDate() < day)) {
    age -= 1;
  }
  return age >= 0 && age < 150 ? age : null;
}

/** 欄位有沒有填 */
export function hasValue(item: Case, field: FieldName): boolean {
  if (field === 'schedule') return scheduleOf(item) !== null;
  if (field === 'is_recorded') return true;
  if (field === 'leave_count') return (item.leave_count ?? 0) > 0;
  const value = item[field];
  return value !== null && value !== undefined && String(value).trim() !== '';
}

/** 個案標籤（#標籤 的寫法，與個案清單的搜尋相同） */
export function tagsOf(item: Case): string[] {
  return parseHashTags(item.case_tags ?? '');
}

/** 附件欄位存的是「資料夾/檔名」或資料庫參照，顯示時只取檔名 */
export function fileName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

/** 紀錄由新到舊：先比日期，再比時間，最後比編號 */
export function newestFirst(sessions: Session[]): Session[] {
  return [...sessions].sort(
    (a, b) =>
      b.session_date.localeCompare(a.session_date) ||
      (b.session_time ?? '').localeCompare(a.session_time ?? '') ||
      b.id - a.id
  );
}

/** 「2026-12-12 14:00」（日期依設定頁的日期格式）；沒有時間時只有日期 */
export function sessionStamp(session: Pick<Session, 'session_date' | 'session_time'>): string {
  const date = formatYmd(session.session_date);
  const time = session.session_time ? session.session_time.slice(0, 5) : '';
  return time ? `${date} ${time}` : date;
}

/** 欄位名稱 */
export function fieldLabel(field: FieldName): string {
  return t(`caseField.${field}` as MessageKey);
}

/** 區塊標題 */
export function panelTitle(id: string): string {
  return t(`casePanel.${id}` as MessageKey);
}

/** 固定時段的文字：「每週六 14:00」「隔週六 14:00」或「時間不固定」；還沒設定時是空字串 */
export function scheduleText(item: Case): string {
  const schedule = scheduleOf(item);
  if (!schedule) return '';
  if (schedule.kind === 'flexible') return t('case.line.flexible');
  return t(schedule.fortnightly ? 'case.line.fortnightly' : 'case.line.fixed', {
    weekday: schedule.weekday,
    time: schedule.time
  });
}

/** 欄位要顯示的文字（未遮罩）；沒填時是空字串 */
export function fieldText(item: Case, field: FieldName, now: Date = new Date()): string {
  if (!hasValue(item, field)) return '';
  switch (field) {
    case 'schedule':
      return scheduleText(item);
    case 'is_recorded':
      return item.is_recorded === 1 ? t('case.value.yes') : t('case.value.no');
    case 'leave_count':
      return t('case.value.times', { count: item.leave_count ?? 0 });
    case 'birth_date': {
      const date = formatYmd(item.birth_date);
      const age = ageOf(item.birth_date, now);
      return age === null ? date : t('case.value.age', { date, age });
    }
    case 'case_open_date':
    case 'case_close_date':
      return formatYmd(String(item[field]).trim());
    default:
      return valueText(field, String(item[field]).trim());
  }
}
