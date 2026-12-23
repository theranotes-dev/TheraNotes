// 鍵盤快捷鍵（畫布 A24）。說明頁、F1 視窗、各處標示的按鍵與實際的判斷都讀這裡，改一處就全部一致。
//
// macOS 一律用 Command：按住 Option 是用來輸入特殊字元與全形字的，拿來當快捷鍵會讓人打不出字，
// 而且這時瀏覽器回報的是打出來的字元（例如 ¡），不是按下的按鍵。
import { t, type MessageKey } from '#lib/i18n/index.svelte.ts';

export type ShortcutId =
  | 'search'
  | 'today'
  | 'cases'
  | 'calendar'
  | 'findClient'
  | 'newCase'
  | 'newRecord'
  | 'save'
  | 'paste'
  | 'zoom'
  | 'help'
  | 'toggleSidebar'
  | 'toggleClientList'
  | CalendarShortcut;

/** 只在行事曆有作用，與 Google 行事曆相同（畫布 A113） */
export type CalendarShortcut = 'thisWeek' | 'nextWeek' | 'prevWeek' | 'newEvent' | 'undo';
type GlobalShortcut = Exclude<ShortcutId, CalendarShortcut>;

/** 滾輪不是按鍵，顯示時換成目前語言的文字 */
const WHEEL = 'Wheel';

const KEYS: Record<GlobalShortcut, string> = {
  search: 'Ctrl F',
  today: 'Alt 1',
  cases: 'Alt 2',
  calendar: 'Alt 3',
  findClient: 'Alt F',
  newCase: 'Alt N',
  newRecord: 'Alt R',
  save: 'Ctrl S',
  paste: 'Ctrl V',
  zoom: `Ctrl ${WHEEL}`,
  help: 'F1',
  toggleSidebar: 'Ctrl B',
  toggleClientList: 'Ctrl Shift B'
};

/** macOS 的寫法與選單相同：⌘ 是 Command，⇧ 是 Shift */
const MAC_KEYS: Record<GlobalShortcut, string> = {
  search: '⌘ F',
  today: '⌘ 1',
  cases: '⌘ 2',
  calendar: '⌘ 3',
  findClient: '⇧ ⌘ F',
  newCase: '⌘ N',
  newRecord: '⌘ R',
  save: '⌘ S',
  paste: '⌘ V',
  zoom: `⌘ ${WHEEL}`,
  // Mac 鍵盤的 F1 預設是調整螢幕亮度
  help: '⌘ /',
  toggleSidebar: '⌘ B',
  toggleClientList: '⇧ ⌘ B'
};

const CALENDAR_KEYS: Record<CalendarShortcut, string> = {
  thisWeek: 'T',
  nextWeek: 'J',
  prevWeek: 'K',
  newEvent: 'C',
  undo: 'Ctrl Z'
};
const MAC_CALENDAR_KEYS: Record<CalendarShortcut, string> = { ...CALENDAR_KEYS, undo: '⌘ Z' };

/** 沒有列在說明裡、但同樣有效的按鍵 */
const ALSO: Record<string, GlobalShortcut> = { 'Ctrl /': 'help' };
// 1.x 在 Mac 上也可以按 Control S 儲存
const MAC_ALSO: Record<string, GlobalShortcut> = { F1: 'help', '⌃ S': 'save' };

type ShortcutGroup = {
  title: MessageKey;
  items: { id: ShortcutId; label: MessageKey }[];
};

/** 說明的分組與順序（畫布 A24）。畫布上的「鎖定程式」要等有鎖定功能才列出 */
export const SHORTCUT_GROUPS: ShortcutGroup[] = [
  {
    title: 'shortcuts.navigation',
    items: [
      { id: 'search', label: 'search.placeholder' },
      { id: 'today', label: 'nav.today' },
      { id: 'cases', label: 'nav.cases' },
      { id: 'calendar', label: 'nav.calendar' },
      { id: 'findClient', label: 'shortcuts.findClient' }
    ]
  },
  {
    title: 'shortcuts.editing',
    items: [
      { id: 'newCase', label: 'cases.new' },
      { id: 'newRecord', label: 'case.records.add' },
      { id: 'save', label: 'shortcuts.save' },
      { id: 'paste', label: 'shortcuts.paste' }
    ]
  },
  {
    title: 'nav.calendar',
    items: [
      { id: 'thisWeek', label: 'calendar.backToThisWeek' },
      { id: 'nextWeek', label: 'calendar.nextWeek' },
      { id: 'prevWeek', label: 'calendar.prevWeek' },
      { id: 'newEvent', label: 'calendar.newEvent' },
      { id: 'undo', label: 'shortcuts.undo' }
    ]
  },
  {
    title: 'shortcuts.view',
    items: [
      { id: 'toggleSidebar', label: 'shortcuts.toggleSidebar' },
      { id: 'toggleClientList', label: 'shortcuts.toggleClientList' },
      { id: 'zoom', label: 'shortcuts.zoom' },
      { id: 'help', label: 'shortcuts.help' }
    ]
  }
];

