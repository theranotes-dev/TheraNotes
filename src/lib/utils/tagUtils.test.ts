import { describe, expect, it } from 'vitest';
import { addTags, extractAllTags, formatHashTags, parseHashTags, rankTags } from './tagUtils.ts';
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

  it('重複的只留一個，全形的 ＃ 也算', () => {
    expect(parseHashTags('#睡眠 ＃家庭 #睡眠')).toEqual(['睡眠', '家庭']);
  });

  it('沒有標籤時回傳空陣列', () => {
    expect(parseHashTags('')).toEqual([]);
    expect(parseHashTags('沒有井字號')).toEqual([]);
  });
});

describe('輸入標籤', () => {
  it('遇到空白或標點為止，連字號與其他語言的文字算在內', () => {
    expect(parseHashTags('#CBT-I，#かぞく #焦慮。#')).toEqual(['CBT-I', 'かぞく', '焦慮']);
  });

  it('加在後面，已有的不重複，有沒有 # 都可以', () => {
    expect(addTags('', '睡眠')).toBe('#睡眠');
    expect(addTags('#睡眠 #OCD', '#家庭、ocd 睡眠　界線')).toBe('#睡眠 #OCD #家庭 #界線');
    expect(addTags('#睡眠', ' ，')).toBe('#睡眠');
  });

  it('用過的標籤依次數排序', () => {
    expect(rankTags(['#b #a', '#a', '', '#a #a #c #c'])).toEqual(['a', 'b', 'c']);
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
