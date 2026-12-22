import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { tick } from 'svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
const openDialog = vi.fn();
const relaunch = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock('@tauri-apps/plugin-dialog', () => ({
  open: (...args: unknown[]) => openDialog(...args)
}));
vi.mock('@tauri-apps/plugin-process', () => ({ relaunch: () => relaunch() }));

import {
  generalPreferences,
  schedulePreferences,
  type GeneralPreferences
} from '#lib/preferences.svelte.ts';
import GeneralSettings from './GeneralSettings.svelte';

const DB = '/home/test/TheraNotes/TheraNotes.tndb';

let general: GeneralPreferences;
let schedule: { pendingDays: number; sessionMinutes: number };
let failSave = false;
let folderHasDatabase: string | null = null;

beforeEach(() => {
  general = { startPage: 'today', showHideButton: true, hideHours: 12, hideForever: false };
  schedule = { pendingDays: 14, sessionMinutes: 50 };
  Object.assign(generalPreferences, general);
  Object.assign(schedulePreferences, schedule);
  failSave = false;
  folderHasDatabase = null;
  openDialog.mockReset();
  relaunch.mockReset();
  invoke.mockReset();
  invoke.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
    switch (command) {
      case 'get_general_preferences':
        return general;
      case 'save_general_preferences':
        if (failSave) throw '資料庫未連接或未解鎖';
        general = { ...(args.preferences as GeneralPreferences) };
        return general;
      case 'get_schedule_preferences':
        return schedule;
      case 'save_schedule_preferences':
        schedule = {
          pendingDays: args.pendingDays as number,
          sessionMinutes: args.sessionMinutes as number
        };
        return schedule;
      case 'database_location':
        return { path: DB, exists: true, recoveryAvailable: true };
      case 'database_in_folder':
        return folderHasDatabase;
      default:
        return null;
    }
  });
});

async function renderReady() {
  render(GeneralSettings);
  await screen.findAllByText(DB);
  await tick();
}

describe('設定：一般', () => {
  it('顯示目前的設定', async () => {
    await renderReady();
    expect(screen.getByRole('button', { name: '今日' })).toHaveAttribute('aria-pressed', 'true');
    expect(
      screen.getByRole('checkbox', { name: '於「今日」的待補紀錄顯示「隱藏」按鈕' })
    ).toBeChecked();
    expect(screen.getByRole('radio', { name: '隱藏' })).toBeChecked();
    expect(screen.getByRole('textbox', { name: '小時數' })).toHaveValue('12');
    expect(screen.getByLabelText('每次晤談的預設長度')).toHaveValue('50');
    expect(screen.getByLabelText('待補紀錄的範圍')).toHaveValue('14');
  });

  it('選了就存：開啟程式後顯示上次離開的畫面', async () => {
    await renderReady();
    await fireEvent.click(screen.getByRole('button', { name: '上次離開的畫面' }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('save_general_preferences', {
        preferences: { ...general, startPage: 'last' }
      })
    );
    expect(screen.getByRole('button', { name: '上次離開的畫面' })).toHaveAttribute(
      'aria-pressed',
      'true'
    );
  });

  it('不顯示「隱藏」按鈕時，隱藏方式不能選', async () => {
    await renderReady();
    await fireEvent.click(
      screen.getByRole('checkbox', { name: '於「今日」的待補紀錄顯示「隱藏」按鈕' })
    );
    await waitFor(() => expect(generalPreferences.showHideButton).toBe(false));
    expect(screen.getByRole('radio', { name: '永久隱藏' })).toBeDisabled();
    expect(screen.getByRole('textbox', { name: '小時數' })).toBeDisabled();
  });

  it('隱藏的小時數離開欄位時才存，超出範圍時說明且不存', async () => {
    await renderReady();
    const hours = screen.getByRole('textbox', { name: '小時數' });
    await fireEvent.input(hours, { target: { value: '200' } });
    expect(screen.getByText('請輸入 1 至 168 之間的整數。')).toBeInTheDocument();
    await fireEvent.change(hours);
    expect(invoke).not.toHaveBeenCalledWith('save_general_preferences', expect.anything());

    await fireEvent.input(hours, { target: { value: '24' } });
    await fireEvent.change(hours);
    await waitFor(() => expect(generalPreferences.hideHours).toBe(24));
    expect(screen.queryByText('請輸入 1 至 168 之間的整數。')).not.toBeInTheDocument();

    await fireEvent.click(screen.getByRole('radio', { name: '永久隱藏' }));
    await waitFor(() => expect(generalPreferences.hideForever).toBe(true));
  });

  it('晤談長度與待補範圍', async () => {
    await renderReady();
    const minutes = screen.getByLabelText('每次晤談的預設長度');
    await fireEvent.input(minutes, { target: { value: '5' } });
    expect(screen.getByText('請輸入 10 至 240 之間的整數。')).toBeInTheDocument();
    await fireEvent.input(minutes, { target: { value: '60' } });
    await fireEvent.change(minutes);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('save_schedule_preferences', {
        pendingDays: 14,
        sessionMinutes: 60
      })
    );
    const days = screen.getByLabelText('待補紀錄的範圍');
    await fireEvent.input(days, { target: { value: '0' } });
    await fireEvent.change(days);
    await waitFor(() => expect(schedulePreferences.pendingDays).toBe(0));
  });

  it('存不了時說明原因，勾選框回到原本的設定', async () => {
    await renderReady();
    failSave = true;
    const toggle = screen.getByRole('checkbox', {
      name: '於「今日」的待補紀錄顯示「隱藏」按鈕'
    });
    await fireEvent.click(toggle);
    expect(await screen.findByText('無法儲存設定')).toBeInTheDocument();
    expect(toggle).toBeChecked();
    expect(generalPreferences.showHideButton).toBe(true);
  });

  it('開始導覽', async () => {
    const { tourStore } = await import('#lib/stores/tourStore.ts');
    const start = vi.spyOn(tourStore, 'startTour');
    await renderReady();
    await fireEvent.click(screen.getByRole('button', { name: '開始導覽' }));
    expect(start).toHaveBeenCalled();
  });
});

