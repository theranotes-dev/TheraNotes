// 拖曳個案到側欄（畫布 A110、A111、A121）的過程：從按下到放開。
// 用指標事件自己做：Tauri 在 Windows 上會攔下瀏覽器內建的拖放。
// 放在哪裡會發生什麼事見 caseDrop.ts；跟著滑鼠的說明是 CaseDragTip.svelte。
import type { Attachment } from 'svelte/attachments';

import { t } from '#lib/i18n/index.svelte.ts';
import { closeMenu } from '#lib/ui/menu.svelte.ts';
import { dismissProblem, showProblem, showToast } from '#lib/ui/toast.svelte.ts';
import {
  changesOf,
  dropEffect,
  sameBlock,
  type DragSource,
  type DropEffect,
  type DropPlace
} from './caseDrop.ts';
import { arrangeSidebar, setGroupCollapsed, sidebar } from './sidebarData.svelte.ts';

type DraggedCase = { id: number; name: string };
type Drag = { item: DraggedCase; source: DragSource; x: number; y: number };

/** 移動超過這個距離才算拖曳，否則是一般的點選 */
const START_DISTANCE = 5;
/** 停在收合的群組上多久後展開 */
const EXPAND_MS = 500;
/** 靠近側欄上下緣多近時自動捲動 */
const SCROLL_EDGE = 28;

let drag = $state.raw<Drag | null>(null);
let place = $state.raw<DropPlace | null>(null);
/** 放在「新增群組」上，等使用者輸入名稱的個案 */
let waiting = $state.raw<DraggedCase | null>(null);

const effect = $derived(drag ? dropEffect(sidebar, drag.item.id, drag.source, place) : null);

export const caseDrag = {
  get current() {
    return drag;
  },
  get place() {
    return place;
  },
  get effect() {
    return effect;
  },
  get waitingForGroup() {
    return waiting;
  },
  set waitingForGroup(value) {
    waiting = value;
  }
};

/** 這位個案正從這個區塊被拖出來 */
export function isDraggedFrom(source: DragSource, caseId: number): boolean {
  if (!drag || drag.item.id !== caseId || drag.source.kind !== source.kind) return false;
  return source.kind !== 'group' || (drag.source.kind === 'group' && drag.source.id === source.id);
}

/** 滑鼠下方是側欄的哪個位置。側欄裡沒有作用的地方是 null */
function placeAt(x: number, y: number, current: Drag): DropPlace | null {
  const under = document.elementFromPoint(x, y);
  if (!under?.closest('.tn-sidebar')) return { kind: 'outside' };
  const block = under.closest<HTMLElement>('[data-drop]');
  if (!block) return null;
  const key = block.dataset.drop ?? '';
  if (key === 'new') return { kind: 'newGroup' };
  const target: DropPlace =
    key === 'pinned' ? { kind: 'pinned' } : { kind: 'group', id: Number(key) };
  if (!sameBlock(current.source, target)) return target;
  // 同一個區塊：依各列的中線決定插入的位置；停在區塊名稱上不算
  const rows = [...block.querySelectorAll<HTMLElement>('[data-drop-case]')];
  if (rows.length === 0 || y < rows[0].getBoundingClientRect().top) return target;
  const index = rows
    .filter((row) => Number(row.dataset.dropCase) !== current.item.id)
    .filter((row) => {
      const box = row.getBoundingClientRect();
      return y > box.top + box.height / 2;
    }).length;
  return { ...target, index };
}

function done(result: DropEffect, item: DraggedCase): string {
  switch (result.kind) {
    case 'join':
    case 'move':
      return t('sidebarDrag.done.join', { name: item.name, group: result.group });
    case 'leave':
      return t('sidebarDrag.done.leave', { name: item.name, group: result.group });
    case 'pin':
      return t('case.pinned');
    case 'unpin':
      return t('case.unpinned');
    default:
      return t('sidebarDrag.done.reorder');
  }
}

async function finish(current: Drag, target: DropPlace | null) {
  const result = dropEffect(sidebar, current.item.id, current.source, target);
  if (!result || !target) return;
  if (result.kind === 'newGroup') {
    waiting = current.item;
    return;
  }
  const blocks = changesOf(sidebar, current.item.id, current.source, target);
  if (!blocks) return;
  dismissProblem('sidebarDrag.failed');
  try {
    const undo = await arrangeSidebar(blocks);
    showToast(done(result, current.item), { action: { label: t('common.undo'), run: undo } });
  } catch (error) {
    console.error('拖曳個案後無法儲存:', error);
    showProblem(t('sidebar.failed'), t('common.tryAgainLater'), 'sidebarDrag.failed');
  }
}

