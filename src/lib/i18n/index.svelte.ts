// 介面文字與語言切換。
//
// 字串放在 locales/ 底下，一個語言一個 JSON 檔，鍵名用「畫面.元素」的平面寫法。
// 繁體中文（zh-TW.json）是基準：所有鍵都要先在這裡出現，其他語言缺少的鍵會顯示繁體中文。
// 寫法與規範見 docs/I18N.md。

import zhTW from './locales/zh-TW.json';
import en from './locales/en.json';

export type Locale = 'zh-TW' | 'en';

/** 預設語言，也是其他語言缺字時的備援 */
export const BASE_LOCALE: Locale = 'zh-TW';

/** 可選的語言，依顯示順序 */
export const LOCALES: readonly Locale[] = ['zh-TW', 'en'];

/** 各語言用自己的文字顯示名稱，切換選單用 */
export const LOCALE_NAMES: Record<Locale, string> = {
  'zh-TW': '繁體中文',
  en: 'English'
};

const STORAGE_KEY = 'theranotes.locale';

type BaseMessages = typeof zhTW;

/** 所有字串的鍵，以繁體中文檔為準 */
export type MessageKey = keyof BaseMessages;

/** 有單複數變化的字串：在繁體中文檔裡以 `.other` 結尾 */
export type PluralKey = MessageKey extends infer K
  ? K extends `${infer Base}.other`
    ? Base
    : never
  : never;

export type MessageParams = Record<string, string | number>;

const catalogs: Record<Locale, Record<string, string>> = {
  'zh-TW': zhTW,
  en
};

const state = $state<{ locale: Locale }>({ locale: readStoredLocale() });

function isLocale(value: unknown): value is Locale {
  return typeof value === 'string' && (LOCALES as readonly string[]).includes(value);
}

function readStoredLocale(): Locale {
  try {
    const stored = globalThis.localStorage?.getItem(STORAGE_KEY);
    return isLocale(stored) ? stored : BASE_LOCALE;
  } catch {
    return BASE_LOCALE;
  }
}

function applyDocumentLanguage(locale: Locale) {
  if (typeof document !== 'undefined') {
    document.documentElement.lang = locale;
  }
}

applyDocumentLanguage(state.locale);

/** 目前的語言。在元件裡讀取時會跟著切換更新。 */
export function getLocale(): Locale {
  return state.locale;
}

/**
 * 切換語言並記住選擇。畫面上用 `t()` 取得的文字會立即更新，不需重新載入。
 * 不支援的語言會被忽略並回傳 false。
 */
export function setLocale(locale: string): boolean {
  if (!isLocale(locale)) return false;
  state.locale = locale;
  applyDocumentLanguage(locale);
  try {
    globalThis.localStorage?.setItem(STORAGE_KEY, locale);
  } catch {
    // 無法寫入時只影響下次啟動的語言，不影響目前畫面
  }
  return true;
}

function lookup(key: string): string | undefined {
  return catalogs[state.locale][key] ?? catalogs[BASE_LOCALE][key];
}

function interpolate(message: string, params?: MessageParams): string {
  if (!params) return message;
  return message.replace(/\{(\w+)\}/g, (whole, name: string) =>
    name in params ? String(params[name]) : whole
  );
}

/**
 * 取得目前語言的文字。`{name}` 會換成 params 裡同名的值。
 *
 * ```svelte
 * <h3>{t('upgradeDialog.title')}</h3>
 * ```
 */
export function t(key: MessageKey, params?: MessageParams): string {
  const message = lookup(key);
  if (message === undefined) {
    // 型別檢查會擋下不存在的鍵；這裡只防執行時拼出來的鍵
    return key;
  }
  return interpolate(message, params);
}

/**
 * 依數量選單複數的文字。字串檔裡寫 `鍵.one`、`鍵.other` 等（依 Intl.PluralRules 的分類），
 * 找不到對應分類時用 `.other`。`{count}` 會換成數量，數字依目前語言格式化。
 *
 * ```svelte
 * {plural('backupSettings.usage.summary', count, { size })}
 * ```
 */
export function plural(key: PluralKey, count: number, params?: MessageParams): string {
  const category = new Intl.PluralRules(state.locale).select(count);
  const message = lookup(`${key}.${category}`) ?? lookup(`${key}.other`) ?? key;
  return interpolate(message, {
    count: new Intl.NumberFormat(state.locale).format(count),
    ...params
  });
}
