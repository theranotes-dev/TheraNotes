<script lang="ts">
  import { schedulePreferences } from '#lib/preferences.svelte.ts';
  import type { Case, CalendarAdjustment } from '#lib/types.ts';
  import { getEndTime } from '#lib/utils/calendarHelpers.ts';

  let {
    caseData,
    adjustment = null,
    isAdjustable = true,
    isPast = false,
    onContextMenu,
    onClick
  }: {
    caseData: Case;
    adjustment: CalendarAdjustment | null;
    isAdjustable: boolean;
    isPast: boolean;
    onContextMenu: (e: MouseEvent, caseData: Case) => void;
    onClick: (caseData: Case) => void;
  } = $props();

  // 判斷是否為請假
  let isOnLeave = $derived(adjustment?.type === 'leave');

  // 判斷是否有調整
  let hasAdjustment = $derived(adjustment?.type === 'reschedule');

  // 取得顯示時間
  let displayTime = $derived(() => {
    if (!adjustment) {
      return caseData.recurr_start_time || '';
    }
    if (adjustment.type === 'reschedule' && adjustment.newTime) {
      return adjustment.newTime;
    }
    return adjustment.originalTime;
  });

  let timeRange = $derived(() => {
    const start = displayTime();
    if (!start) return '';
    const end = getEndTime(start, adjustment?.duration || schedulePreferences.sessionMinutes);
    return `${start}-${end}`;
  });

  function handleContextMenu(e: MouseEvent) {
    e.preventDefault();
    e.stopPropagation();
    // 移除 !isPast 限制，允許編輯過去的週次
    if (isAdjustable) {
      onContextMenu(e, caseData);
    }
  }

  function handleClick(e: MouseEvent) {
    e.stopPropagation();
    onClick(caseData);
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      e.stopPropagation();
      onClick(caseData);
    }
  }
</script>

<div
  class="calendar-card group cursor-pointer select-none"
  class:on-leave={isOnLeave}
  class:has-adjustment={hasAdjustment}
  class:past={isPast}
  class:not-adjustable={!isAdjustable}
  oncontextmenu={handleContextMenu}
  onclick={handleClick}
  onkeydown={handleKeyDown}
  role="button"
  tabindex="0"
>
  <!-- 調整標記 -->
  {#if hasAdjustment}
    <div class="adjustment-badge">調</div>
  {/if}

  <!-- 請假標記 -->
  {#if isOnLeave}
    <div class="leave-badge">🏖️ 請假</div>
  {/if}

  <!-- 個案資訊 -->
  <div class="card-content" class:line-through={isOnLeave}>
    <div class="text-xs font-semibold truncate">{caseData.client_id}</div>
    <div class="text-sm font-bold truncate">{caseData.name}</div>
    <div class="text-xs font-mono truncate mt-1">{timeRange()}</div>
  </div>
</div>

<style>
  .calendar-card {
    @apply relative h-full w-full rounded-lg p-2 shadow-sm transition-all duration-200;
    @apply bg-brand-primary text-white;
    @apply border border-transparent;
  }

  .calendar-card:hover {
    @apply shadow-md;
    @apply border-warm-gray-400;
  }

  /* 有調整的卡片 */
  .calendar-card.has-adjustment {
    @apply border-l-4 border-blue-500;
  }

  /* 請假狀態 */
  .calendar-card.on-leave {
    @apply bg-warm-gray-300 text-warm-gray-700 opacity-60;
  }

  /* 過去的週次 */
  .calendar-card.past {
    @apply opacity-50 cursor-default;
  }

  /* 不可調整 */
  .calendar-card.not-adjustable {
    @apply cursor-default;
  }

  /* 調整標記 */
  .adjustment-badge {
    @apply absolute top-1 right-1 w-5 h-5 rounded-full;
    @apply bg-blue-500 text-white text-xs font-bold;
    @apply flex items-center justify-center;
  }

  /* 請假標記 */
  .leave-badge {
    @apply absolute top-1 right-1 px-1.5 py-0.5 rounded;
    @apply bg-warm-gray-600 text-white text-xs font-medium;
  }

  /* 卡片內容 */
  .card-content {
    @apply flex flex-col h-full justify-center;
  }
</style>
