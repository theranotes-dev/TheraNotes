import { fireEvent, render, screen } from '@testing-library/svelte';
import { createRawSnippet } from 'svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import Alert from './Alert.svelte';
import Button from './Button.svelte';
import Loader from './Loader.svelte';
import TextField from './TextField.svelte';
import { dismissAllToasts, showToast, toasts, runToastAction } from './toast.svelte.ts';

const text = (value: string) => createRawSnippet(() => ({ render: () => `<span>${value}</span>` }));

describe('Button', () => {
  it('預設是一般按鈕，type 為 button，避免在表單裡誤送出', () => {
    render(Button, { children: text('取消') });
    const button = screen.getByRole('button', { name: '取消' });
    expect(button).toHaveClass('tn-btn');
    expect(button).toHaveAttribute('type', 'button');
  });

  it('variant 對應設計系統的樣式', () => {
    render(Button, { variant: 'danger', children: text('刪除紀錄') });
    expect(screen.getByRole('button', { name: '刪除紀錄' })).toHaveClass('tn-btn', 'tn-btn-danger');
  });

  it('給 href 時變成連結', () => {
    render(Button, { href: '#/cases', children: text('開啟個案') });
    const link = screen.getByRole('link', { name: '開啟個案' });
    expect(link).toHaveAttribute('href', '#/cases');
    expect(link).toHaveClass('tn-btn');
  });
});

describe('TextField', () => {
  it('標籤與輸入框相連，說明文字由螢幕閱讀器念出', () => {
    render(TextField, { label: '姓名', hint: '僅本機可見' });
    const input = screen.getByLabelText('姓名');
    expect(input).toHaveAccessibleDescription('僅本機可見');
    expect(input).not.toHaveAttribute('aria-invalid');
  });

  it('有錯誤時標成無效並顯示錯誤訊息', () => {
    render(TextField, { label: '個案代號', hint: '說明', error: '此代號已存在' });
    const input = screen.getByLabelText('個案代號');
    expect(input).toHaveAttribute('aria-invalid', 'true');
    expect(input).toHaveAccessibleDescription('此代號已存在');
    expect(screen.queryByText('說明')).not.toBeInTheDocument();
  });
});

describe('Alert', () => {
  it('失敗訊息會被念出，並可關閉', async () => {
    const onclose = vi.fn();
    render(Alert, { tone: 'danger', title: '備份未完成', onclose });
    expect(screen.getByRole('alert')).toHaveTextContent('備份未完成');
    await fireEvent.click(screen.getByRole('button', { name: '關閉' }));
    expect(onclose).toHaveBeenCalledOnce();
  });

  it('沒有 onclose 時不顯示關閉按鈕', () => {
    render(Alert, { title: '說明' });
    expect(screen.queryByRole('button')).not.toBeInTheDocument();
  });
});

describe('Loader', () => {
  it('以文字告訴螢幕閱讀器正在等待', () => {
    render(Loader, { label: '正在備份' });
    expect(screen.getByRole('status')).toHaveTextContent('正在備份');
  });
});

describe('showToast', () => {
  afterEach(() => {
    dismissAllToasts();
    vi.useRealTimers();
  });

  it('數秒後自動消失', () => {
    vi.useFakeTimers();
    showToast('紀錄已儲存');
    expect(toasts.map((toast) => toast.message)).toEqual(['紀錄已儲存']);
    vi.advanceTimersByTime(4000);
    expect(toasts).toHaveLength(0);
  });

  it('附「復原」的訊息停留較久，按下後先收起再執行', async () => {
    vi.useFakeTimers();
    const undo = vi.fn();
    showToast('葉○珍 本週已請假', { action: { label: '復原', run: undo } });
    vi.advanceTimersByTime(4000);
    expect(toasts).toHaveLength(1);
    await runToastAction(toasts[0]);
    expect(toasts).toHaveLength(0);
    expect(undo).toHaveBeenCalledOnce();
  });
});
