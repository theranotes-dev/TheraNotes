// 檔案路徑: src/lib/config/tourSteps.ts
import type { TourStep } from '#lib/types.ts';

/**
 * CaseOverview 頁面的導覽步驟（包含主要功能與設定頁面）
 */
export const caseOverviewSteps: TourStep[] = [
  {
    title: '歡迎使用 TheraNotes！',
    description: '這是一個為助人者設計的個案管理系統。讓我們透過這個簡短的導覽，帶您了解主要功能。',
    selector: 'main',
    placement: 'center'
  },
  {
    title: '搜尋個案',
    description:
      '使用搜尋框快速找到您的個案。支援姓名、代號、狀態、證號，以及 #標籤 搜尋。您也可以按 Alt+F 快速聚焦搜尋框。',
    selector: '#case-search',
    placement: 'bottom'
  },
  {
    title: '個案標籤',
    description:
      '點擊標籤可以快速篩選相關個案。您可以在個案資料中使用 # 符號來建立標籤（例如：#大學生 #高風險）。',
    selector: '.hash-tag-container',
    placement: 'bottom'
  },
  {
    title: '視圖切換',
    description:
      '在列表視圖和行事曆視圖之間切換。列表視圖適合快速瀏覽，行事曆視圖可以清楚看到每週的晤談安排。',
    selector: '.view-toggle-btn',
    placement: 'bottom'
  },
  {
    title: '新增個案',
    description:
      '點擊這裡展開表單，新增您的第一個個案。系統會自動儲存您填寫的內容，不用擔心意外關閉。按 Ctrl+S 可以快速儲存表單。',
    selector: '.form-section > h2',
    placement: 'bottom',
    highlightClass: 'tour-inline-highlight'
  },
  {
    title: '系統設定',
    description:
      '點擊導覽列的設定按鈕，可以開啟設定頁面，調整各項系統功能。讓我們來看看有哪些設定選項。',
    selector: 'button[title="設定"]',
    placement: 'bottom',
    action: {
      type: 'open-settings'
    }
  },
  {
    title: '一般設定',
    description:
      '在一般設定中，您可以選擇資料庫儲存位置以及修改資料庫密碼。首次使用建議使用預設位置。',
    selector: '.settings-panel-general',
    placement: 'right',
    action: {
      type: 'switch-settings-tab',
      payload: 'general'
    }
  },
  {
    title: '備份與還原',
    description: '定期備份資料非常重要！您可以手動備份或還原資料庫，也可以設定自動備份功能。',
    selector: '.settings-panel-backup',
    placement: 'right',
    action: {
      type: 'switch-settings-tab',
      payload: 'backup'
    }
  },
  {
    title: '表單欄位配置',
    description:
      '每位助人者所在機構的需求不同，您可以自訂個案資料表單中要顯示的欄位，隱藏不需要的欄位，讓表單更簡潔。',
    selector: '.settings-panel-form',
    placement: 'right',
    action: {
      type: 'switch-settings-tab',
      payload: 'form'
    }
  },
  {
    title: '完成導覽！',
    description:
      '您已經了解 TheraNotes 的主要功能和設定選項。您隨時可以點擊導覽列的「使用導覽」按鈕重新觀看。現在開始使用吧！',
    selector: 'main',
    placement: 'center'
  }
];
