import type { Case } from '#lib/types.ts';

/**
 * 從字串中解析 hash-tag 格式的標籤
 * @param tagString - 標籤字串，例如："#大學生 #高風險 #自殺風險"。全形的 ＃ 也算
 * @returns 標籤陣列，重複的只留一個，例如：["大學生", "高風險", "自殺風險"]
 */
export function parseHashTags(tagString: string): string[] {
  if (!tagString) return [];

  // 標籤可以是任何語言的文字、數字、底線與連字號，遇到空白或標點為止
  const matches = tagString.match(/[#＃][\p{L}\p{M}\p{N}_-]+/gu) ?? [];
  return [...new Set(matches.map((tag) => tag.substring(1)))]; // 移除 # 符號
}

/** 在「#睡眠 #家庭」後面加上輸入的文字；空白與標點是分隔，已有的（不分大小寫）不重複加 */
export function addTags(value: string, typed: string): string {
  const tags = parseHashTags(value);
  for (const tag of typed.match(/[\p{L}\p{M}\p{N}_-]+/gu) ?? []) {
    if (!tags.some((own) => own.toLowerCase() === tag.toLowerCase())) tags.push(tag);
  }
  return formatHashTags(tags);
}

/** 用過的標籤，依使用次數排序（次數相同依名稱）。values 是各筆紀錄或個案的標籤字串 */
export function rankTags(values: string[]): string[] {
  const counts = new Map<string, number>();
  for (const value of values) {
    for (const tag of new Set(parseHashTags(value))) counts.set(tag, (counts.get(tag) ?? 0) + 1);
  }
  return [...counts]
    .sort(([a, x], [b, y]) => y - x || a.localeCompare(b, 'zh-Hant'))
    .map(([tag]) => tag);
}

/**
 * 將標籤陣列格式化為 hash-tag 字串
 * @param tags - 標籤陣列，例如：["大學生", "高風險"]
 * @returns hash-tag 字串，例如："#大學生 #高風險"
 */
export function formatHashTags(tags: string[]): string {
  return tags.map((tag) => `#${tag}`).join(' ');
}

/**
 * 從所有個案中提取唯一標籤
 * @param cases - 個案陣列
 * @returns 排序後的唯一標籤陣列
 */
export function extractAllTags(cases: Case[]): string[] {
  const allTags = new Set<string>();

  cases.forEach((caseItem) => {
    if (caseItem.case_tags) {
      const tags = parseHashTags(caseItem.case_tags);
      tags.forEach((tag) => allTags.add(tag));
    }
  });

  return Array.from(allTags).sort();
}

/**
 * 從所有個案中提取標籤及其使用次數
 * @param cases - 個案陣列
 * @returns 標籤及計數的陣列，按使用次數降序排序
 */
export function extractTagsWithCount(cases: Case[]): Array<{ tag: string; count: number }> {
  const tagMap = new Map<string, number>();

  cases.forEach((caseItem) => {
    if (caseItem.case_tags) {
      const tags = parseHashTags(caseItem.case_tags);
      tags.forEach((tag) => {
        tagMap.set(tag, (tagMap.get(tag) || 0) + 1);
      });
    }
  });

  // 轉換為陣列並按數量排序（降序）
  return Array.from(tagMap.entries())
    .map(([tag, count]) => ({ tag, count }))
    .sort((a, b) => b.count - a.count);
}

/**
 * 檢查個案是否包含特定標籤
 * @param caseItem - 個案物件
 * @param searchTag - 要搜尋的標籤（不含 # 符號）
 * @returns 是否包含該標籤
 */
export function caseHasTag(caseItem: Case, searchTag: string): boolean {
  if (!caseItem.case_tags) return false;

  const tags = parseHashTags(caseItem.case_tags);
  return tags.some((tag) => tag.toLowerCase() === searchTag.toLowerCase());
}
