import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import MenuHost from './MenuHost.svelte';
import { closeMenu, contextMenu, toggleMenu, type MenuContent } from './menu.svelte.ts';

const first = vi.fn();
const close = vi.fn();
let button: HTMLButtonElement;

const content: MenuContent = {
  heading: '測試甲',
  items: [
    { label: '開啟個案', run: first },
    {
      label: '變更狀態',
      items: [
        { label: '晤談中', checked: true },
        { label: '結案', checked: false, run: close }
      ]
    },
    'separator',
    { label: '停用的項目', disabled: true, run: first },
    { label: '刪除紀錄…', danger: true, shortcut: 'Alt R', run: first }
  ]
};

const focused = () => document.activeElement?.textContent?.trim();
const key = (name: string) => fireEvent.keyDown(document.activeElement!, { key: name });

beforeEach(() => {
  first.mockReset();
  close.mockReset();
  button = document.createElement('button');
  button.textContent = '更多';
  document.body.append(button);
  render(MenuHost);
});
afterEach(() => {
  closeMenu();
  button.remove();
});

async function openFromButton() {
  button.focus();
  toggleMenu(button, content);
  await waitFor(() => expect(focused()).toBe('開啟個案'));
}

describe('選單', () => {
  it('開啟時焦點在第一項；上下鍵略過分隔線與停用的項目，到底會繞回去', async () => {
    await openFromButton();
    await key('ArrowDown');
    expect(focused()).toContain('變更狀態');
    await key('ArrowDown');
    expect(focused()).toContain('刪除紀錄…');
    await key('ArrowDown');
    expect(focused()).toBe('開啟個案');
    await key('End');
    expect(focused()).toContain('刪除紀錄…');
    await key('Home');
    expect(focused()).toBe('開啟個案');
  });

  it('向右鍵打開下一層，向左鍵回到上一層；選擇後執行並關閉', async () => {
    await openFromButton();
    await key('ArrowDown');
    await key('ArrowRight');
    await waitFor(() => expect(focused()).toContain('晤談中'));
    expect(screen.getAllByRole('menu')).toHaveLength(2);
    await key('ArrowLeft');
    expect(focused()).toContain('變更狀態');
    expect(screen.getAllByRole('menu')).toHaveLength(1);

    await key('ArrowRight');
    await waitFor(() => expect(focused()).toContain('晤談中'));
    await key('ArrowDown');
    await fireEvent.click(document.activeElement!);
    expect(close).toHaveBeenCalledOnce();
    expect(screen.queryByRole('menu')).toBeNull();
    expect(button).toHaveFocus();
  });

  it.each(['Escape', 'Tab'])('%s 關閉選單，焦點回到開啟選單的按鈕', async (name) => {
    await openFromButton();
    await key(name);
    expect(screen.queryByRole('menu')).toBeNull();
    expect(button).toHaveFocus();
  });

  it('同一個按鈕再按一次就關閉，點其他地方也會關閉', async () => {
    await openFromButton();
    toggleMenu(button, content);
    await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());
    await openFromButton();
    await fireEvent.pointerDown(document.body);
    expect(screen.queryByRole('menu')).toBeNull();
  });

  it('先把焦點交回原處再執行，開啟的視窗關閉後才回得去', async () => {
    let during: Element | null = null;
    first.mockImplementation(() => (during = document.activeElement));
    await openFromButton();
    await fireEvent.click(screen.getByRole('menuitem', { name: '開啟個案' }));
    expect(during).toBe(button);
  });

  it('按右鍵在滑鼠的位置開啟；輸入框維持系統的選單，其他地方不出現瀏覽器的選單', async () => {
    const area = document.createElement('div');
    area.innerHTML = '<p>姓名</p><input />';
    area.addEventListener(
      'contextmenu',
      contextMenu(() => content)
    );
    document.body.append(area);
    try {
      // fireEvent 回傳 false 表示已取消瀏覽器的預設動作
      expect(await fireEvent.contextMenu(area.querySelector('input')!)).toBe(true);
      expect(screen.queryByRole('menu')).toBeNull();

      expect(
        await fireEvent.contextMenu(area.querySelector('p')!, { clientX: 30, clientY: 20 })
      ).toBe(false);
      const menu = await screen.findByRole('menu', { name: '測試甲' });
      expect(within(menu).getAllByRole('menuitem')).toHaveLength(4);

      expect(await fireEvent.contextMenu(document.body)).toBe(false);
      expect(screen.queryByRole('menu')).toBeNull();
    } finally {
      area.remove();
    }
  });

  describe('在 Mac 按右鍵', () => {
    let link: HTMLAnchorElement;
    beforeEach(() => {
      vi.spyOn(navigator, 'platform', 'get').mockReturnValue('MacIntel');
      link = document.createElement('a');
      link.href = '#/cases/1';
      link.textContent = '測試甲';
      link.addEventListener(
        'contextmenu',
        contextMenu(() => content)
      );
      document.body.append(link);
    });
    afterEach(() => {
      vi.restoreAllMocks();
      window.getSelection()?.removeAllRanges();
      link.remove();
    });

    it('按連結不會有焦點：選單關閉後，焦點到按右鍵的項目', async () => {
      await fireEvent.contextMenu(link, { button: 2 });
      await waitFor(() => expect(focused()).toBe('開啟個案'));
      await key('Escape');
      expect(link).toHaveFocus();
    });

    it('取消系統順便選取的字詞，原本選好的文字不動', () => {
      const selection = window.getSelection()!;
      // 不等畫面更新：jsdom 移動焦點時會清掉選取，瀏覽器不會
      const press = (type: string) =>
        link.dispatchEvent(new MouseEvent(type, { button: 2, bubbles: true, cancelable: true }));
      press('pointerdown');
      selection.selectAllChildren(link);
      press('contextmenu');
      expect(String(selection)).toBe('');

      selection.selectAllChildren(link);
      press('pointerdown');
      press('contextmenu');
      expect(String(selection)).toBe('測試甲');
    });
  });
});
