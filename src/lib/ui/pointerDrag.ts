// 拖曳的共同部分：從按下到放開。拖曳個案、行事曆的色塊與各欄的邊緣都用這個。
// 用指標事件自己做：Tauri 在 Windows 上會攔下瀏覽器內建的拖放。
//
// 移動超過一小段距離才算拖曳，否則仍是一般的點選；按 Esc、切換到其他視窗、系統中斷，
// 或拖曳途中換頁（被按下的元素不在畫面上了）時取消。

export type PointerDrag = {
  /** 移動多少像素才算拖曳 */
  distance?: number;
  /** 開始拖曳，座標是按下的位置 */
  start?: (x: number, y: number) => void;
  move: (x: number, y: number) => void;
  /** 停止拖曳：放開或取消都會呼叫，並且在 drop 之前 */
  end?: () => void;
  /** 在這裡放開 */
  drop: (x: number, y: number) => void;
};

/** 按下時呼叫。element 是被按下的元素，拖曳後放開時不會觸發它的點選 */
export function trackDrag(event: PointerEvent, element: HTMLElement, drag: PointerDrag) {
  const { pointerId, clientX: startX, clientY: startY } = event;
  const distance = drag.distance ?? 5;
  let dragging = false;

  function onMove(moved: PointerEvent) {
    if (moved.pointerId !== pointerId) return;
    if (!element.isConnected) return stop();
    const { clientX: x, clientY: y } = moved;
    if (!dragging) {
      if (Math.hypot(x - startX, y - startY) < distance) return;
      dragging = true;
      window.getSelection()?.removeAllRanges();
      drag.start?.(startX, startY);
    }
    moved.preventDefault();
    drag.move(x, y);
  }

  function stop() {
    window.removeEventListener('pointermove', onMove);
    window.removeEventListener('pointerup', onUp);
    window.removeEventListener('pointercancel', onInterrupted);
    window.removeEventListener('blur', stop);
    window.removeEventListener('keydown', onKey, true);
    if (dragging) drag.end?.();
  }

  function onInterrupted(interrupted: PointerEvent) {
    if (interrupted.pointerId === pointerId) stop();
  }

  function onUp(released: PointerEvent) {
    if (released.pointerId !== pointerId) return;
    const dropped = dragging && element.isConnected;
    stop();
    if (!dropped) return;
    ignoreClick(element);
    drag.drop(released.clientX, released.clientY);
  }

  function onKey(pressed: KeyboardEvent) {
    if (!dragging || pressed.key !== 'Escape') return;
    pressed.preventDefault();
    pressed.stopPropagation();
    stop();
    // 取消後放開滑鼠也不算點選
    window.addEventListener('pointerup', () => ignoreClick(element), { once: true });
  }

  window.addEventListener('pointermove', onMove);
  window.addEventListener('pointerup', onUp);
  window.addEventListener('pointercancel', onInterrupted);
  window.addEventListener('blur', stop);
  window.addEventListener('keydown', onKey, true);
}

/** 放開時瀏覽器可能接著送出點選，不可因此開啟個案或行程 */
function ignoreClick(element: HTMLElement) {
  const ignore = (click: MouseEvent) => {
    click.preventDefault();
    click.stopPropagation();
  };
  element.addEventListener('click', ignore, { capture: true, once: true });
  setTimeout(() => element.removeEventListener('click', ignore, true), 0);
}

/** 可以開始拖曳的按下動作：滑鼠左鍵。觸控時留給捲動 */
export function startsDrag(event: PointerEvent): boolean {
  return event.button === 0 && !event.ctrlKey && event.pointerType !== 'touch';
}
