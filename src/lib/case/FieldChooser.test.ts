import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock('$app/navigation', () => ({ goto: vi.fn() }));

import { toasts } from '#lib/ui/toast.svelte.ts';
import FieldChooser from './FieldChooser.svelte';

let choices: Record<string, boolean>;
const saved = () =>
  invoke.mock.calls.filter((call) => call[0] === 'save_case_field_choices').map((call) => call[1]);

beforeEach(() => {
  choices = { case_manager: true };
  toasts.length = 0;
  invoke.mockReset();
  invoke.mockImplementation(async (command: string, args: Record<string, never> = {}) => {
    switch (command) {
      case 'get_field_visibility_settings':
        return { show_phone: true, show_case_manager: false, show_department: false };
      case 'list_case_field_choices':
        return choices;
      case 'save_case_field_choices':
        choices = args.choices;
        return null;
      case 'get_case_details':
        return { id: 1, name: '測試甲', phone: '0912', department: '心理系' };
      case 'list_case_attachments':
        return [];
      default:
        return null;
    }
  });
});

async function open() {
  render(FieldChooser, { open: true, caseId: 1, name: '測試甲' });
  const dialog = await screen.findByRole('dialog', { name: '調整測試甲的欄位' });
  await within(dialog).findByRole('group', { name: '聯絡方式' });
  return dialog;
}

describe('調整欄位', () => {
  it('必填的不能取消；與預設不同的標出；沒顯示卻有內容的標「已填寫」', async () => {
    const dialog = await open();
    expect(within(dialog).getByRole('checkbox', { name: '個案代號（必填）' })).toBeDisabled();
    const manager = within(dialog).getByRole('checkbox', { name: /個管/ });
    expect(manager).toBeChecked();
    expect(manager).toHaveAccessibleName('個管 與預設不同');
    const department = within(dialog).getByRole('checkbox', { name: /系級/ });
    expect(department).not.toBeChecked();
    expect(department).toHaveAccessibleName('系級 已填寫');
  });

  it('只存與預設不同的選擇，並可復原', async () => {
    const dialog = await open();
    const contact = within(dialog).getByRole('group', { name: '聯絡方式' });
    await fireEvent.click(within(contact).getByRole('checkbox', { name: '電話' }));
    await fireEvent.click(within(dialog).getByRole('button', { name: '儲存' }));
    await waitFor(() => expect(toasts.at(-1)?.message).toBe('已調整測試甲的欄位'));
    expect(saved()).toEqual([{ caseId: 1, choices: { phone: false, case_manager: true } }]);
    await toasts.at(-1)?.action?.run();
    expect(saved().at(-1)).toEqual({ caseId: 1, choices: { case_manager: true } });
  });

  it('恢復預設後儲存，清掉這位個案的調整', async () => {
    const dialog = await open();
    await fireEvent.click(within(dialog).getByRole('button', { name: '恢復預設' }));
    expect(within(dialog).getByRole('checkbox', { name: '個管' })).not.toBeChecked();
    expect(within(dialog).getByRole('button', { name: '恢復預設' })).toBeDisabled();
    await fireEvent.click(within(dialog).getByRole('button', { name: '儲存' }));
    await waitFor(() => expect(saved()).toEqual([{ caseId: 1, choices: {} }]));
  });

  it('沒有改就不寫入', async () => {
    const dialog = await open();
    await fireEvent.click(within(dialog).getByRole('button', { name: '儲存' }));
    expect(saved()).toEqual([]);
    expect(toasts).toHaveLength(0);
  });
});
