import { writable } from 'svelte/store';
import type { Case } from '#lib/types.ts'; // 引入我們共用的 Case 類型

// 首先，定義一張「分頁」的藍圖長什麼樣子
export interface Tab {
  id: string; // 唯一 ID，例如 'overview' 或 'case-123'
  label: string; // 顯示在分頁標籤上的文字
  type: 'overview' | 'caseDetail'; // 分頁的類型，用來決定要顯示哪個元件
  caseId?: number; // 如果是個案詳情頁，這裡會儲存個案的 ID
}

// 建立一個函式來管理我們的 store，這樣邏輯更封裝
function createTabStore() {
  const { subscribe, update } = writable<{
    tabs: Tab[];
    activeTabId: string;
  }>({
    // 這是 store 的初始狀態
    tabs: [
      // 預設永遠有一個「個案總覽」分頁
      { id: 'overview', label: '個案總覽', type: 'overview' }
    ],
    activeTabId: 'overview' // 預設作用中的分頁就是「個案總覽」
  });

  return {
    subscribe, // 讓 Svelte 元件可以「訂閱」store 的變化

    // 開啟一個新的「個案詳情」分頁
    openCaseTab: (caseItem: Case) =>
      update((state) => {
        const tabId = `case-${caseItem.id}`;
        const existingTab = state.tabs.find((t) => t.id === tabId);

        // 如果這個分頁還沒被打開，就新增一個
        if (!existingTab) {
          state.tabs.push({
            id: tabId,
            label: caseItem.name, // 分頁標籤顯示個案姓名
            type: 'caseDetail',
            caseId: caseItem.id
          });
        }

        // 無論是否已開啟，都將它設為作用中分頁
        state.activeTabId = tabId;
        return state;
      }),

    // 關閉一個分頁
    closeTab: (tabId: string) =>
      update((state) => {
        // 不允許關閉「個案總覽」分頁
        if (tabId === 'overview') return state;

        const tabIndex = state.tabs.findIndex((t) => t.id === tabId);
        if (tabIndex === -1) return state;

        // 如果要關閉的是目前作用中的分頁，則自動切換到它前一個分頁
        if (state.activeTabId === tabId) {
          state.activeTabId = state.tabs[tabIndex - 1].id;
        }

        // 從列表中移除這個分頁
        state.tabs.splice(tabIndex, 1);
        return state;
      }),

    // 設定作用中的分頁
    setActiveTab: (tabId: string) =>
      update((state) => {
        state.activeTabId = tabId;
        return state;
      })
  };
}

// 最終，我們匯出這個建立好的 store，讓整個 App 都能使用
export const tabStore = createTabStore();
