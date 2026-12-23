// 個案清單（畫布 A1 中間那一欄）的篩選、搜尋、排序與「下次晤談」的寫法。
// 只做計算，不讀資料、不碰畫面，方便測試。

import { addDays, startOfWeek, toYmd, type Occurrence } from '#lib/today/schedule.ts';
import { tagsOf } from '#lib/case/caseView.ts';
import type { Case } from '#lib/types.ts';

/** 狀態篩選的順序（與畫布相同） */
export const STATUS_ORDER = ['晤談中', '即將開案', '結案', '取消', '轉介'] as const;

/** 一開始選取的狀態 */
export const DEFAULT_STATUSES: readonly string[] = ['晤談中'];

export type SortBy = 'nextSession' | 'name' | 'createdAt';
export const SORT_OPTIONS: SortBy[] = ['nextSession', 'name', 'createdAt'];

export function isSortBy(value: unknown): value is SortBy {
  return (SORT_OPTIONS as unknown[]).includes(value);
}

/** 各狀態有幾位。固定列出五種狀態；資料裡有其他狀態（舊資料）時排在後面 */
export function statusCounts(cases: Case[]): { status: string; count: number }[] {
  const counts = new Map<string, number>(STATUS_ORDER.map((status) => [status, 0]));
  for (const item of cases) {
    const status = item.case_status?.trim();
    if (!status) continue;
    counts.set(status, (counts.get(status) ?? 0) + 1);
  }
  return [...counts].map(([status, count]) => ({ status, count }));
}

/** 中文輸入法打出來的 # 可能是全形，開頭的幾個都換成半形 */
function halfWidthHash(text: string): string {
  return text.replace(/^[#＃]+/, (marks) => '#'.repeat(marks.length));
}

/** 個案的標籤（不含 #、小寫） */
function tagList(item: Case): string[] {
  return tagsOf(item).map((tag) => tag.replace(/^#+/, '').toLowerCase());
}

/**
 * 搜尋：姓名、個案代號、身分證號或標籤含有關鍵字。
 * 以 # 開頭時只找標籤。關鍵字是空的就全部符合。
 */
export function matchesQuery(item: Case, query: string): boolean {
  const term = halfWidthHash(query.trim().toLowerCase());
  if (!term) return true;
  if (term.startsWith('#')) {
    const tag = term.replace(/^#+/, '');
    if (!tag) return true;
    return tagList(item).some((own) => own.includes(tag));
  }
  return (
    item.name.toLowerCase().includes(term) ||
    item.client_id.toLowerCase().includes(term) ||
    (item.identifier_no ?? '').toLowerCase().includes(term) ||
    tagList(item).some((own) => own.includes(term))
  );
}

/**
 * 清單要列出哪些個案。
 * 有搜尋關鍵字時找全部個案（結案的也找得到），沒有時依選取的狀態篩選；一個狀態都沒選就全部列出。
 */
export function filterClients(cases: Case[], query: string, statuses: readonly string[]): Case[] {
  if (query.trim()) return cases.filter((item) => matchesQuery(item, query));
  if (statuses.length === 0) return cases;
  return cases.filter((item) => statuses.includes(item.case_status));
}

function stampOf(occurrence: Occurrence | null | undefined): string | null {
  return occurrence ? `${occurrence.date}T${occurrence.time}` : null;
}

/**
 * 排序。依下次晤談：有排定時間的依時間先後，其餘（時間不固定、沒有時段、已結案）排在後面並依姓名。
 */
export function sortClients(
  cases: Case[],
  sortBy: SortBy,
  next: Map<number, Occurrence | null>
): Case[] {
  const byName = (a: Case, b: Case) => a.name.localeCompare(b.name, 'zh-Hant') || a.id - b.id;
  const sorted = [...cases];
  if (sortBy === 'name') return sorted.sort(byName);
  if (sortBy === 'createdAt') {
    return sorted.sort(
      (a, b) => (b.created_at ?? '').localeCompare(a.created_at ?? '') || byName(a, b)
    );
  }
  return sorted.sort((a, b) => {
    const first = stampOf(next.get(a.id));
    const second = stampOf(next.get(b.id));
    if (first && second) return first.localeCompare(second) || byName(a, b);
    if (first) return -1;
    if (second) return 1;
    return byName(a, b);
  });
}

/**
 * 下次晤談離今天多遠，畫面依此決定寫法：
 * today「今天 11:00」、thisWeek「週四 19:00」、nextWeek「下週二 13:00」、later 寫日期。
 */
export type NextWhen = {
  kind: 'today' | 'thisWeek' | 'nextWeek' | 'later';
  date: string;
  time: string;
};

export function nextWhen(occurrence: Occurrence | null | undefined, now: Date): NextWhen | null {
  if (!occurrence) return null;
  const { date, time } = occurrence;
  const first = startOfWeek(now);
  let kind: NextWhen['kind'] = 'later';
  if (date === toYmd(now)) kind = 'today';
  else if (date <= toYmd(addDays(first, 6))) kind = 'thisWeek';
  else if (date <= toYmd(addDays(first, 13))) kind = 'nextWeek';
  return { kind, date, time };
}

/** 常用標籤最多列出幾個 */
export const FREQUENT_TAG_LIMIT = 8;

/**
 * 常用標籤：所有個案的標籤依使用次數排序（次數相同依名稱）。
 * 搜尋框已輸入 # 開頭的文字時，只列出含有那段文字的標籤，並排除已完全符合的那一個。
 */
export function frequentTags(
  cases: Case[],
  query: string,
  limit: number = FREQUENT_TAG_LIMIT
): string[] {
  const term = halfWidthHash(query.trim());
  if (term && !term.startsWith('#')) return [];
  const typed = term.replace(/^#+/, '').toLowerCase();
  const counts = new Map<string, number>();
  for (const item of cases) {
    for (const tag of new Set(tagsOf(item))) counts.set(tag, (counts.get(tag) ?? 0) + 1);
  }
  return [...counts]
    .filter(([tag]) => !typed || (tag.toLowerCase().includes(typed) && tag.toLowerCase() !== typed))
    .sort(([a, x], [b, y]) => y - x || a.localeCompare(b, 'zh-Hant'))
    .slice(0, limit)
    .map(([tag]) => tag);
}
