import { fireEvent, render, screen } from '@testing-library/svelte';
import { createRawSnippet, flushSync } from 'svelte';
import { describe, expect, it, vi } from 'vitest';
import Dialog from './Dialog.svelte';

const body = createRawSnippet(() => ({ render: () => '<p>刪除後無法復原。</p>' }));

function dialogElement() {
  return document.querySelector('dialog') as HTMLDialogElement;
}

describe('Dialog', () => {
  it('開啟時顯示，標題就是對話框的名稱', () => {
    render(Dialog, { open: true, title: '刪除「第 4 次晤談」的紀錄？', children: body });
    expect(dialogElement()).toHaveAttribute('open');
    expect(screen.getByRole('dialog', { name: '刪除「第 4 次晤談」的紀錄？' })).toBeInTheDocument();
    expect(screen.getByText('刪除後無法復原。')).toBeInTheDocument();
  });

  it('外層直接移除開著的對話框時，焦點回到開啟前的位置', () => {
    const opener = document.body.appendChild(document.createElement('button'));
    opener.focus();
    const inside = createRawSnippet(() => ({ render: () => '<button>關閉</button>' }));
    const view = render(Dialog, { open: true, title: '標題', children: inside });
    screen.getByRole('button', { name: '關閉' }).focus();
    view.unmount();
    expect(opener).toHaveFocus();
    opener.remove();
  });

  it('關閉時不顯示', () => {
    render(Dialog, { open: false, title: '標題', children: body });
    expect(dialogElement()).not.toHaveAttribute('open');
  });

  it('一般對話框點背景會關閉並通知', async () => {
    const onclose = vi.fn();
    render(Dialog, { open: true, title: '標題', onclose, children: body });
    await fireEvent.click(dialogElement());
    flushSync();
    expect(dialogElement()).not.toHaveAttribute('open');
    expect(onclose).toHaveBeenCalled();
  });

  it('無法復原的確認點背景不會關閉', async () => {
    render(Dialog, { open: true, title: '標題', role: 'alertdialog', children: body });
    await fireEvent.click(dialogElement());
    flushSync();
    expect(dialogElement()).toHaveAttribute('open');
  });

  it('點內容不會被當成點到背景', async () => {
    render(Dialog, { open: true, title: '標題', children: body });
    await fireEvent.click(screen.getByText('刪除後無法復原。'));
    flushSync();
    expect(dialogElement()).toHaveAttribute('open');
  });

  it('不能關閉的對話框按 Esc 或點背景都不會關閉', async () => {
    const onclose = vi.fn();
    render(Dialog, {
      open: true,
      title: '正在修改密碼',
      dismissible: false,
      onclose,
      children: body
    });

    const cancel = new Event('cancel', { cancelable: true });
    dialogElement().dispatchEvent(cancel);
    expect(cancel.defaultPrevented).toBe(true);

    await fireEvent.click(dialogElement());
    flushSync();
    expect(dialogElement()).toHaveAttribute('open');
    expect(onclose).not.toHaveBeenCalled();
  });

  // Mac 的 WebKit 在組字時按 Esc，會取消組字，也會要求關閉對話框
  describe('用輸入法組字時按 Esc', () => {
    const input = createRawSnippet(() => ({ render: () => '<input aria-label="關鍵字" />' }));
    function pressEscape(init: KeyboardEventInit = {}) {
      const field = screen.getByLabelText('關鍵字');
      field.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, ...init }));
      const cancel = new Event('cancel', { cancelable: true });
      dialogElement().dispatchEvent(cancel);
      return cancel.defaultPrevented;
    }

    it('只取消組字，再按一次才關閉', () => {
      render(Dialog, { open: true, title: '搜尋', children: input });
      expect(pressEscape({ isComposing: true })).toBe(true);
      expect(pressEscape({ keyCode: 229 })).toBe(true);
      expect(pressEscape()).toBe(false);
    });

    it('取消組字後點到別處，焦點不在對話框裡時，按 Esc 仍會關閉', () => {
      render(Dialog, { open: true, title: '搜尋', children: input });
      expect(pressEscape({ isComposing: true })).toBe(true);
      document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
      const cancel = new Event('cancel', { cancelable: true });
      dialogElement().dispatchEvent(cancel);
      expect(cancel.defaultPrevented).toBe(false);
    });

    it('輸入法先結束組字才送出 Esc 時也不關閉', async () => {
      render(Dialog, { open: true, title: '搜尋', children: input });
      await fireEvent.compositionEnd(screen.getByLabelText('關鍵字'));
      expect(pressEscape()).toBe(true);
      await new Promise((done) => setTimeout(done, 80));
      expect(pressEscape()).toBe(false);
    });
  });
});
