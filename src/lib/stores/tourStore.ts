// 檔案路徑: src/lib/stores/tourStore.ts
import { writable } from 'svelte/store';

const TOUR_COMPLETED_KEY = 'theranotes-tour-completed';

interface TourState {
  isOpen: boolean;
  hasCompletedTour: boolean;
}

function createTourStore() {
  // 檢查 localStorage 中是否已完成導覽
  const hasCompletedTour =
    typeof window !== 'undefined' ? localStorage.getItem(TOUR_COMPLETED_KEY) === 'true' : false;

  const { subscribe, set, update } = writable<TourState>({
    isOpen: false,
    hasCompletedTour
  });

  return {
    subscribe,

    /**
     * 檢查並顯示導覽（僅在首次使用時）
     */
    checkAndShowTour: () => {
      update((state) => {
        // 如果尚未完成導覽，自動顯示
        if (!state.hasCompletedTour) {
          // 延遲一點時間，等待頁面完全載入
          setTimeout(() => {
            update((s) => ({ ...s, isOpen: true }));
          }, 800);
        }
        return state;
      });
    },

    /**
     * 手動開始導覽
     */
    startTour: () => {
      update((state) => ({ ...state, isOpen: true }));
    },

    /**
     * 完成導覽
     */
    completeTour: () => {
      if (typeof window !== 'undefined') {
        localStorage.setItem(TOUR_COMPLETED_KEY, 'true');
      }
      set({
        isOpen: false,
        hasCompletedTour: true
      });
    },

    /**
     * 跳過導覽
     */
    skipTour: () => {
      if (typeof window !== 'undefined') {
        localStorage.setItem(TOUR_COMPLETED_KEY, 'true');
      }
      set({
        isOpen: false,
        hasCompletedTour: true
      });
    },

    /**
     * 重置導覽狀態（用於測試）
     */
    resetTour: () => {
      if (typeof window !== 'undefined') {
        localStorage.removeItem(TOUR_COMPLETED_KEY);
      }
      set({
        isOpen: false,
        hasCompletedTour: false
      });
    }
  };
}

export const tourStore = createTourStore();
