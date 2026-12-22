import { afterEach, describe, expect, it, vi } from 'vitest';
import { fireEvent } from '@testing-library/svelte';
import { menuKeys } from './menuKeys';

/** 一個按鈕加上旁邊的選單，和畫面上的寫法相同 */
function openMenu() {
  document.body.innerHTML = `
    <div>
      <button aria-haspopup="menu">更多</button>
      <div role="menu">
        <button role="menuitem">第一項</button>
        <button role="menuitem">第二項</button>
        <button role="menuitem">第三項</button>
      </div>
    </div>`;
  const menu = document.querySelector<HTMLElement>('[role="menu"]')!;
  const close = vi.fn(() => menu.remove());
  menuKeys({ close })(menu);
  return { menu, close };
}

const focused = () => document.activeElement?.textContent;

describe('選單的鍵盤操作', () => {
  afterEach(() => {
    document.body.innerHTML = '';
  });

  it('開啟時焦點在第一項，上下鍵、Home 與 End 移動，到底會繞回去', async () => {
    const { menu } = openMenu();
    expect(focused()).toBe('第一項');
    await fireEvent.keyDown(menu, { key: 'ArrowDown' });
    expect(focused()).toBe('第二項');
    await fireEvent.keyDown(menu, { key: 'End' });
    expect(focused()).toBe('第三項');
    await fireEvent.keyDown(menu, { key: 'ArrowDown' });
    expect(focused()).toBe('第一項');
    await fireEvent.keyDown(menu, { key: 'ArrowUp' });
    expect(focused()).toBe('第三項');
    await fireEvent.keyDown(menu, { key: 'Home' });
    expect(focused()).toBe('第一項');
  });

  it.each(['Escape', 'Tab'])('%s 關閉選單，焦點回到開啟選單的按鈕', async (key) => {
    const { menu, close } = openMenu();
    await fireEvent.keyDown(menu, { key });
    expect(close).toHaveBeenCalledOnce();
    expect(focused()).toBe('更多');
  });

  it('選了某一項時，先把焦點交回按鈕，再執行那一項', async () => {
    const { menu } = openMenu();
    let during: string | null | undefined;
    const second = menu.querySelectorAll<HTMLElement>('[role="menuitem"]')[1];
    second.addEventListener('click', () => (during = focused()));
    await fireEvent.click(second);
    expect(during).toBe('更多');
  });
});
