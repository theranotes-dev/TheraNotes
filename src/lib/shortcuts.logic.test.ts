import { afterEach, describe, expect, it, vi } from 'vitest';

import en from './i18n/locales/en.json';
import {
  holdsZoomKey,
  matchCalendarShortcut,
  matchShortcut,
  SHORTCUT_GROUPS,
  shortcutKeys,
  shortcutText
} from './shortcuts.ts';

const press = (key: string, options: KeyboardEventInit = {}) =>
  matchShortcut(new KeyboardEvent('keydown', { key, ...options }));
const onMac = () => vi.spyOn(navigator, 'platform', 'get').mockReturnValue('MacIntel');

afterEach(() => vi.restoreAllMocks());

describe('Windows 與 Linux', () => {
  it('對應畫布上的每一個按鍵', () => {
    expect(press('f', { ctrlKey: true })).toBe('search');
    expect(press('1', { altKey: true })).toBe('today');
    expect(press('2', { altKey: true })).toBe('cases');
    expect(press('3', { altKey: true })).toBe('calendar');
    expect(press('f', { altKey: true })).toBe('findClient');
    expect(press('n', { altKey: true })).toBe('newCase');
    expect(press('r', { altKey: true })).toBe('newRecord');
    expect(press('s', { ctrlKey: true })).toBe('save');
    expect(press('F1')).toBe('help');
    expect(press('/', { ctrlKey: true })).toBe('help');
  });

  it('開著 Caps Lock 時字母是大寫，仍然有效', () => {
    expect(press('S', { ctrlKey: true })).toBe('save');
  });

  it('輸入法接走按鍵，或鍵盤配置打不出該字時，看按鍵的位置', () => {
    expect(press('Process', { altKey: true, code: 'KeyN' })).toBe('newCase');
    expect(press('&', { altKey: true, code: 'Digit1' })).toBe('today');
    // Dvorak：按下的字母是 b，不可因位置是 N 而當成新增個案
    expect(press('b', { altKey: true, code: 'KeyN' })).toBeNull();
  });

  it('不攔打字、貼上、AltGr 與數字鍵盤的字碼輸入', () => {
    expect(press('n')).toBeNull();
    expect(press('v', { ctrlKey: true })).toBeNull();
    expect(press('ń', { ctrlKey: true, altKey: true, code: 'KeyN' })).toBeNull();
    expect(press('1', { altKey: true, code: 'Numpad1' })).toBeNull();
    expect(press('Alt', { altKey: true })).toBeNull();
  });

  it('自動填入送出的事件沒有 key，不會出錯', () => {
    expect(matchShortcut(new Event('keydown') as KeyboardEvent)).toBeNull();
  });

  it('按住 Ctrl 捲動滾輪才縮放', () => {
    expect(holdsZoomKey(new WheelEvent('wheel', { ctrlKey: true }))).toBe(true);
    expect(holdsZoomKey(new WheelEvent('wheel', { metaKey: true }))).toBe(false);
    expect(holdsZoomKey(new WheelEvent('wheel'))).toBe(false);
  });
});

describe('macOS', () => {
  it('改用 Command，標示的按鍵也跟著改', () => {
    onMac();
    expect(press('f', { metaKey: true })).toBe('search');
    expect(press('F', { metaKey: true, shiftKey: true })).toBe('findClient');
    expect(press('1', { metaKey: true })).toBe('today');
    expect(press('n', { metaKey: true })).toBe('newCase');
    expect(press('r', { metaKey: true })).toBe('newRecord');
    expect(press('/', { metaKey: true })).toBe('help');
    expect(press('F1')).toBe('help');
    // 1.x 的 Mac 使用者習慣的按鍵
    expect(press('s', { ctrlKey: true })).toBe('save');
    // 在文字欄位裡是把游標往右移
    expect(press('f', { ctrlKey: true })).toBeNull();
    expect(shortcutText('findClient')).toBe('⇧ ⌘ F');
    expect(shortcutText('paste')).toBe('⌘ V');
    expect(holdsZoomKey(new WheelEvent('wheel', { metaKey: true }))).toBe(true);
  });

  it('Option 留給輸入特殊字元與全形字', () => {
    onMac();
    expect(press('¡', { altKey: true, code: 'Digit1' })).toBeNull();
    expect(press('Dead', { altKey: true, code: 'KeyN' })).toBeNull();
  });
});

describe('行事曆', () => {
  const pressIn = (target: EventTarget, key: string, options: KeyboardEventInit = {}) => {
    let found: ReturnType<typeof matchCalendarShortcut> = null;
    const listen = (event: Event) => (found = matchCalendarShortcut(event as KeyboardEvent));
    target.addEventListener('keydown', listen);
    target.dispatchEvent(new KeyboardEvent('keydown', { key, ...options }));
    target.removeEventListener('keydown', listen);
    return found;
  };

  it('T、J、K、C 與復原，不算其他頁面的快捷鍵', () => {
    expect(pressIn(window, 't')).toBe('thisWeek');
    expect(pressIn(window, 'j')).toBe('nextWeek');
    expect(pressIn(window, 'k')).toBe('prevWeek');
    expect(pressIn(window, 'c')).toBe('newEvent');
    expect(pressIn(window, 'z', { ctrlKey: true })).toBe('undo');
    expect(pressIn(window, 'z')).toBeNull();
    expect(press('t')).toBeNull();
    expect(press('z', { ctrlKey: true })).toBeNull();
    // 複製不會變成新增行程
    expect(pressIn(window, 'c', { ctrlKey: true })).toBeNull();
    onMac();
    expect(pressIn(window, 'z', { metaKey: true })).toBe('undo');
    expect(pressIn(window, 'c', { metaKey: true })).toBeNull();
  });

  it('正在輸入文字時不作用', () => {
    for (const name of ['input', 'textarea', 'select']) {
      const field = document.createElement(name);
      expect(pressIn(field, 't')).toBeNull();
      expect(pressIn(field, 'z', { ctrlKey: true })).toBeNull();
    }
  });
});

describe('說明的內容', () => {
  it('每個快捷鍵都有列出，而且只列一次', () => {
    const ids = SHORTCUT_GROUPS.flatMap((group) => group.items.map((item) => item.id));
    expect(new Set(ids).size).toBe(ids.length);
    expect(ids).toHaveLength(16);
  });

  it('每一組按鍵都不重複', () => {
    const texts = () =>
      SHORTCUT_GROUPS.flatMap((group) => group.items.map((item) => shortcutText(item.id)));
    expect(new Set(texts()).size).toBe(16);
    onMac();
    expect(new Set(texts()).size).toBe(16);
  });

  it('滾輪用目前語言的文字', () => {
    expect(shortcutKeys('zoom')).toEqual(['Ctrl', '滾輪']);
    expect(en['shortcuts.wheel']).toBe('Wheel');
  });
});
