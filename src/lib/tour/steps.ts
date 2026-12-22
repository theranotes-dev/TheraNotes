// 操作導覽的六個步驟（畫布 A57 至 A62）。只標示沒有資料時也存在的項目，第一次使用時才看得到。
import type { MessageKey } from '#lib/i18n/index.svelte.ts';
import { goToCalendar, goToCases, goToToday } from '#lib/navigation.ts';
import type { ShortcutId } from '#lib/shortcuts.ts';
import type { Place } from './layout.ts';

/** 標示的範圍：畫面上有 data-tour="名稱" 的項目，有好幾個時一起框起來 */
type Spot = { names: string[]; pad: number; radius: number };

export type TourStep = {
  id: string;
  title: MessageKey;
  body: MessageKey;
  /** 內文裡 {keys} 的快捷鍵 */
  keys?: ShortcutId;
  /** 這一步的頁面（路由代號）與換過去的方法 */
  route: string;
  open: () => unknown;
  /** 最後一個是主要的範圍，說明卡片指向它；前面的是側欄上對應的項目 */
  spots: Spot[];
  place: Place;
  indent?: number;
};

/** 側欄的項目、按鈕等較小的範圍 */
const small = (...names: string[]): Spot => ({ names, pad: 6, radius: 16 });

export const TOUR_STEPS: TourStep[] = [
  {
    id: 'today',
    title: 'nav.today',
    body: 'tour.today.body',
    route: '/',
    open: () => goToToday(),
    spots: [small('nav-today'), { names: ['today'], pad: 12, radius: 16 }],
    place: 'below',
    indent: 24
  },
  {
    id: 'cases',
    title: 'tour.cases.title',
    body: 'tour.cases.body',
    route: '/cases',
    open: () => goToCases(),
    spots: [small('nav-cases'), { names: ['client-list'], pad: 0, radius: 16 }],
    place: 'right'
  },
  {
    id: 'new-case',
    title: 'cases.new',
    body: 'tour.newCase.body',
    route: '/cases',
    open: () => goToCases(),
    spots: [{ names: ['new-case'], pad: 6, radius: 26 }],
    place: 'right'
  },
  {
    id: 'calendar',
    title: 'nav.calendar',
    body: 'tour.calendar.body',
    route: '/calendar',
    open: () => goToCalendar(),
    spots: [small('nav-calendar'), { names: ['calendar'], pad: 12, radius: 16 }],
    place: 'inside'
  },
  {
    id: 'search',
    title: 'search.title',
    body: 'tour.search.body',
    keys: 'search',
    route: '/',
    open: () => goToToday(),
    spots: [small('search')],
    place: 'below'
  },
  {
    id: 'backup',
    title: 'tour.backup.title',
    body: 'tour.backup.body',
    route: '/',
    open: () => goToToday(),
    spots: [small('nav-backup', 'nav-settings')],
    place: 'right'
  }
];
