import type { Attachment } from 'svelte/attachments';

type Options = {
  /** 關閉選單 */
  close: () => void;
  /** 開啟選單的按鈕；沒有指定時，找選單旁邊帶有 aria-haspopup 的按鈕 */
  trigger?: () => HTMLElement | null | undefined;
};

/**
 * 選單（role="menu"）的鍵盤操作：開啟時焦點在第一項，上下鍵、Home、End 移動，
 * Esc 與 Tab 關閉。關閉或選了某一項後，焦點回到開啟選單的按鈕，
 * 接著開啟的視窗關閉時才回得到原處。
 */
export function menuKeys({ close, trigger }: Options): Attachment<HTMLElement> {
  return (menu) => {
    const opener = menu.parentElement?.querySelector<HTMLElement>('[aria-haspopup="menu"]') ?? null;
    const items = () => [...menu.querySelectorAll<HTMLElement>('[role="menuitem"]')];
    const goBack = () => (trigger ? trigger() : opener)?.focus({ preventScroll: true });

    const onKeydown = (event: KeyboardEvent) => {
      const list = items();
      const index = list.indexOf(document.activeElement as HTMLElement);
      let next: number;
      switch (event.key) {
        case 'ArrowDown':
          next = (index + 1) % list.length;
          break;
        case 'ArrowUp':
          next = (Math.max(index, 0) - 1 + list.length) % list.length;
          break;
        case 'Home':
          next = 0;
          break;
        case 'End':
          next = list.length - 1;
          break;
        case 'Escape':
        case 'Tab':
          event.preventDefault();
          event.stopPropagation();
          goBack();
          close();
          return;
        default:
          return;
      }
      event.preventDefault();
      list[next]?.focus();
    };

    // 在項目自己的處理之前先把焦點交回去
    const onClick = (event: MouseEvent) => {
      if ((event.target as Element).closest('[role="menuitem"]')) goBack();
    };

    menu.addEventListener('keydown', onKeydown);
    menu.addEventListener('click', onClick, true);
    items()[0]?.focus({ preventScroll: true });
    return () => {
      menu.removeEventListener('keydown', onKeydown);
      menu.removeEventListener('click', onClick, true);
    };
  };
}
