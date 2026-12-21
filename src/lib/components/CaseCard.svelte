<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import type { Case } from '#lib/types.ts';
  import { tabStore } from '#lib/stores/tabStore.ts';

  let { case: caseData }: { case: Case } = $props();

  // 諮商紀錄筆數
  let sessionCount = $state<number>(0);

  // 載入紀錄筆數
  async function loadSessionCount() {
    try {
      sessionCount = await invoke<number>('get_session_count', { caseId: caseData.id });
    } catch (e) {
      console.error('無法載入紀錄筆數:', e);
      sessionCount = 0;
    }
  }

  // 初始化時載入
  $effect(() => {
    loadSessionCount();
  });

  // --- 專家助手 (Helper Functions) ---

  // 助手一：計算歲數
  function calculateAge(birthDateStr: string | null): number | null {
    if (!birthDateStr) return null;
    const birthDate = new Date(birthDateStr);
    const today = new Date();
    let age = today.getFullYear() - birthDate.getFullYear();
    const m = today.getMonth() - birthDate.getMonth();
    if (m < 0 || (m === 0 && today.getDate() < birthDate.getDate())) {
      age--;
    }
    return age;
  }

  // 助手二：格式化晤談時間
  function formatSessionTime(day: number | null, time: string | null): string {
    if (day === null || !time) {
      return '未設定';
    }
    const dayMap: { [key: number]: string } = {
      1: '一',
      2: '二',
      3: '三',
      4: '四',
      5: '五',
      6: '六',
      7: '日'
    };
    const dayChar = dayMap[day] || '';
    return `(${dayChar}) ${time}`;
  }

  // 助手三：取得狀態顏色
  function getBadgeColor(status: string): string {
    const statusColors: { [key: string]: string } = {
      即將開案: 'bg-green-100 text-green-800',
      晤談中: 'bg-green-500 text-white',
      轉介: 'bg-yellow-100 text-yellow-800',
      結案: 'bg-gray-200 text-gray-700',
      取消: 'bg-red-100 text-red-800'
    };
    return statusColors[status] || 'bg-gray-100 text-gray-800';
  }

  // --- $derived 現在只負責呼叫助手，邏輯非常簡單 ---
  let age = $derived(calculateAge(caseData.birth_date));
  let formattedSessionTime = $derived(
    formatSessionTime(caseData.recurr_day_of_week, caseData.recurr_start_time)
  );
  let badgeColor = $derived(getBadgeColor(caseData.case_status));
</script>

<div
  class="bg-cream-50 rounded-xl shadow-md p-6 hover:shadow-xl border border-warm-gray-200 hover:border-brand-primary transition-all duration-300 cursor-pointer h-full flex flex-col justify-between group"
  onclick={() => tabStore.openCaseTab(caseData)}
>
  <div>
    <div class="flex justify-between items-start">
      <p class="text-sm font-semibold text-brand-primary">{caseData.client_id}</p>

      <span class="text-xs font-medium px-2.5 py-0.5 rounded-full {badgeColor}">
        {caseData.case_status}
      </span>
    </div>
    <h3
      class="text-xl font-bold text-warm-gray-900 mt-1 truncate group-hover:text-brand-primary transition"
    >
      {caseData.name}
    </h3>
  </div>

  <div class="mt-4 border-t border-warm-gray-200 pt-4 text-sm text-warm-gray-600 space-y-1">
    <div class="flex justify-between">
      <span>性別：{caseData.gender}</span>
      <span>年齡：{age !== null ? `${age} 歲` : 'N/A'}</span>
    </div>
    <div class="flex justify-between">
      <span>固定時段：</span>
      <span class="font-mono">{formattedSessionTime}</span>
    </div>
    <div class="flex justify-between">
      <span>諮商紀錄：</span>
      <span class="font-semibold text-brand-primary">{sessionCount} 筆</span>
    </div>
  </div>
</div>
