import { fireEvent, render, screen } from '@testing-library/svelte';
import { flushSync } from 'svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import Toaster from './Toaster.svelte';
import {
  dismissAllToasts,
  dismissProblem,
  problems,
  showProblem,
  showToast,
  toasts
} from './toast.svelte.ts';

afterEach(() => {
  dismissAllToasts();
  problems.length = 0;
});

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

  it('失敗訊息不會自己消失，點畫面其他地方也留著，要按關閉', async () => {
    vi.useFakeTimers();
    try {
      render(Toaster);
      flushSync(() => showProblem('無法儲存變更', '請再試一次。'));
      // 同一個訊息不重複顯示
      flushSync(() => showProblem('無法儲存變更', '請再試一次。'));
      vi.advanceTimersByTime(60_000);
      await fireEvent.pointerDown(document.body);
      expect(screen.getByRole('alert')).toHaveTextContent('無法儲存變更');
      expect(screen.getByRole('alert')).toHaveTextContent('請再試一次。');
      await fireEvent.click(screen.getByRole('button', { name: '關閉' }));
      expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });

  it('切換語言後，同一種失敗訊息仍會被取代或收起', () => {
    showProblem('草稿無法儲存', undefined, 'record.draftFailed');
    showProblem('The draft could not be saved', undefined, 'record.draftFailed');
    expect(problems.map((problem) => problem.title)).toEqual(['The draft could not be saved']);
    dismissProblem('record.draftFailed');
    expect(problems).toHaveLength(0);
  });
});