function start(event: PointerEvent, element: HTMLElement, item: DraggedCase, source: DragSource) {
  const { pointerId, clientX: startX, clientY: startY } = event;
  let expandTimer: ReturnType<typeof setTimeout> | undefined;
  let expandId: number | null = null;
  let scrollTimer: ReturnType<typeof setInterval> | undefined;
  let scrollBy = 0;

  function update(x: number, y: number) {
    if (!drag) return;
    place = placeAt(x, y, drag);
    const group =
      place?.kind === 'group'
        ? sidebar.groups.find((own) => place?.kind === 'group' && own.id === place.id)
        : undefined;
    const collapsed = group?.is_collapsed ? group.id : null;
    if (collapsed !== expandId) {
      clearTimeout(expandTimer);
      expandId = collapsed;
      if (collapsed !== null) {
        expandTimer = setTimeout(() => void setGroupCollapsed(collapsed, false), EXPAND_MS);
      }
    }
  }

  function onMove(moved: PointerEvent) {
    if (moved.pointerId !== pointerId) return;
    const { clientX: x, clientY: y } = moved;
    if (!drag) {
      if (Math.hypot(x - startX, y - startY) < START_DISTANCE) return;
      closeMenu();
      window.getSelection()?.removeAllRanges();
      document.documentElement.classList.add('dragging-case');
      // 側欄很長時，靠近上下緣就捲動
      scrollTimer = setInterval(() => {
        if (scrollBy === 0 || !drag) return;
        document.querySelector('.tn-sidebar')?.scrollBy(0, scrollBy);
        update(drag.x, drag.y);
      }, 16);
    }
    moved.preventDefault();
    drag = { item, source, x, y };
    update(x, y);
    const box = document.querySelector('.tn-sidebar')?.getBoundingClientRect();
    const inside = !!box && x >= box.left && x <= box.right;
    scrollBy = !inside ? 0 : y < box.top + SCROLL_EDGE ? -8 : y > box.bottom - SCROLL_EDGE ? 8 : 0;
  }

  function stop() {
    clearTimeout(expandTimer);
    clearInterval(scrollTimer);
    document.documentElement.classList.remove('dragging-case');
    window.removeEventListener('pointermove', onMove);
    window.removeEventListener('pointerup', onUp);
    window.removeEventListener('pointercancel', stop);
    window.removeEventListener('blur', stop);
    window.removeEventListener('keydown', onKey, true);
    drag = null;
    place = null;
  }

  function onUp(released: PointerEvent) {
    if (released.pointerId !== pointerId) return;
    const current = drag;
    const target = place;
    stop();
    if (!current) return;
    // 放開時瀏覽器可能接著送出點選，不可因此開啟個案
    const ignore = (click: MouseEvent) => {
      click.preventDefault();
      click.stopPropagation();
    };
    element.addEventListener('click', ignore, { capture: true, once: true });
    setTimeout(() => element.removeEventListener('click', ignore, true), 0);
    void finish(current, target);
  }

  function onKey(pressed: KeyboardEvent) {
    if (!drag || pressed.key !== 'Escape') return;
    pressed.preventDefault();
    pressed.stopPropagation();
    stop();
  }

  window.addEventListener('pointermove', onMove);
  window.addEventListener('pointerup', onUp);
  window.addEventListener('pointercancel', stop);
  window.addEventListener('blur', stop);
  window.addEventListener('keydown', onKey, true);
}

/** 讓這個元素（個案的連結）可以拖到側欄。觸控時留給捲動，不拖曳 */
export function draggableCase(item: DraggedCase, source: DragSource): Attachment<HTMLElement> {
  return (element) => {
    const onDown = (event: PointerEvent) => {
      if (event.button !== 0 || event.ctrlKey || event.pointerType === 'touch') return;
      start(event, element, { id: item.id, name: item.name }, source);
    };
    // 連結預設會被瀏覽器當成網址拖走
    const onDragStart = (event: DragEvent) => event.preventDefault();
    element.draggable = false;
    element.addEventListener('pointerdown', onDown);
    element.addEventListener('dragstart', onDragStart);
    return () => {
      element.removeEventListener('pointerdown', onDown);
      element.removeEventListener('dragstart', onDragStart);
    };
  };
}
