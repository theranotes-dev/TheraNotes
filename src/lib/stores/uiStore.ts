import { writable } from 'svelte/store';
import { invoke } from '@tauri-apps/api/core';

interface UiState {
  view_mode?: string;
  is_form_visible?: boolean;
}

// 預設狀態
const defaultState: UiState = {
  view_mode: 'list',
  is_form_visible: true
};

// 創建 store
function createUiStore() {
  const { subscribe, set, update } = writable<UiState>(defaultState);

  return {
    subscribe,
    // 初始化：從後端載入狀態
    async init() {
      try {
        const state = await invoke<UiState>('get_ui_state');
        set({
          view_mode: state.view_mode || 'list',
          is_form_visible: state.is_form_visible !== undefined ? state.is_form_visible : true
        });
      } catch (e) {
        console.error('載入 UI 狀態失敗:', e);
      }
    },
    // 設定視圖模式
    async setViewMode(mode: 'list' | 'calendar') {
      update((state) => {
        const newState = { ...state, view_mode: mode };
        // 儲存到後端
        invoke('save_ui_state_cmd', { state: newState }).catch((e) =>
          console.error('儲存 UI 狀態失敗:', e)
        );
        return newState;
      });
    },
    // 設定表單可見性
    async setFormVisible(visible: boolean) {
      update((state) => {
        const newState = { ...state, is_form_visible: visible };
        // 儲存到後端
        invoke('save_ui_state_cmd', { state: newState }).catch((e) =>
          console.error('儲存 UI 狀態失敗:', e)
        );
        return newState;
      });
    }
  };
}

export const uiStore = createUiStore();
