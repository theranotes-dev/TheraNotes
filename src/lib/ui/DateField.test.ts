import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { tick } from 'svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { dateDisplay } from '#lib/i18n/dateFormat.svelte.ts';
import DateField from './DateField.svelte';

afterEach(() => {
  dateDisplay.format = 'iso';
  dateDisplay.weekStart = 1;
  vi.useRealTimers();
});

function setup(value = '2026-12-19') {
  const onchange = vi.fn();
  render(DateField, { props: { label: '諮商日期', value, onchange } });
  const input = screen.getByLabelText('諮商日期') as HTMLInputElement;
  return { input, onchange };
}

describe('日期欄位', () => {
  it('依設定的日期格式顯示，換格式時跟著改', async () => {
    const { input } = setup();
    expect(input.value).toBe('2026-12-19');
    dateDisplay.format = 'roc';
    await tick();
    expect(input.value).toBe('115/12/19');
    expect(input.placeholder).toBe('民國年/月/日');
  });

  it('打字能辨識時立即更新，離開欄位後改成設定的寫法', async () => {
    dateDisplay.format = 'slash';
    const { input, onchange } = setup('');
    await fireEvent.input(input, { target: { value: '115/1/5' } });
    expect(onchange).toHaveBeenLastCalledWith('2026-01-05');
    await fireEvent.change(input);
    expect(input.value).toBe('2026/01/05');
    expect(input).not.toHaveAttribute('aria-invalid');
  });

  it('無法辨識時說明寫法，保留原本的日期', async () => {
    const { input, onchange } = setup();
    await fireEvent.input(input, { target: { value: '12/40' } });
    await fireEvent.change(input);
    expect(onchange).not.toHaveBeenCalled();
    expect(input).toHaveAttribute('aria-invalid', 'true');
    expect(screen.getByRole('alert')).toHaveTextContent('無法辨識的日期');
    // 改對之後說明消失
    await fireEvent.input(input, { target: { value: '2026-12-20' } });
    await fireEvent.change(input);
    expect(onchange).toHaveBeenLastCalledWith('2026-12-20');
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('清空就是沒填', async () => {
    const { input, onchange } = setup();
    await fireEvent.input(input, { target: { value: '' } });
    expect(onchange).toHaveBeenLastCalledWith('');
  });

  it('從月曆挑日期', async () => {
    const { input, onchange } = setup();
    await fireEvent.click(screen.getByRole('button', { name: '從月曆選擇諮商日期' }));
    const picker = screen.getByRole('dialog', { name: '諮商日期' });
    expect(within(picker).getByText('2026 年 12 月')).toBeInTheDocument();
    // 已選的那天標示出來，焦點也在那天
    const selected = within(picker).getByRole('button', { pressed: true });
    expect(selected).toHaveAttribute('data-day', '2026-12-19');
    await waitFor(() => expect(document.activeElement).toBe(selected));

    await fireEvent.click(within(picker).getByRole('button', { name: '下個月' }));
    expect(within(picker).getByText('2027 年 1 月')).toBeInTheDocument();
    await fireEvent.click(picker.querySelector('[data-day="2027-01-08"]')!);
    expect(onchange).toHaveBeenLastCalledWith('2027-01-08');
    expect(input.value).toBe('2027-01-08');
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });

  it('月曆照設定的每週起始日排列', async () => {
    setup();
    await fireEvent.click(screen.getByRole('button', { name: '從月曆選擇諮商日期' }));
    let picker = screen.getByRole('dialog', { name: '諮商日期' });
    // 2026-12-01 是週二：週一開始時第一格是 11-30，週日開始時是 11-29
    expect(picker.querySelector('[data-day]')).toHaveAttribute('data-day', '2026-11-30');
    await fireEvent.keyDown(picker, { key: 'Escape' });

    dateDisplay.weekStart = 0;
    await tick();
    await fireEvent.click(screen.getByRole('button', { name: '從月曆選擇諮商日期' }));
    picker = screen.getByRole('dialog', { name: '諮商日期' });
    expect(picker.querySelector('[data-day]')).toHaveAttribute('data-day', '2026-11-29');
  });

  it('月曆可用鍵盤操作，Esc 關閉並回到按鈕', async () => {
    setup();
    const open = screen.getByRole('button', { name: '從月曆選擇諮商日期' });
    await fireEvent.click(open);
    const picker = screen.getByRole('dialog');
    await waitFor(() => expect(document.activeElement).toHaveAttribute('data-day', '2026-12-19'));
    await fireEvent.keyDown(document.activeElement!, { key: 'ArrowRight' });
    await waitFor(() => expect(document.activeElement).toHaveAttribute('data-day', '2026-12-20'));
    await fireEvent.keyDown(document.activeElement!, { key: 'PageDown' });
    await waitFor(() => expect(document.activeElement).toHaveAttribute('data-day', '2027-01-20'));
    const escape = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true });
    document.activeElement!.dispatchEvent(escape);
    await tick();
    expect(escape.defaultPrevented).toBe(true);
    expect(picker).not.toBeInTheDocument();
    expect(document.activeElement).toBe(open);
  });

  it('民國格式時月曆標題寫民國年；「今天」選今天', async () => {
    vi.useFakeTimers({ toFake: ['Date'] });
    vi.setSystemTime(new Date(2026, 11, 22, 9, 0));
    dateDisplay.format = 'roc';
    const { onchange } = setup('');
    await fireEvent.click(screen.getByRole('button', { name: '從月曆選擇諮商日期' }));
    const picker = screen.getByRole('dialog');
    expect(within(picker).getByText('民國 115 年 12 月')).toBeInTheDocument();
    expect(picker.querySelector('[aria-current="date"]')).toHaveAttribute('data-day', '2026-12-22');
    await fireEvent.click(within(picker).getByRole('button', { name: '今天' }));
    expect(onchange).toHaveBeenLastCalledWith('2026-12-22');
  });
});
