import type { Case } from '#lib/types.ts';

/**
 * 從字串中解析 hash-tag 格式的標籤
 * @param tagString - 標籤字串，例如："#大學生 #高風險 #自殺風險"
 * @returns 標籤陣列，例如：["大學生", "高風險", "自殺風險"]
 */
export function parseHashTags(tagString: string): string[] {
  if (!tagString) return [];

  // 提取所有 #tag 格式的標籤（支援中文、英文、數字、底線）
  const matches = tagString.match(/#[\u4e00-\u9fa5a-zA-Z0-9_]+/g);
  return matches ? matches.map((tag) => tag.substring(1)) : []; // 移除 # 符號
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
