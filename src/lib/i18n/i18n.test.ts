import { afterEach, describe, expect, it } from 'vitest';
import { BASE_LOCALE, LOCALES, getLocale, plural, setLocale, t } from './index.svelte.ts';
import zhTW from './locales/zh-TW.json';
import en from './locales/en.json';

const catalogs: Record<string, Record<string, string>> = { 'zh-TW': zhTW, en };

afterEach(() => {
  setLocale(BASE_LOCALE);
  localStorage.clear();
});

describe('語言切換', () => {
  it('預設為繁體中文', () => {
    expect(getLocale()).toBe('zh-TW');
    expect(t('upgradeDialog.confirm')).toBe('升級並登入');
  });

  it('切換後文字、html lang 與記住的選擇都跟著改', () => {
    expect(setLocale('en')).toBe(true);
    expect(getLocale()).toBe('en');
    expect(t('upgradeDialog.confirm')).toBe('Upgrade and sign in');
    expect(document.documentElement.lang).toBe('en');
    expect(localStorage.getItem('theranotes.locale')).toBe('en');
  });

  it('不支援的語言不會切換', () => {
    expect(setLocale('fr')).toBe(false);
    expect(getLocale()).toBe('zh-TW');
  });
});

describe('文字代入', () => {
  it('依語言選單複數，數字加千分位', () => {
    expect(plural('backupSettings.usage.summary', 3, { size: '1.5 MB' })).toBe(
      '目前 3 份，共 1.5 MB'
    );
    setLocale('en');
    expect(plural('backupSettings.usage.summary', 1, { size: '1.5 MB' })).toBe(
      '1 backup, 1.5 MB in total'
    );
    expect(plural('backupSettings.usage.summary', 1200, { size: '2 GB' })).toBe(
      '1,200 backups, 2 GB in total'
    );
  });

  it('沒有提供的參數保留原樣', () => {
    expect(t('format.bytes.kb')).toBe('{value} KB');
  });
});

// 字串檔的一致性：新增或翻譯字串時，這幾項會擋下常見的遺漏
describe('字串檔', () => {
  const base = catalogs[BASE_LOCALE];
  const placeholders = (message: string) =>
    [...message.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
  const pluralBase = (key: string) => key.replace(/\.(zero|one|two|few|many|other)$/, '');

  it('每個語言都有字串檔', () => {
    for (const locale of LOCALES) {
      expect(catalogs[locale], locale).toBeDefined();
    }
  });

  it('其他語言只能有基準語言裡的鍵（單複數變化除外）', () => {
    for (const locale of LOCALES) {
      for (const key of Object.keys(catalogs[locale])) {
        const known = key in base || `${pluralBase(key)}.other` in base;
        expect(known, `${locale}: ${key}`).toBe(true);
      }
    }
  });

  it('翻譯使用的參數與基準語言相同', () => {
    for (const locale of LOCALES) {
      for (const [key, message] of Object.entries(catalogs[locale])) {
        const baseMessage = base[key] ?? base[`${pluralBase(key)}.other`];
        expect(placeholders(message), `${locale}: ${key}`).toEqual(placeholders(baseMessage));
      }
    }
  });

  it('沒有空字串', () => {
    for (const locale of LOCALES) {
      for (const [key, message] of Object.entries(catalogs[locale])) {
        expect(message.trim(), `${locale}: ${key}`).not.toBe('');
      }
    }
  });
});