describe('變更資料庫位置', () => {
  async function openMove() {
    await renderReady();
    await fireEvent.click(screen.getByRole('button', { name: '變更位置' }));
    return screen.getByRole('dialog', { name: '變更資料庫位置' });
  }

  it('沒有選資料夾或選了目前的資料夾時說明', async () => {
    const dialog = await openMove();
    expect(within(dialog).getByText(DB)).toBeInTheDocument();
    await fireEvent.click(within(dialog).getByRole('button', { name: '變更並重新啟動' }));
    expect(within(dialog).getByText('請選擇新的資料夾。')).toBeInTheDocument();

    await fireEvent.input(within(dialog).getByLabelText('新的資料夾'), {
      target: { value: '/home/test/TheraNotes/' }
    });
    await fireEvent.click(within(dialog).getByRole('button', { name: '變更並重新啟動' }));
    expect(within(dialog).getByText('新的資料夾與目前位置相同。')).toBeInTheDocument();
    expect(invoke).not.toHaveBeenCalledWith('set_custom_db_dir', expect.anything());
  });

  it('瀏覽選了資料夾後複製過去並重新啟動', async () => {
    openDialog.mockResolvedValue('/media/usb/TheraNotes');
    const dialog = await openMove();
    await fireEvent.click(within(dialog).getByRole('button', { name: '瀏覽' }));
    expect(openDialog).toHaveBeenCalledWith({
      directory: true,
      multiple: false,
      defaultPath: '/home/test/TheraNotes'
    });
    await waitFor(() =>
      expect(within(dialog).getByLabelText('新的資料夾')).toHaveValue('/media/usb/TheraNotes')
    );
    expect(
      within(dialog).getByRole('checkbox', { name: '將現有資料庫複製至新位置' })
    ).toBeChecked();
    await fireEvent.click(within(dialog).getByRole('button', { name: '變更並重新啟動' }));

    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('set_custom_db_dir', {
        newDir: '/media/usb/TheraNotes',
        moveExisting: true
      })
    );
    await waitFor(() => expect(relaunch).toHaveBeenCalled());
  });

  it('新資料夾已有資料庫時說明會改用它，不複製', async () => {
    folderHasDatabase = '/media/usb/TheraNotes/TheraNotes.tndb';
    openDialog.mockResolvedValue('/media/usb/TheraNotes');
    const dialog = await openMove();
    await fireEvent.click(within(dialog).getByRole('button', { name: '瀏覽' }));
    expect(
      await within(dialog).findByText(
        '此資料夾已有資料庫，變更後將改用該資料庫，目前的資料庫不會複製過去。'
      )
    ).toBeInTheDocument();
    expect(within(dialog).queryByRole('checkbox')).not.toBeInTheDocument();
    await fireEvent.click(within(dialog).getByRole('button', { name: '變更並重新啟動' }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('set_custom_db_dir', {
        newDir: '/media/usb/TheraNotes',
        moveExisting: false
      })
    );
  });

  it('輸入路徑後直接送出，也會先說明那裡已有資料庫', async () => {
    folderHasDatabase = '/media/usb/TheraNotes.tndb';
    const dialog = await openMove();
    await fireEvent.input(within(dialog).getByLabelText('新的資料夾'), {
      target: { value: '/media/usb' }
    });
    const submit = within(dialog).getByRole('button', { name: '變更並重新啟動' });
    await fireEvent.click(submit);
    expect(
      await within(dialog).findByText(
        '此資料夾已有資料庫，變更後將改用該資料庫，目前的資料庫不會複製過去。'
      )
    ).toBeInTheDocument();
    expect(invoke).not.toHaveBeenCalledWith('set_custom_db_dir', expect.anything());

    await fireEvent.click(submit);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('set_custom_db_dir', {
        newDir: '/media/usb',
        moveExisting: false
      })
    );
  });

  it('變更失敗時說明原因，不重新啟動', async () => {
    invoke.mockImplementation(async (command: string) => {
      if (command === 'database_location') return { path: DB };
      if (command === 'set_custom_db_dir') throw '複製資料庫檔案失敗: 磁碟已滿';
      if (command === 'get_general_preferences') return general;
      if (command === 'get_schedule_preferences') return schedule;
      return null;
    });
    const dialog = await openMove();
    await fireEvent.input(within(dialog).getByLabelText('新的資料夾'), {
      target: { value: '/media/usb' }
    });
    await fireEvent.click(within(dialog).getByRole('button', { name: '變更並重新啟動' }));
    expect(await within(dialog).findByText('無法變更資料庫位置')).toBeInTheDocument();
    expect(within(dialog).getByText('複製資料庫檔案失敗: 磁碟已滿')).toBeInTheDocument();
    expect(relaunch).not.toHaveBeenCalled();
  });
});
