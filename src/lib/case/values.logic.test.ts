import { afterEach, describe, expect, it } from 'vitest';
import en from '#lib/i18n/locales/en.json';
import zhTW from '#lib/i18n/locales/zh-TW.json';
import { setLocale } from '#lib/i18n/index.svelte.ts';
import optionValues from './optionValues.json';
import { optionsOf, valueText } from './values.ts';

afterEach(() => setLocale('zh-TW'));

describe('選項的值', () => {
  it('每個值都有中英文，中文與資料庫存的值相同', () => {
    for (const values of Object.values(optionValues)) {
      for (const [stored, key] of Object.entries(values)) {
        expect((zhTW as Record<string, string>)[key], key).toBe(stored);
        expect((en as Record<string, string>)[key], key).toMatch(/^[\x20-\x7e]+$/);
      }
    }
  });

  it('依語言顯示，存的值不變', () => {
    expect(valueText('case_status', '晤談中')).toBe('晤談中');
    setLocale('en');
    expect(valueText('case_status', '晤談中')).toBe('Active');
    expect(optionsOf('risk_level')).toEqual(['無', '低', '中', '高']);
  });

  it('選項以外的內容原樣顯示', () => {
    setLocale('en');
    expect(valueText('case_status', '暫停')).toBe('暫停');
    // 自由填寫的欄位即使內容剛好相同也不翻譯
    expect(valueText('case_source', '轉介')).toBe('轉介');
    expect(optionsOf('case_source')).toEqual([]);
  });
});
