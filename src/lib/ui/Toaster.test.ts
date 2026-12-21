import { fireEvent, render, screen } from '@testing-library/svelte';
import { flushSync } from 'svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import Toaster from './Toaster.svelte';
import { dismissAllToasts, showToast, toasts } from './toast.svelte.ts';

afterEach(() => dismissAllToasts());

describe('Toaster', () => {
  it('顯示訊息，點畫面其他地方時收起', async () => {
    render(Toaster);
    flushSync(() => showToast('紀錄已儲存'));
    expect(screen.getByText('紀錄已儲存')).toBeInTheDocument();
    await fireEvent.pointerDown(document.body);
    expect(toasts).toHaveLength(0);
    expect(screen.queryByText('紀錄已儲存')).not.toBeInTheDocument();
  });

  it('點訊息上的按鈕不會先被當成點到空白處', async () => {
    const undo = vi.fn();
    render(Toaster);
    flushSync(() => showToast('已請假', { action: { label: '復原', run: undo } }));
    const button = screen.getByRole('button', { name: '復原' });
    await fireEvent.pointerDown(button);
    expect(toasts).toHaveLength(1);
    await fireEvent.click(button);
    expect(undo).toHaveBeenCalledOnce();
    expect(toasts).toHaveLength(0);
  });
});
