// Ctrl F 搜尋：開關，以及挑選個案與標出關鍵字的計算。畫面在 SearchDialog。
// 紀錄內容由後端的 search_records 搜尋（src-tauri/src/search.rs）。
import { matchesQuery } from '#lib/case/clientList.ts';
import type { Case } from '#lib/types.ts';

/** 一筆符合的紀錄，欄位與後端的 search::Hit 相同 */
export type RecordHit = {
  id: number;
  caseId: number;
  caseName: string;
  date: string;
  time: string | null;
  title: string;
  /** 在哪個部分找到；private 是心理師札記。日期或時間符合時，name 是另外輸入了個案的姓名或代號，when 是沒有其他文字 */
  part: 'title' | 'notes' | 'tags' | 'private' | 'name' | 'when';
  /** name 與 when 時是空的 */
  snippet: { before: string; hit: string; after: string };
  /** 是不是因為日期、時間符合而找到 */
  byDate: boolean;
  byTime: boolean;
};
export type RecordResults = { total: number; hits: RecordHit[] };

export const search = $state({ open: false, query: '' });

/** 開啟搜尋視窗。query 是一開始就填入的文字 */
export function openSearch(query = '') {
  search.query = query;
  search.open = true;
}

/** 符合的個案：晤談中的在前，其餘依姓名 */
export function findClients(cases: Case[], query: string): Case[] {
  if (!query.replace(/^[\s#]+/, '').trim()) return [];
  const rank = (item: Case) => (item.case_status === '晤談中' ? 0 : 1);
  return cases
    .filter((item) => matchesQuery(item, query))
    .sort((a, b) => rank(a) - rank(b) || a.name.localeCompare(b.name, 'zh-Hant') || a.id - b.id);
}

/** 把文字切成一段一段，標出符合關鍵字的部分（不分大小寫；關鍵字開頭的 # 不算） */
export function highlight(text: string, query: string): { text: string; hit: boolean }[] {
  const needle = query.trim().replace(/^#+/, '').toLowerCase();
  const lower = text.toLowerCase();
  // 少數文字轉小寫後長度會變，位置對不回原文，就不標示
  if (!needle || lower.length !== text.length) return [{ text, hit: false }];
  const parts: { text: string; hit: boolean }[] = [];
  let from = 0;
  for (let at = lower.indexOf(needle); at !== -1; at = lower.indexOf(needle, from)) {
    if (at > from) parts.push({ text: text.slice(from, at), hit: false });
    from = at + needle.length;
    parts.push({ text: text.slice(at, from), hit: true });
  }
  if (from < text.length) parts.push({ text: text.slice(from), hit: false });
  return parts;
}
