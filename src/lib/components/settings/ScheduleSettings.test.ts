import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { tick } from 'svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

import { schedulePreferences } from '#lib/preferences.svelte.ts';
import ScheduleSettings from './ScheduleSettings.svelte';

let stored: { pendingDays: number; sessionMinutes: number };

beforeEach(() => {
  stored = { pendingDays: 14, sessionMinutes: 50 };
  Object.assign(schedulePreferences, stored);
  invoke.mockReset();
  invoke.mockImplementation(async (command: string, args: Record<string, number> = {}) => {
    if (command === 'save_schedule_preferences') {
      stored = { pendingDays: args.pendingDays, sessionMinutes: args.sessionMinutes };
    }
    return stored;
  });
});

/** 畫面開啟時會先讀取一次設定，等它完成再操作 */
async function renderReady() {
  render(ScheduleSettings);
  await waitFor(() => expect(invoke).toHaveBeenCalledWith('get_schedule_preferences'));
  await tick();
}

const minutesField = () => screen.getByLabelText('每次晤談的預設長度（分鐘）');
const daysField = () => screen.getByLabelText('待補紀錄的範圍（天）');
const saveButton = () => screen.getByRole('button', { name: '儲存' });

describe('晤談與紀錄設定', () => {
  it('顯示目前的值，預設是 50 分鐘與 14 天，未變更時不能儲存', async () => {
    await renderReady();
    expect(minutesField()).toHaveValue('50');
    expect(daysField()).toHaveValue('14');
    expect(saveButton()).toBeDisabled();
  });

  it('修改後儲存，其他畫面讀到的設定跟著更新', async () => {
    await renderReady();
    await fireEvent.input(minutesField(), { target: { value: '60' } });
    await fireEvent.input(daysField(), { target: { value: '7' } });
    await fireEvent.click(saveButton());

    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('save_schedule_preferences', {
        sessionMinutes: 60,
        pendingDays: 7
      })
    );
    await waitFor(() => expect(schedulePreferences.sessionMinutes).toBe(60));
    expect(schedulePreferences.pendingDays).toBe(7);
    expect(saveButton()).toBeDisabled();
  });

  it('超出範圍或不是整數時說明範圍，且不能儲存', async () => {
    await renderReady();
    await fireEvent.input(minutesField(), { target: { value: '5' } });
    expect(screen.getByRole('alert')).toHaveTextContent('請輸入 10 至 240 之間的整數。');
    expect(saveButton()).toBeDisabled();

    await fireEvent.input(minutesField(), { target: { value: '50' } });
    await fireEvent.input(daysField(), { target: { value: '1.5' } });
    expect(screen.getByRole('alert')).toHaveTextContent('請輸入 0 至 90 之間的整數。');
    expect(saveButton()).toBeDisabled();
  });
});
