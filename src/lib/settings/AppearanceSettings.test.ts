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
import AppearanceSettings from './AppearanceSettings.svelte';

let failSave = false;

beforeEach(() => {
  localStorage.clear();
  failSave = false;
  dateDisplay.format = 'iso';
  invoke.mockReset();
  invoke.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
    if (command === 'save_format_preferences') {
      if (failSave) throw '資料庫未連接或未解鎖';
      return args.preferences;
    }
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
  it('畫面上有畫布 A16 的項目，主題與介面語言還沒放', () => {
    render(AppearanceSettings);
    expect(screen.getByRole('heading', { name: '文字與縮放' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: '語言與格式' })).toBeInTheDocument();
    expect(screen.getByText('亦可按住 Ctrl 並捲動滑鼠滾輪。')).toBeInTheDocument();
    expect(screen.getByText('僅影響諮商紀錄的閱讀與撰寫區。')).toBeInTheDocument();
    expect(screen.queryByText('主題')).not.toBeInTheDocument();
    expect(screen.queryByText('介面語言')).not.toBeInTheDocument();
    expect(pressed('100%')).toBe('true');
    expect(pressed('標準')).toBe('true');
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
        preferences: { dateFormat: 'roc' }
      });
      await waitFor(() => expect(dateDisplay.format).toBe('roc'));
      expect(pressed('115/12/19')).toBe('true');
    } finally {
      vi.useRealTimers();
    }
  });

  it('存不了時說明原因，格式維持原本的', async () => {
    failSave = true;
    render(AppearanceSettings);
    await fireEvent.click(screen.getByRole('button', { name: /\d{4}\/\d{2}\/\d{2}/ }));
    expect(await screen.findByText('資料庫未連接或未解鎖')).toBeInTheDocument();
    expect(dateDisplay.format).toBe('iso');
  });
});
