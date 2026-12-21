import { fireEvent, render, screen } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ save: vi.fn() }));

import ChangePasswordDialog from './ChangePasswordDialog.svelte';

const NEW_CODE = 'NEWC-ODE2-3456-789A-BCDE-FGHJ';

beforeEach(() => {
  invoke.mockReset();
  invoke.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
    if (command === 'change_database_password') {
      if (args.oldPassword !== 'current') throw 'WRONG_PASSWORD';
      return NEW_CODE;
    }
    return null;
  });
});

async function fill(current: string, next: string, confirm: string) {
  await fireEvent.input(screen.getByLabelText('目前的密碼'), { target: { value: current } });
  await fireEvent.input(screen.getByLabelText('新密碼'), { target: { value: next } });
  await fireEvent.input(screen.getByLabelText('確認新密碼'), { target: { value: confirm } });
  await fireEvent.click(screen.getByRole('button', { name: '修改密碼' }));
}

describe('修改密碼', () => {
  it('新密碼與目前的相同或太短時不送出', async () => {
    render(ChangePasswordDialog, { open: true, path: '/data/TheraNotes.tndb' });
    await fill('current', 'current', 'current');

    expect(await screen.findByRole('alert')).toHaveTextContent(
      '密碼至少 4 個字元，且不可與目前的密碼相同。'
    );
    expect(invoke).not.toHaveBeenCalled();
  });

  it('目前的密碼不正確時在該欄位說明', async () => {
    render(ChangePasswordDialog, { open: true, path: '/data/TheraNotes.tndb' });
    await fill('wrong', 'brand-new', 'brand-new');

    expect(await screen.findByRole('alert')).toHaveTextContent('目前的密碼不正確。');
  });

  it('修改後顯示新的還原碼，勾選已保存才能完成', async () => {
    const onchanged = vi.fn();
    render(ChangePasswordDialog, { open: true, path: '/data/TheraNotes.tndb', onchanged });
    await fill('current', 'brand-new', 'brand-new');

    expect(await screen.findAllByText(NEW_CODE)).toHaveLength(2);
    expect(onchanged).toHaveBeenCalledTimes(1);
    expect(screen.getAllByText(/更新於 \d{4}-\d{2}-\d{2}/).length).toBeGreaterThan(0);

    const done = screen.getByRole('button', { name: '完成' });
    expect(done).toBeDisabled();
    await fireEvent.click(screen.getByLabelText('已將還原碼保存於安全的地方'));
    expect(done).toBeEnabled();
  });
});
