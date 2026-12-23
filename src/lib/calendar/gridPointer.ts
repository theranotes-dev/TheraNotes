// 滑鼠在行事曆格線上的位置，以及拖曳時靠近上下緣自動捲動。
import { trackDrag } from '#lib/ui/pointerDrag.ts';
import { minutesAt } from './drag.ts';

/** 靠近格線上下緣多近時自動捲動（px），以及每次捲動多少 */
const SCROLL_EDGE = 28;
const SCROLL_STEP = 8;

type Elements = {
  /** 每一天的欄位所在的元素，欄位帶有 data-date */
  grid: () => HTMLElement | undefined;
  /** 目前會捲動的元素 */
  scroller: () => HTMLElement | undefined;
  startHour: () => number;
};
type Follow = {
  start?: () => void;
  move: (x: number, y: number) => void;
  end?: () => void;
  drop: (x: number, y: number) => void;
};

export function gridPointer({ grid, scroller, startHour }: Elements) {
  /** 滑鼠在哪一天的欄位；超出格線時取最近的一天 */
  function dateAt(x: number): string {
    let nearest = '';
    let distance = Infinity;
    for (const column of grid()?.querySelectorAll<HTMLElement>('[data-date]') ?? []) {
      const box = column.getBoundingClientRect();
      const away = x < box.left ? box.left - x : x >= box.right ? x - box.right : -1;
      if (away < distance) {
        distance = away;
        nearest = column.dataset.date ?? '';
      }
    }
    return nearest;
  }

  /** 滑鼠的高度是從午夜起算的第幾分鐘 */
  function minutesAtY(y: number): number {
    return minutesAt(y - (grid()?.getBoundingClientRect().top ?? 0), startHour());
  }

  /** 開始跟著滑鼠。捲動時也會呼叫 move，讓色塊留在滑鼠下方 */
  function follow(event: PointerEvent, element: HTMLElement, handlers: Follow) {
    let timer: ReturnType<typeof setInterval> | undefined;
    let last = { x: event.clientX, y: event.clientY };
    trackDrag(event, element, {
      start() {
        handlers.start?.();
        timer = setInterval(() => {
          const area = scroller();
          const box = area?.getBoundingClientRect();
          if (!area || !box) return;
          const step =
            last.y < box.top + SCROLL_EDGE
              ? -SCROLL_STEP
              : last.y > Math.min(box.bottom, window.innerHeight) - SCROLL_EDGE
                ? SCROLL_STEP
                : 0;
          if (!step) return;
          const before = area.scrollTop;
          area.scrollTop += step;
          if (area.scrollTop !== before) handlers.move(last.x, last.y);
        }, 16);
      },
      move(x, y) {
        last = { x, y };
        handlers.move(x, y);
      },
      end() {
        clearInterval(timer);
        handlers.end?.();
      },
      drop: handlers.drop
    });
  }

  return { dateAt, minutesAt: minutesAtY, follow };
}
