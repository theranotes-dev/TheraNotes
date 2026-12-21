import { describe, expect, it } from 'vitest';
import { extractAllTags, formatHashTags, parseHashTags } from './tagUtils.ts';
import type { Case } from '#lib/types.ts';

// 純函式的測試範例：不需要畫面，直接呼叫函式比對結果。
describe('parseHashTags', () => {
  it('取出所有 # 開頭的標籤', () => {
    expect(parseHashTags('#大學生 #高風險 #follow_up2')).toEqual([
      '大學生',
      '高風險',
      'follow_up2'
    ]);
  });

  it('沒有標籤時回傳空陣列', () => {
    expect(parseHashTags('')).toEqual([]);
    expect(parseHashTags('沒有井字號')).toEqual([]);
  });
});

describe('formatHashTags', () => {
  it('轉回以空白分隔的字串', () => {
    expect(formatHashTags(['大學生', '高風險'])).toBe('#大學生 #高風險');
  });
});

describe('extractAllTags', () => {
  it('合併所有個案的標籤，去除重複並排序', () => {
    const cases = [
      { case_tags: '#b #a' },
      { case_tags: '#a #c' },
      { case_tags: null }
    ] as unknown as Case[];
    expect(extractAllTags(cases)).toEqual(['a', 'b', 'c']);
  });
});
