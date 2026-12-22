// 這台電腦的顯示設定（設定頁「外觀與語言」）：介面縮放、紀錄內文字級、減少動態效果。
// 存在 localStorage，登入前的畫面也套用；不跟著資料庫走，因為合適的大小依螢幕與使用的人而定。
// 樣式在 appearance.css，由 <html> 上的 data-record-text、data-motion 切換。

import { invoke } from '@tauri-apps/api/core';

/** 介面縮放的級距（畫布 A16），Ctrl 加滑鼠滾輪也在這幾級之間切換 */
export const ZOOM_LEVELS = [0.9, 1, 1.1, 1.25, 1.5] as const;
export type ZoomLevel = (typeof ZOOM_LEVELS)[number];

/** 紀錄內文字級：標準、較大、最大 */
export const RECORD_TEXT_SIZES = ['standard', 'large', 'largest'] as const;
export type RecordTextSize = (typeof RECORD_TEXT_SIZES)[number];

const STORAGE = {
  /** 1.x 起沿用的鍵，舊版的縮放比例會換成最接近的級距 */
  zoom: 'app-zoom-level',
  recordText: 'theranotes.recordText',
  reduceMotion: 'theranotes.reduceMotion'
} as const;

export const display = $state<{
  zoom: ZoomLevel;
  recordText: RecordTextSize;
  reduceMotion: boolean;
}>({ zoom: 1, recordText: 'standard', reduceMotion: false });

/** 最接近的縮放級距；無法辨識時是 100% */
export function nearestZoom(value: number): ZoomLevel {
  if (!Number.isFinite(value)) return 1;
  return ZOOM_LEVELS.reduce((best, level) =>
    Math.abs(level - value) < Math.abs(best - value) ? level : best
  );
}

function read(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function write(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch (error) {
    console.error('儲存顯示設定失敗:', error);
  }
}

/** 目前實際套用的縮放；1 表示沒有縮放 */
let appliedZoom = 1;

/**
 * 套用縮放。先用 webview 本身的縮放（座標、滑鼠位置與彈出選單才會一致）；
 * 系統不支援（macOS 11 以前）時改用 1.x 的 CSS 縮放。
 */
async function applyZoom(level: number) {
  if (level === appliedZoom) return;
  appliedZoom = level;
  const root = document.documentElement;
  try {
    await invoke('set_interface_zoom', { scale: level });
    root.style.removeProperty('zoom');
  } catch (error) {
    console.warn('改用 CSS 縮放:', error);
    root.style.setProperty('zoom', String(level));
  }
}

function applyRecordText(size: RecordTextSize) {
  if (size === 'standard') delete document.documentElement.dataset.recordText;
  else document.documentElement.dataset.recordText = size;
}

function applyMotion(reduce: boolean) {
  if (reduce) document.documentElement.dataset.motion = 'reduce';
  else delete document.documentElement.dataset.motion;
}

/** 程式開啟時讀取並套用（登入前就要套用） */
export function loadDisplay() {
  const zoom = read(STORAGE.zoom);
  display.zoom = zoom === null ? 1 : nearestZoom(Number.parseFloat(zoom));
  const recordText = read(STORAGE.recordText);
  display.recordText = (RECORD_TEXT_SIZES as readonly string[]).includes(recordText ?? '')
    ? (recordText as RecordTextSize)
    : 'standard';
  display.reduceMotion = read(STORAGE.reduceMotion) === '1';
  void applyZoom(display.zoom);
  applyRecordText(display.recordText);
  applyMotion(display.reduceMotion);
}

export function setZoom(level: ZoomLevel) {
  display.zoom = level;
  write(STORAGE.zoom, String(level));
  void applyZoom(level);
}

/** Ctrl 加滑鼠滾輪：往上一級或往下一級，到頭就停 */
export function stepZoom(direction: 1 | -1) {
  const index = ZOOM_LEVELS.indexOf(display.zoom) + direction;
  if (index >= 0 && index < ZOOM_LEVELS.length) setZoom(ZOOM_LEVELS[index]);
}

export function setRecordText(size: RecordTextSize) {
  display.recordText = size;
  write(STORAGE.recordText, size);
  applyRecordText(size);
}

export function setReduceMotion(reduce: boolean) {
  display.reduceMotion = reduce;
  write(STORAGE.reduceMotion, reduce ? '1' : '0');
  applyMotion(reduce);
}

/** 程式捲動畫面時用的效果：開了減少動態效果（本程式或系統的設定）就直接跳過去 */
export function scrollBehavior(): ScrollBehavior {
  const systemReduce =
    typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
  return display.reduceMotion || systemReduce ? 'auto' : 'smooth';
}