export const isMac = () => /^Mac/.test(navigator.platform);
const keysNow = () => (isMac() ? MAC_KEYS : KEYS);
const calendarKeysNow = () => (isMac() ? MAC_CALENDAR_KEYS : CALENDAR_KEYS);

/** 要按的按鍵，依序排列，例如 ['Ctrl', 'F'] */
export function shortcutKeys(id: ShortcutId): string[] {
  const keys: Record<ShortcutId, string> = { ...keysNow(), ...calendarKeysNow() };
  return keys[id].split(' ').map((key) => (key === WHEEL ? t('shortcuts.wheel') : key));
}

/** 寫成一段文字的按鍵，例如「Ctrl F」 */
export function shortcutText(id: ShortcutId): string {
  return shortcutKeys(id).join(' ');
}

/** 按住後再捲動滾輪即可縮放的那個鍵 */
export function holdsZoomKey(event: WheelEvent): boolean {
  // 觸控板的兩指縮放，瀏覽器也是以 ctrlKey 回報
  return event.ctrlKey || (isMac() && event.metaKey);
}

/** 按下的主要按鍵，字母一律大寫；無法判斷時是 null */
function mainKey({ key, code }: KeyboardEvent): string | null {
  // 瀏覽器自動填入欄位時送出的事件沒有 key
  if (!key) return null;
  // Windows 按住 Alt 再按數字鍵盤，是用字碼輸入特殊字元
  if (/^Numpad\d$/.test(code)) return null;
  // 輸入法接走或組成特殊字元時沒有字母，改看按鍵的位置
  const hidden = ['Process', 'Dead', 'Unidentified'].includes(key);
  if (key.length > 1 && !hidden) return key;
  const upper = key.toUpperCase();
  if (/^[A-Z0-9/]$/.test(upper)) return upper;
  return /^(?:Key|Digit)([A-Z0-9])$/.exec(code)?.[1] ?? null;
}

/** 按下的組合，寫法與說明相同，例如「Ctrl F」；無法判斷時是 null */
function pressedKeys(event: KeyboardEvent): string | null {
  const key = mainKey(event);
  if (!key) return null;
  // 有些鍵盤配置的 / 要按住 Shift 才打得出來
  const shift = event.shiftKey && key !== '/';
  const held = isMac()
    ? [event.ctrlKey && '⌃', event.altKey && '⌥', shift && '⇧', event.metaKey && '⌘']
    : [event.ctrlKey && 'Ctrl', event.altKey && 'Alt', shift && 'Shift', event.metaKey && 'Meta'];
  return [...held, key].filter(Boolean).join(' ');
}

const idOf = <Id extends string>(keys: Record<Id, string>, pressed: string) =>
  (Object.keys(keys) as Id[]).find((id) => keys[id] === pressed) ?? null;

/** 按下的組合對應哪一個快捷鍵。貼上由瀏覽器處理，不在這裡 */
export function matchShortcut(
  event: KeyboardEvent
): Exclude<GlobalShortcut, 'paste' | 'zoom'> | null {
  const pressed = pressedKeys(event);
  if (!pressed) return null;
  const found = (isMac() ? MAC_ALSO : ALSO)[pressed] ?? idOf(keysNow(), pressed);
  return !found || found === 'paste' || found === 'zoom' ? null : found;
}

/** 行事曆的快捷鍵；正在輸入文字時不作用 */
export function matchCalendarShortcut(event: KeyboardEvent): CalendarShortcut | null {
  const target = event.target instanceof Element ? event.target : null;
  if (target?.closest('input, textarea, select, [contenteditable="true"]')) return null;
  const pressed = pressedKeys(event);
  return pressed ? idOf(calendarKeysNow(), pressed) : null;
}
