// 選單：右鍵選單（畫布 A108、A109），以及按鈕打開的選單（狀態標籤、範本、行事曆的晤談）。
// 整個程式同時只會有一個選單，畫面由 <MenuHost />（放在 +layout）負責，任何地方都可以呼叫。
//
// 右鍵選單只是捷徑：每個功能在畫面上都要另有入口。

export type MenuAction = {
  label: string;
  /** 按下後執行；有下一層選單（items）時不用 */
  run?: () => unknown;
  /** 右側標示的按鍵，例如「Alt R」 */
  shortcut?: string;
  /** 無法復原的操作（刪除） */
  danger?: boolean;
  disabled?: boolean;
  /** 有給就在前面留打勾的位置：true 是目前的選擇 */
  checked?: boolean;
  /** 與 checked 一起用：只能選一個（例如狀態），報讀軟體會說明是單選 */
  single?: boolean;
  /** 下一層選單 */
  items?: MenuEntry[];
};
export type MenuEntry = MenuAction | 'separator';

export type MenuContent = {
  /** 選單最上面的說明，例如個案姓名；也是報讀軟體聽到的名稱 */
  heading: string;
  items: MenuEntry[];
  /** 寬度（像素），預設與畫布的右鍵選單相同 */
  width?: number;
};

export type OpenedMenu = MenuContent & {
  id: number;
  /** 貼著這個元素（按鈕打開的選單），或出現在滑鼠的位置 */
  anchor: HTMLElement | null;
  /** 與元素的左側或右側對齊 */
  align: 'start' | 'end';
  x: number;
  y: number;
  /** 關閉後焦點回到哪裡 */
  returnTo: HTMLElement | null;
};

let nextId = 1;
let opened = $state.raw<OpenedMenu | null>(null);

/** 目前打開的選單 */
export function currentMenu(): OpenedMenu | null {
  return opened;
}

/** 這個按鈕的選單是否開著（給 aria-expanded 與按鈕的樣式） */
export function isMenuOpen(anchor: HTMLElement | null | undefined): boolean {
  return !!anchor && opened?.anchor === anchor;
}

const focused = () =>
  document.activeElement instanceof HTMLElement && document.activeElement !== document.body
    ? document.activeElement
    : null;

/** 在按鈕旁打開選單；同一個按鈕再按一次就關閉 */
export function toggleMenu(
  anchor: HTMLElement,
  content: MenuContent,
  { align = 'start' }: { align?: 'start' | 'end' } = {}
) {
  if (isMenuOpen(anchor)) {
    closeMenu();
    return;
  }
  opened = { ...content, id: nextId++, anchor, align, x: 0, y: 0, returnTo: anchor };
}

/**
 * 在滑鼠的位置打開選單。關閉後焦點回到原本的地方；原本沒有焦點時（Mac 按連結與按鈕都不會有），
 * 回到按右鍵的那個項目，才能用鍵盤接著操作
 */
export function openMenuAt(
  x: number,
  y: number,
  content: MenuContent,
  pressed: HTMLElement | null = null
) {
  opened = {
    ...content,
    id: nextId++,
    anchor: null,
    align: 'start',
    x,
    y,
    returnTo: focused() ?? pressed
  };
}

export function closeMenu() {
  opened = null;
}

/** 這個元素用系統內建的選單（復原、剪下、貼上等） */
export function usesSystemMenu(target: EventTarget | null): boolean {
  const element = target instanceof Element ? target : null;
  return !!element?.closest('input, textarea, [contenteditable="true"]');
}

/**
 * 給 oncontextmenu 用：按右鍵時打開 build() 的選單。
 * 輸入框維持系統的選單；build() 回傳 null 時不顯示選單。
 */
export function contextMenu(build: (event: MouseEvent) => MenuContent | null) {
  return (event: MouseEvent) => {
    if (usesSystemMenu(event.target)) return;
    event.preventDefault();
    event.stopPropagation();
    const content = build(event);
    if (!content || content.items.length === 0) {
      closeMenu();
      return;
    }
    let { clientX: x, clientY: y } = event;
    // 用鍵盤（選單鍵、Shift F10）開啟時，有些系統不回報位置，改放在該元素下方
    if (x === 0 && y === 0 && event.currentTarget instanceof HTMLElement) {
      const box = event.currentTarget.getBoundingClientRect();
      x = box.left + 12;
      y = box.bottom;
    }
    const pressed =
      event.target instanceof Element ? event.target.closest('a[href], button, [tabindex]') : null;
    openMenuAt(x, y, content, pressed instanceof HTMLElement ? pressed : null);
  };
}
