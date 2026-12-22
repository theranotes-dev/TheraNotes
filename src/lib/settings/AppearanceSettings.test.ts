import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

import {
  display,
  setRecordText,
  setReduceMotion,
  setZoom
} from '#lib/appearance/display.svelte.ts';
import { dateDisplay } from '#lib/i18n/dateFormat.svelte.ts';
import { setLocale } from '#lib/i18n/index.svelte.ts';
import AppearanceSettings from './AppearanceSettings.svelte';

let failSave = false;
let appointments: unknown[] = [];

beforeEach(() => {
  localStorage.clear();
  setLocale('zh-TW');
  failSave = false;
  appointments = [];
  dateDisplay.format = 'iso';
  dateDisplay.weekStart = 1;
  invoke.mockReset();
  invoke.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
    if (command === 'save_format_preferences') {
      if (failSave) throw 'NOT_SIGNED_IN';
      return args.preferences;
    }
    if (command === 'list_appointments_by_date_range') return appointments;
    return null;
  });
  setZoom(1);
  setRecordText('standard');
  setReduceMotion(false);
  invoke.mockClear();
});

const pressed = (name: string | RegExp) =>
  screen.getByRole('button', { name }).getAttribute('aria-pressed');

describe('設定「外觀與語言」', () => {
  it('畫面上有畫布 A16 的項目，主題還沒放', () => {
    render(AppearanceSettings);
    expect(screen.getByRole('heading', { name: '文字與縮放' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: '語言與格式' })).toBeInTheDocument();
    expect(screen.getByText('亦可按住 Ctrl 並捲動滑鼠滾輪。')).toBeInTheDocument();
    expect(screen.getByText('僅影響諮商紀錄的閱讀與撰寫區。')).toBeInTheDocument();
    expect(screen.queryByText('主題')).not.toBeInTheDocument();
    expect(screen.getByRole('group', { name: '介面語言' })).toBeInTheDocument();
    expect(pressed('繁體中文')).toBe('true');
    expect(pressed('100%')).toBe('true');
    expect(pressed('標準')).toBe('true');
  });

  it('改介面語言立即套用並記在這台電腦，日期格式不變', async () => {
    render(AppearanceSettings);
    const format = dateDisplay.format;
    await fireEvent.click(screen.getByRole('button', { name: 'English' }));
    expect(screen.getByRole('group', { name: 'Interface language' })).toBeInTheDocument();
    expect(pressed('English')).toBe('true');
    expect(document.documentElement.lang).toBe('en');
    expect(localStorage.getItem('theranotes.locale')).toBe('en');
    expect(dateDisplay.format).toBe(format);

    await fireEvent.click(screen.getByRole('button', { name: '繁體中文' }));
    expect(screen.getByRole('group', { name: '介面語言' })).toBeInTheDocument();
  });

  it('改縮放立即套用並記在這台電腦', async () => {
    render(AppearanceSettings);
    await fireEvent.click(screen.getByRole('button', { name: '125%' }));
    expect(invoke).toHaveBeenCalledWith('set_interface_zoom', { scale: 1.25 });
    expect(localStorage.getItem('app-zoom-level')).toBe('1.25');
    expect(pressed('125%')).toBe('true');
    expect(pressed('100%')).toBe('false');
  });

  it('紀錄字級與減少動態效果', async () => {
    render(AppearanceSettings);
    await fireEvent.click(screen.getByRole('button', { name: '較大' }));
    expect(display.recordText).toBe('large');
    expect(document.documentElement.dataset.recordText).toBe('large');

    const motion = screen.getByRole('checkbox', { name: /減少動態效果/ });
    await fireEvent.click(motion);
    expect(document.documentElement.dataset.motion).toBe('reduce');
    expect(localStorage.getItem('theranotes.reduceMotion')).toBe('1');
  });

  it('日期格式用今天的日期示範，選了就存進資料庫', async () => {
    vi.useFakeTimers({ toFake: ['Date'] });
    vi.setSystemTime(new Date(2026, 11, 19, 9, 0));
    try {
      render(AppearanceSettings);
      expect(pressed('2026-12-19')).toBe('true');
      await fireEvent.click(screen.getByRole('button', { name: '115/12/19' }));
      expect(invoke).toHaveBeenCalledWith('save_format_preferences', {
        preferences: { dateFormat: 'roc', weekStart: 'monday' }
      });
      await waitFor(() => expect(dateDisplay.format).toBe('roc'));
      expect(pressed('115/12/19')).toBe('true');
    } finally {
      vi.useRealTimers();
    }
  });

  it('每週起始日預設週一，選週日就存進資料庫', async () => {
    render(AppearanceSettings);
    expect(screen.getByText('每週起始日')).toBeInTheDocument();
    expect(pressed('週一')).toBe('true');
    await fireEvent.click(screen.getByRole('button', { name: '週日' }));
    expect(invoke).toHaveBeenCalledWith('save_format_preferences', {
      preferences: { dateFormat: 'iso', weekStart: 'sunday' }
    });
    await waitFor(() => expect(dateDisplay.weekStart).toBe(0));
    expect(pressed('週日')).toBe('true');
    // 沒有跨過週日的改期就不提醒
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('list_appointments_by_date_range', expect.anything())
    );
    expect(screen.queryByText(/筆改期需要確認/)).not.toBeInTheDocument();
  });

  it('換起始日時，有改到週日或從週日改出的改期就提醒到行事曆確認', async () => {
    appointments = [
      {
        id: 1,
        case_id: 1,
        appointment_date: '2026-12-20',
        appointment_time: '10:00',
        duration: 50,
        status: 'scheduled',
        is_from_recurring: true,
        notes: '調整時間：從週3 13:00 調整至週7 10:00'
      },
      {
        id: 2,
        case_id: 2,
        appointment_date: '2026-12-17',
        appointment_time: '10:00',
        duration: 50,
        status: 'scheduled',
        is_from_recurring: true,
        notes: '調整時間：從週2 13:00 調整至週4 10:00'
      }
    ];
    render(AppearanceSettings);
    await fireEvent.click(screen.getByRole('button', { name: '週日' }));
    expect(await screen.findByText('有 1 筆改期需要確認')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '開啟行事曆' })).toBeInTheDocument();
  });

  it('存不了時說明原因，格式維持原本的', async () => {
    failSave = true;
    render(AppearanceSettings);
    await fireEvent.click(screen.getByRole('button', { name: /\d{4}\/\d{2}\/\d{2}/ }));
    expect(await screen.findByText('資料庫已關閉，請重新登入。')).toBeInTheDocument();
    expect(dateDisplay.format).toBe('iso');
  });
});
