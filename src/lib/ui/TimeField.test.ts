import { fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import TimeField from './TimeField.svelte';

afterEach(() => vi.restoreAllMocks());

const onMac = () =>
  vi
    .spyOn(navigator, 'userAgent', 'get')
    .mockReturnValue('Mozilla/5.0 (Macintosh) AppleWebKit/605.1.15 (KHTML, like Gecko)');

function setup(props: { value?: string; error?: string } = {}, target?: HTMLElement) {
  const onedit = vi.fn();
  const view = render(TimeField, {
    props: { label: '開始', onedit, ...props },
    ...(target ? { target } : {})
  });
  return { onedit, ...view };
}

it('Windows 使用內建的時間欄位', async () => {
  const { onedit } = setup({ value: '14:00', error: '請填寫時間。' });
  const input = screen.getByLabelText('開始') as HTMLInputElement;
  expect(input).toHaveAttribute('type', 'time');
  expect(input).toHaveValue('14:00');
  expect(input).toBeInvalid();
  expect(input).toHaveAccessibleDescription('請填寫時間。');
  await fireEvent.input(input, { target: { value: '15:30' } });
  expect(onedit).toHaveBeenLastCalledWith('15:30');
});

describe('Mac 的時間欄位', () => {
  beforeEach(() => void onMac());

  const cell = (name: '時' | '分') => screen.getByRole('spinbutton', { name });
  /** 在目前有焦點的那一格依序按鍵，與實際打字相同 */
  async function press(...keys: string[]) {
    for (const key of keys) {
      const code = /^\d$/.test(key) ? `Digit${key}` : '';
      await fireEvent.keyDown(document.activeElement!, { key, code });
    }
  }
  const shown = () => screen.getByRole('group', { name: '開始' }).textContent?.replace(/\s/g, '');

  it('連續打 1550 是 15:50，打滿自動換到「分」', async () => {
    const { onedit } = setup({ value: '16:00' });
    expect(shown()).toBe('16:00');
    cell('時').focus();
    await press('1', '5');
    expect(cell('分')).toHaveFocus();
    await press('5', '0');
    expect(shown()).toBe('15:50');
    expect(onedit).toHaveBeenLastCalledWith('15:50');
    expect(cell('時')).toHaveAttribute('aria-valuenow', '15');
  });

  it('同一瞬間按下的數字也依序處理', () => {
    const { onedit } = setup({ value: '16:00' });
    cell('時').focus();
    // 不等畫面更新就送出下一個
    for (const digit of '1550') {
      document.activeElement!.dispatchEvent(
        new KeyboardEvent('keydown', { key: digit, code: `Digit${digit}`, bubbles: true })
      );
    }
    expect(onedit).toHaveBeenLastCalledWith('15:50');
  });

  it('輸入法是注音時也可以打數字；冒號與左右鍵換格', async () => {
    const { onedit } = setup();
    expect(shown()).toBe('--:--');
    cell('時').focus();
    await fireEvent.keyDown(cell('時'), { key: 'ㄅ', code: 'Digit1' });
    await press(':');
    expect(cell('分')).toHaveFocus();
    await fireEvent.keyDown(cell('分'), { key: 'ˇ', code: 'Digit3' });
    expect(onedit).toHaveBeenLastCalledWith('01:03');
    await press('ArrowLeft');
    expect(cell('時')).toHaveFocus();
  });

  it('Backspace 清空；與 Ctrl 一起按的數字不算', async () => {
    const { onedit } = setup({ value: '14:00' });
    cell('時').focus();
    await fireEvent.keyDown(cell('時'), { key: '1', code: 'Digit1', metaKey: true });
    expect(onedit).not.toHaveBeenCalled();
    await press('Backspace');
    expect(onedit).toHaveBeenLastCalledWith('');
    expect(shown()).toBe('--:--');
    // 沒填時只有一個 Tab 停留點
    expect(cell('分')).toHaveAttribute('tabindex', '-1');
  });

  it('按欄位名稱或框內的空白處都能開始修改；外部改了時間就跟著顯示', async () => {
    const { rerender } = setup({ value: '14:00' });
    await fireEvent.click(screen.getByText('開始'));
    expect(cell('時')).toHaveFocus();
    await rerender({ value: '09:30' });
    expect(shown()).toBe('09:30');
    await rerender({ value: '' });
    expect(shown()).toBe('--:--');
  });

  it('按 Enter 等於按下送出按鈕，按鈕停用時沒有作用', async () => {
    const form = document.createElement('form');
    const button = document.createElement('button');
    button.type = 'submit';
    const submit = vi.fn((event: Event) => event.preventDefault());
    form.addEventListener('submit', submit);
    document.body.append(form);
    try {
      setup({ value: '14:00' }, form);
      form.append(button);
      cell('時').focus();
      await press('Enter');
      expect(submit).toHaveBeenCalledOnce();
      button.disabled = true;
      await press('Enter');
      expect(submit).toHaveBeenCalledOnce();
    } finally {
      form.remove();
    }
  });
});
