import { writable } from 'svelte/store';

/**
 * 這個 store 用來追蹤使用者是否已經成功解鎖資料庫。
 * 初始值為 false，代表 App 啟動時是未認證狀態。
 */
export const isAuthenticated = writable(false);
