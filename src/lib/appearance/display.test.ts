import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

import {
  display,
  loadDisplay,
  nearestZoom,
  scrollBehavior,
  setRecordText,
  setReduceMotion,
  setZoom,
  stepZoom
} from './display.svelte.ts';

const root = document.documentElement;
const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

beforeEach(async () => {
  localStorage.clear();
  invoke.mockReset();
  invoke.mockResolvedValue(null);
  // 回到 100%、標準字級、不減少動態效果
  setZoom(1);
  setRecordText('standard');
  setReduceMotion(false);
  await flush();
  root.style.removeProperty('zoom');
  invoke.mockClear();
  localStorage.clear();
});

describe('介面縮放', () => {
  it('舊版存的比例換成最接近的級距', () => {
    expect(nearestZoom(1.2)).toBe(1.25);
    expect(nearestZoom(0.5)).toBe(0.9);
    expect(nearestZoom(2)).toBe(1.5);
    expect(nearestZoom(1.04)).toBe(1);
    expect(nearestZoom(Number.NaN)).toBe(1);
  });

  it('開啟程式時讀取 1.x 留下的設定並用 webview 縮放套用', async () => {
    localStorage.setItem('app-zoom-level', '1.2000000000000002');
    loadDisplay();
    await flush();
    expect(display.zoom).toBe(1.25);
    expect(invoke).toHaveBeenCalledWith('set_interface_zoom', { scale: 1.25 });
    expect(root.style.getPropertyValue('zoom')).toBe('');
  });

  it('沒有設定過時維持 100%，不呼叫縮放', async () => {
    loadDisplay();
    await flush();
    expect(display.zoom).toBe(1);
    expect(invoke).not.toHaveBeenCalled();
  });

  it('系統不支援 webview 縮放時改用 CSS 縮放', async () => {
    invoke.mockRejectedValue('unsupported');
    setZoom(1.1);
    await flush();
    expect(root.style.getPropertyValue('zoom')).toBe('1.1');
    expect(localStorage.getItem('app-zoom-level')).toBe('1.1');
  });

  it('Ctrl 加滾輪一次一級，到頭就停', () => {
    stepZoom(1);
    expect(display.zoom).toBe(1.1);
    stepZoom(1);
    stepZoom(1);
    stepZoom(1);
    expect(display.zoom).toBe(1.5);
    setZoom(0.9);
    stepZoom(-1);
    expect(display.zoom).toBe(0.9);
  });
});

describe('紀錄字級與動態效果', () => {
  it('切換 html 上的標記並記在這台電腦', () => {
    setRecordText('largest');
    expect(root.dataset.recordText).toBe('largest');
    expect(localStorage.getItem('theranotes.recordText')).toBe('largest');
    setRecordText('standard');
    expect(root.dataset.recordText).toBeUndefined();

    setReduceMotion(true);
    expect(root.dataset.motion).toBe('reduce');
    expect(scrollBehavior()).toBe('auto');
    setReduceMotion(false);
    expect(root.dataset.motion).toBeUndefined();
    expect(localStorage.getItem('theranotes.reduceMotion')).toBe('0');
  });

  it('開啟程式時套用存下的設定，無法辨識的值用預設', () => {
    localStorage.setItem('theranotes.recordText', 'large');
    localStorage.setItem('theranotes.reduceMotion', '1');
    loadDisplay();
    expect(display.recordText).toBe('large');
    expect(root.dataset.recordText).toBe('large');
    expect(root.dataset.motion).toBe('reduce');

    localStorage.setItem('theranotes.recordText', 'huge');
    localStorage.setItem('theranotes.reduceMotion', 'yes');
    loadDisplay();
    expect(display.recordText).toBe('standard');
    expect(display.reduceMotion).toBe(false);
  });
});
