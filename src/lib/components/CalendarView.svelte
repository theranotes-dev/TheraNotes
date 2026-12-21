<script lang="ts">
  import type { Case, CalendarAdjustment } from '#lib/types.ts';
  import CalendarCard from './CalendarCard.svelte';
  import CalendarContextMenu from './CalendarContextMenu.svelte';
  import { openCase } from '#lib/navigation.ts';
  import { schedulePreferences } from '#lib/preferences.svelte.ts';
  import {
    getWeekInfo,
    formatDateShort,
    getWeekAdjustments,
    getPreviousWeek,
    getNextWeek,
    addAppointment,
    updateAppointment,
    deleteAppointment,
    getAppointmentsByDateRange,
    getDateOfWeekDay
  } from '#lib/utils/calendarHelpers.ts';

  // 格式化日期為 YYYY-MM-DD 格式（使用本地時間，避免時區問題）
  function formatDateToLocalString(date: Date): string {
    const year = date.getFullYear();
    const month = (date.getMonth() + 1).toString().padStart(2, '0');
    const day = date.getDate().toString().padStart(2, '0');
    return `${year}-${month}-${day}`;
  }

  let {
    cases = [],
    hideClosedCases = true,
    searchQuery = ''
  }: {
    cases: Case[];
    hideClosedCases: boolean;
    searchQuery: string;
  } = $props();

  // 時間設定
  const START_HOUR = 8;
  const END_HOUR = 23;
  const TIME_SLOTS = Array.from({ length: (END_HOUR - START_HOUR) * 2 }, (_, i) => {
    const hour = START_HOUR + Math.floor(i / 2);
    const minute = (i % 2) * 30;
    return `${hour.toString().padStart(2, '0')}:${minute.toString().padStart(2, '0')}`;
  });

  // 可選擇的時間（只保留整點）
  const SELECTABLE_TIME_SLOTS = TIME_SLOTS.filter((time, index) => index % 2 === 0);

  const DAYS = [
    { value: 1, label: '一' },
    { value: 2, label: '二' },
    { value: 3, label: '三' },
    { value: 4, label: '四' },
    { value: 5, label: '五' },
    { value: 6, label: '六' },
    { value: 7, label: '日' }
  ];

  // 當前查看的日期
  let currentViewDate = $state(new Date());

  // 週次資訊
  let weekInfo = $derived(getWeekInfo(currentViewDate));

  // 該週的調整資料
  let weekAdjustments = $state<{ [caseId: string]: CalendarAdjustment }>({});

  // 右鍵選單狀態
  let contextMenuVisible = $state(false);
  let contextMenuX = $state(0);
  let contextMenuY = $state(0);
  let contextMenuCase = $state<Case | null>(null);

  // 時間調整對話框狀態
  let showRescheduleDialog = $state(false);
  let rescheduleCase = $state<Case | null>(null);
  let selectedDay = $state<number>(1);
  let selectedTime = $state<string>('09:00');

  // 載入該週調整資料
  $effect(() => {
    getWeekAdjustments(weekInfo.weekKey).then((adjustments) => {
      weekAdjustments = adjustments;
    });
  });

  // 監聽個案更新事件，重新載入行事曆資料
  $effect(() => {
    const handleCaseUpdate = async (event: Event) => {
      const customEvent = event as CustomEvent;
      console.log('收到個案更新事件，個案 ID:', customEvent.detail?.caseId);

      // 重新載入當前週的調整資料
      weekAdjustments = await getWeekAdjustments(weekInfo.weekKey);
    };

    window.addEventListener('case-updated', handleCaseUpdate);

    return () => {
      window.removeEventListener('case-updated', handleCaseUpdate);
    };
  });

  // 過濾個案（基礎過濾）
  let baseCases = $derived(() => {
    let filtered = cases;

    // 過濾已結案
    if (hideClosedCases) {
      filtered = filtered.filter(
        (c: Case) =>
          c.case_status !== '結案' && c.case_status !== '取消' && c.case_status !== '轉介'
      );
    }

    // 過濾搜尋
    if (searchQuery.trim()) {
      const searchTerm = searchQuery.toLowerCase();
      filtered = filtered.filter((c: Case) => {
        // 原有的搜尋條件
        const matchesBasic =
          c.name.toLowerCase().includes(searchTerm) ||
          c.client_id.toLowerCase().includes(searchTerm) ||
          c.case_status.toLowerCase().includes(searchTerm) ||
          (c.identifier_no && c.identifier_no.toLowerCase().includes(searchTerm));

        // 新增：標籤搜尋（支援 # 符號）
        const matchesTags =
          c.case_tags &&
          (c.case_tags.toLowerCase().includes(searchTerm) ||
            c.case_tags.toLowerCase().includes(`#${searchTerm}`));

        return matchesBasic || matchesTags;
      });
    }

    return filtered;
  });

  // 不固定時間個案（顯示在側邊欄，但排除本週已排定時間的個案）
  let flexibleTimeCases = $derived(() => {
    return baseCases().filter((c: Case) => {
      if (c.is_flexible_time !== 1) return false;

      // 如果本週有排定時間，則不在側邊欄顯示
      const adjustment = weekAdjustments[c.id.toString()];
      return !adjustment || adjustment.type === 'leave';
    });
  });

  // 取得特定時段的個案（包含固定時間個案和已排定時間的不固定時間個案）
  function getCasesAtSlot(day: number, time: string): Case[] {
    const allCases = baseCases();
    return allCases.filter((c: Case) => {
      const adjustment = weekAdjustments[c.id.toString()];

      // 如果是請假，不顯示
      if (adjustment?.type === 'leave') {
        return false;
      }

      // 不固定時間個案：只顯示有排定時間的
      if (c.is_flexible_time === 1) {
        if (adjustment?.type === 'reschedule') {
          return adjustment.newDay === day && isTimeInSlot(adjustment.newTime || '', time);
        }
        return false; // 沒有排定時間的不顯示在日曆上
      }

      // 固定時間個案：顯示調整後或原時段
      if (adjustment?.type === 'reschedule') {
        return adjustment.newDay === day && isTimeInSlot(adjustment.newTime || '', time);
      }

      // 原時段 - 使用時間範圍判斷而非精確比對
      return c.recurr_day_of_week === day && isTimeInSlot(c.recurr_start_time || '', time);
    });
  }

  // 判斷開始時間是否落在此時段（半小時為一格）
  function isTimeInSlot(startTime: string, slotTime: string): boolean {
    if (!startTime || !slotTime) return false;

    const [startHour, startMin] = startTime.split(':').map(Number);
    const [slotHour, slotMin] = slotTime.split(':').map(Number);

    const startMinutes = startHour * 60 + startMin;
    const slotMinutes = slotHour * 60 + slotMin;

    // 時段是半小時一格，檢查開始時間是否落在這半小時內
    return startMinutes >= slotMinutes && startMinutes < slotMinutes + 30;
  }

  // 取得請假的個案（在原時段以灰色顯示）
  function getOnLeaveCases(day: number, time: string): Case[] {
    const allCases = baseCases();
    return allCases.filter((c: Case) => {
      const adjustment = weekAdjustments[c.id.toString()];
      if (adjustment?.type !== 'leave') return false;

      // 固定時間個案：顯示在原時段
      if (c.is_flexible_time === 0) {
        return adjustment.originalDay === day && isTimeInSlot(adjustment.originalTime, time);
      }

      // 不固定時間個案：顯示在已排定的時段
      if (c.is_flexible_time === 1) {
        return adjustment.originalDay === day && isTimeInSlot(adjustment.originalTime, time);
      }

      return false;
    });
  }

  // 週次導航
  function goToPreviousWeek() {
    currentViewDate = getPreviousWeek(currentViewDate);
  }

  function goToNextWeek() {
    currentViewDate = getNextWeek(currentViewDate);
  }

  function goToCurrentWeek() {
    currentViewDate = new Date();
  }

  // 右鍵選單處理
  function handleContextMenu(e: MouseEvent, caseData: Case) {
    contextMenuVisible = true;
    contextMenuX = e.clientX;
    contextMenuY = e.clientY;
    contextMenuCase = caseData;
  }

  function handleReschedule(caseData: Case) {
    rescheduleCase = caseData;
    // 設定預設值
    const adjustment = weekAdjustments[caseData.id.toString()];
    if (adjustment?.type === 'reschedule') {
      // 如果有調整記錄，使用調整後的時間
      selectedDay = adjustment.newDay!;
      selectedTime = adjustment.newTime!;
    } else if (
      caseData.is_flexible_time === 0 &&
      caseData.recurr_day_of_week &&
      caseData.recurr_start_time
    ) {
      // 固定時間個案，使用原時段
      selectedDay = caseData.recurr_day_of_week;
      selectedTime = caseData.recurr_start_time;
    } else {
      // 不固定時間個案，使用預設值（週一 09:00）
      selectedDay = 1;
      selectedTime = '09:00';
    }
    showRescheduleDialog = true;
  }

  async function confirmReschedule() {
    if (!rescheduleCase) return;

    try {
      // 如果已經有預約記錄，先刪除舊的（使用本地時間格式化）
      const startDate = formatDateToLocalString(weekInfo.startDate);
      const endDate = formatDateToLocalString(weekInfo.endDate);
      const existingAppointments = await getAppointmentsByDateRange(startDate, endDate);
      const caseId = rescheduleCase.id;
      const existingCaseAppointments = existingAppointments.filter(
        (apt) => apt.case_id === caseId && apt.status === 'scheduled'
      );

      for (const apt of existingCaseAppointments) {
        await deleteAppointment(apt.id);
      }

      // 計算實際日期（使用輔助函數避免時區問題）
      const appointmentDate = getDateOfWeekDay(weekInfo.startDate, selectedDay);

      // 構建備註
      let notes = '';
      if (rescheduleCase.is_flexible_time === 1) {
        // 不固定時間個案：排定時間
        notes = `排定時間：週${selectedDay} ${selectedTime}`;
      } else {
        // 固定時間個案：調整時間
        notes = `調整時間：從週${rescheduleCase.recurr_day_of_week || '未知'} ${rescheduleCase.recurr_start_time || '未知'} 調整至週${selectedDay} ${selectedTime}`;
      }

      // 新增預約到資料庫
      await addAppointment(
        rescheduleCase.id,
        appointmentDate,
        selectedTime,
        schedulePreferences.sessionMinutes,
        'scheduled',
        rescheduleCase.is_flexible_time === 0, // 如果是固定時間個案的調整，標記為來自固定排程（boolean）
        notes
      );

      // 重新載入該週的預約資料
      weekAdjustments = await getWeekAdjustments(weekInfo.weekKey);

      showRescheduleDialog = false;
      rescheduleCase = null;
    } catch (e) {
      console.error('調整時間失敗:', e);
      alert(`調整時間失敗：${e}`);
    }
  }

  function cancelReschedule() {
    showRescheduleDialog = false;
    rescheduleCase = null;
  }

  async function handleMarkLeave(caseData: Case) {
    try {
      if (caseData.is_flexible_time === 1) {
        // 不固定時間個案：需要先檢查是否已排定時間
        const adjustment = weekAdjustments[caseData.id.toString()];
        if (!adjustment || adjustment.type !== 'reschedule') {
          alert('此個案本週尚未排定時間，無需標記請假');
          return;
        }

        // 找到該週該個案的預約記錄，將狀態改為 cancelled（使用本地時間格式化）
        const startDate = formatDateToLocalString(weekInfo.startDate);
        const endDate = formatDateToLocalString(weekInfo.endDate);
        const existingAppointments = await getAppointmentsByDateRange(startDate, endDate);
        const caseAppointment = existingAppointments.find(
          (apt) => apt.case_id === caseData.id && apt.status === 'scheduled'
        );

        if (caseAppointment) {
          // 將預約改為取消狀態
          await updateAppointment(
            caseAppointment.id,
            caseAppointment.appointment_date,
            caseAppointment.appointment_time,
            caseAppointment.duration,
            'cancelled',
            '標記請假'
          );
        }
      } else {
        // 固定時間個案：檢查是否已經調整過時間
        const adjustment = weekAdjustments[caseData.id.toString()];
        let dayToMark = caseData.recurr_day_of_week || 1;
        let timeToMark = caseData.recurr_start_time || '09:00';

        // 如果已經調整過時間，使用調整後的位置來標記請假
        if (adjustment?.type === 'reschedule') {
          // 先刪除調整的預約記錄（使用本地時間格式化）
          const startDate = formatDateToLocalString(weekInfo.startDate);
          const endDate = formatDateToLocalString(weekInfo.endDate);
          const existingAppointments = await getAppointmentsByDateRange(startDate, endDate);
          const caseAppointment = existingAppointments.find(
            (apt) => apt.case_id === caseData.id && apt.status === 'scheduled'
          );

          if (caseAppointment) {
            await deleteAppointment(caseAppointment.id);
            // 使用調整後的時間來標記請假
            dayToMark = adjustment.newDay!;
            timeToMark = adjustment.newTime!;
          }
        }

        // 計算實際日期（使用輔助函數避免時區問題）
        const appointmentDate = getDateOfWeekDay(weekInfo.startDate, dayToMark);

        // 新增取消預約記錄到資料庫
        await addAppointment(
          caseData.id,
          appointmentDate,
          timeToMark,
          schedulePreferences.sessionMinutes,
          'cancelled',
          true, // 來自固定排程（boolean）
          '標記請假'
        );
      }

      // 重新載入該週的預約資料
      weekAdjustments = await getWeekAdjustments(weekInfo.weekKey);
    } catch (e) {
      console.error('標記請假失敗:', e);
      alert(`標記請假失敗：${e}`);
    }
  }

  async function handleRestore(caseData: Case) {
    try {
      // 找到該週該個案的預約記錄並刪除（使用本地時間格式化）
      const startDate = formatDateToLocalString(weekInfo.startDate);
      const endDate = formatDateToLocalString(weekInfo.endDate);

      // 從資料庫載入預約
      const appointments = await getAppointmentsByDateRange(startDate, endDate);

      // 找到該個案的預約（包含固定時間和不固定時間的預約）
      const caseAppointments = appointments.filter((apt) => apt.case_id === caseData.id);

      // 刪除找到的預約
      for (const appointment of caseAppointments) {
        await deleteAppointment(appointment.id);
      }

      // 重新載入該週的預約資料
      weekAdjustments = await getWeekAdjustments(weekInfo.weekKey);
    } catch (e) {
      console.error('還原失敗:', e);
      alert(`還原失敗：${e}`);
    }
  }

  function handleViewDetails(caseData: Case) {
    void openCase(caseData.id);
  }

  function handleCardClick(caseData: Case) {
    void openCase(caseData.id);
  }
</script>

<div class="calendar-view">
  <!-- 時間調整對話框 -->
  {#if showRescheduleDialog && rescheduleCase}
    <div class="dialog-overlay" onclick={cancelReschedule}>
      <div class="dialog-content" onclick={(e) => e.stopPropagation()}>
        <h3 class="dialog-title">調整本週時間</h3>

        <div class="dialog-info">
          <div class="info-label">個案：</div>
          <div class="info-value">{rescheduleCase.client_id} - {rescheduleCase.name}</div>
        </div>

        {#if rescheduleCase.is_flexible_time === 0 && rescheduleCase.recurr_day_of_week && rescheduleCase.recurr_start_time}
          <div class="dialog-info">
            <div class="info-label">原時段：</div>
            <div class="info-value">
              週{DAYS[rescheduleCase.recurr_day_of_week - 1].label}
              {rescheduleCase.recurr_start_time}
            </div>
          </div>
        {:else}
          <div class="dialog-info">
            <div class="info-label">類型：</div>
            <div class="info-value">不固定時間個案</div>
          </div>
        {/if}

        <div class="dialog-form">
          <div class="form-group">
            <label for="day-select">選擇星期：</label>
            <select id="day-select" bind:value={selectedDay} class="form-select">
              {#each DAYS as day}
                <option value={day.value}>週{day.label}</option>
              {/each}
            </select>
          </div>

          <div class="form-group">
            <label for="time-select">選擇時間：</label>
            <select id="time-select" bind:value={selectedTime} class="form-select">
              {#each SELECTABLE_TIME_SLOTS as time}
                <option value={time}>{time}</option>
              {/each}
            </select>
          </div>
        </div>

        <div class="dialog-actions">
          <button class="btn btn-cancel" onclick={cancelReschedule} type="button"> 取消 </button>
          <button class="btn btn-confirm" onclick={confirmReschedule} type="button"> 確定 </button>
        </div>
      </div>
    </div>
  {/if}

  <!-- 週次導航 -->
  <div class="week-navigation">
    <button class="nav-button" onclick={goToPreviousWeek} type="button"> ← 上週 </button>

    <div class="week-info">
      <div class="week-title">
        {weekInfo.year}年 第{weekInfo.weekNumber}週
        <span class="week-range">
          ({formatDateShort(weekInfo.startDate)} - {formatDateShort(weekInfo.endDate)})
        </span>
      </div>

      <div class="week-status">
        {#if weekInfo.isCurrentWeek}
          <span class="badge badge-current">✓ 本週</span>
        {:else if weekInfo.isAdjustable}
          <span class="badge badge-adjustable">📅 可調整</span>
        {:else if weekInfo.isPast}
          <span class="badge badge-past">🔒 已過去</span>
        {/if}
      </div>
    </div>

    <div class="nav-buttons-group">
      <button class="nav-button" onclick={goToNextWeek} type="button"> 下週 → </button>

      {#if !weekInfo.isCurrentWeek}
        <button class="nav-button highlight" onclick={goToCurrentWeek} type="button">
          回到本週
        </button>
      {:else}
        <div class="nav-button-placeholder"></div>
      {/if}
    </div>
  </div>

  <!-- 主要內容區域：側邊欄 + 行事曆表格 -->
  <div class="calendar-main-content">
    <!-- 側邊欄：不固定時間個案 -->
    <div class="flexible-cases-sidebar">
      <div class="sidebar-header">
        <h3 class="sidebar-title">不固定時間個案</h3>
        <span class="sidebar-count">{flexibleTimeCases().length}</span>
      </div>

      <div class="sidebar-content">
        {#if flexibleTimeCases().length === 0}
          <div class="sidebar-empty">
            <p class="empty-text">目前沒有不固定時間的個案</p>
          </div>
        {:else}
          {#each flexibleTimeCases() as caseData (caseData.id)}
            <div
              class="sidebar-case-card"
              oncontextmenu={(e) => {
                e.preventDefault();
                handleContextMenu(e, caseData);
              }}
              onclick={() => handleCardClick(caseData)}
            >
              <div class="sidebar-case-header">
                <span class="case-id">{caseData.client_id}</span>
                <span class="case-name">{caseData.name}</span>
              </div>
              <div class="sidebar-case-footer">
                <span class="flexible-badge">彈性排程</span>
              </div>
            </div>
          {/each}
        {/if}
      </div>
    </div>

    <!-- 行事曆表格 -->
    <div class="calendar-grid">
      <!-- 標題行：星期 -->
      <div class="time-column-header"></div>
      {#each DAYS as day}
        <div class="day-header">
          週{day.label}
        </div>
      {/each}

      <!-- 時間列 -->
      {#each TIME_SLOTS as time, index}
        <!-- 時間標籤 -->
        <div class="time-label">
          {time}
        </div>

        <!-- 各天的時段 -->
        {#each DAYS as day}
          {@const casesAtSlot = getCasesAtSlot(day.value, time)}
          {@const onLeaveCases = getOnLeaveCases(day.value, time)}
          {@const isHourStart = index % 2 === 0}
          {@const isHalfHour = index % 2 === 1}

          <div class="time-slot" class:half-hour={isHalfHour} role="cell">
            <!-- 只在整點時段（每兩格的第一格）顯示個案卡片 -->
            {#if isHourStart}
              {@const allCases = [...casesAtSlot, ...onLeaveCases]}
              {@const caseCount = allCases.length}
              {#each casesAtSlot as caseData, idx (caseData.id)}
                {@const adjustment = weekAdjustments[caseData.id.toString()]}
                <div
                  class="card-wrapper"
                  style="width: {100 / caseCount}%; left: {(idx * 100) / caseCount}%;"
                  onclick={() => handleCardClick(caseData)}
                >
                  <CalendarCard
                    {caseData}
                    {adjustment}
                    isAdjustable={weekInfo.isAdjustable}
                    isPast={weekInfo.isPast}
                    onContextMenu={handleContextMenu}
                    onClick={handleCardClick}
                  />
                </div>
              {/each}

              {#each onLeaveCases as caseData, idx (caseData.id)}
                {@const adjustment = weekAdjustments[caseData.id.toString()]}
                {@const offset = casesAtSlot.length + idx}
                <div
                  class="card-wrapper"
                  style="width: {100 / caseCount}%; left: {(offset * 100) / caseCount}%;"
                  onclick={() => handleCardClick(caseData)}
                >
                  <CalendarCard
                    {caseData}
                    {adjustment}
                    isAdjustable={weekInfo.isAdjustable}
                    isPast={weekInfo.isPast}
                    onContextMenu={handleContextMenu}
                    onClick={handleCardClick}
                  />
                </div>
              {/each}
            {/if}
          </div>
        {/each}
      {/each}
    </div>
  </div>

  <!-- 右鍵選單 -->
  <CalendarContextMenu
    bind:visible={contextMenuVisible}
    x={contextMenuX}
    y={contextMenuY}
    caseData={contextMenuCase}
    adjustment={contextMenuCase ? weekAdjustments[contextMenuCase.id.toString()] || null : null}
    onReschedule={handleReschedule}
    onMarkLeave={handleMarkLeave}
    onRestore={handleRestore}
    onViewDetails={handleViewDetails}
  />
</div>

<style>
  .calendar-view {
    @apply w-full h-full flex flex-col gap-4;
  }

  /* 時間調整對話框 */
  .dialog-overlay {
    @apply fixed inset-0 bg-black bg-opacity-50 z-50;
    @apply flex items-center justify-center;
  }

  .dialog-content {
    @apply bg-white rounded-lg shadow-xl p-6;
    @apply max-w-md w-full mx-4;
  }

  .dialog-title {
    @apply text-xl font-bold text-warm-gray-900 mb-4;
  }

  .dialog-info {
    @apply flex gap-2 mb-3 text-sm;
  }

  .info-label {
    @apply font-semibold text-warm-gray-700;
  }

  .info-value {
    @apply text-warm-gray-900;
  }

  .dialog-form {
    @apply flex flex-col gap-4 my-6;
  }

  .form-group {
    @apply flex flex-col gap-2;
  }

  .form-group label {
    @apply text-sm font-medium text-warm-gray-700;
  }

  .form-select {
    @apply px-3 py-2 border border-warm-gray-300 rounded-lg;
    @apply focus:outline-none focus:ring-2 focus:ring-brand-primary;
    @apply text-warm-gray-900;
  }

  .dialog-actions {
    @apply flex gap-3 justify-end;
  }

  .btn {
    @apply px-4 py-2 rounded-lg font-medium;
    @apply transition-colors duration-200;
  }

  .btn-cancel {
    @apply bg-warm-gray-200 text-warm-gray-900;
    @apply hover:bg-warm-gray-300;
  }

  .btn-confirm {
    @apply bg-brand-primary text-white;
    @apply hover:bg-opacity-90;
  }

  /* 週次導航 */
  .week-navigation {
    @apply flex items-center justify-between gap-4 p-4;
    @apply bg-cream-50 rounded-lg border border-warm-gray-200;
  }

  .nav-buttons-group {
    @apply flex gap-3;
    @apply min-w-[240px] justify-end;
  }

  .nav-button {
    @apply px-4 py-2 rounded-lg;
    @apply bg-white border border-warm-gray-300;
    @apply text-warm-gray-900 font-medium;
    @apply hover:bg-cream-100 hover:border-brand-primary;
    @apply transition-all duration-200;
    @apply whitespace-nowrap;
  }

  .nav-button.highlight {
    @apply bg-brand-primary text-white border-brand-primary;
    @apply hover:bg-opacity-90;
  }

  .nav-button-placeholder {
    @apply w-[100px];
  }

  .week-info {
    @apply flex flex-col items-center gap-1;
  }

  .week-title {
    @apply text-lg font-bold text-warm-gray-900;
  }

  .week-range {
    @apply text-sm font-normal text-warm-gray-600;
  }

  .week-status {
    @apply flex gap-2;
  }

  .badge {
    @apply px-2 py-1 rounded-full text-xs font-medium;
  }

  .badge-current {
    @apply bg-green-100 text-green-800;
  }

  .badge-adjustable {
    @apply bg-blue-100 text-blue-800;
  }

  .badge-past {
    @apply bg-gray-100 text-gray-600;
  }

  /* 主要內容區域 */
  .calendar-main-content {
    @apply flex gap-4;
    @apply w-full;
  }

  /* 側邊欄 */
  .flexible-cases-sidebar {
    @apply flex flex-col;
    @apply w-64 flex-shrink-0;
    @apply bg-cream-50 border border-warm-gray-300 rounded-lg;
    @apply overflow-hidden;
  }

  .sidebar-header {
    @apply flex items-center justify-between;
    @apply bg-blue-50 border-b border-warm-gray-300;
    @apply px-4 py-3;
  }

  .sidebar-title {
    @apply text-sm font-bold text-warm-gray-900;
  }

  .sidebar-count {
    @apply text-xs font-medium;
    @apply bg-blue-200 text-blue-900;
    @apply px-2 py-1 rounded-full;
  }

  .sidebar-content {
    @apply flex flex-col gap-2;
    @apply p-3 overflow-y-auto;
    @apply max-h-[calc(100vh-300px)];
  }

  .sidebar-empty {
    @apply flex items-center justify-center;
    @apply py-8 px-4;
  }

  .empty-text {
    @apply text-sm text-warm-gray-500 text-center;
  }

  .sidebar-case-card {
    @apply bg-white border border-warm-gray-300 rounded-lg;
    @apply p-3 cursor-pointer;
    @apply transition-all duration-200;
    @apply hover:border-blue-400 hover:shadow-md;
  }

  .sidebar-case-card:active {
    @apply scale-95;
  }

  .sidebar-case-header {
    @apply flex flex-col gap-1 mb-2;
  }

  .case-id {
    @apply text-xs font-medium text-warm-gray-600;
  }

  .case-name {
    @apply text-sm font-bold text-warm-gray-900;
  }

  .sidebar-case-footer {
    @apply flex items-center;
  }

  .flexible-badge {
    @apply text-xs font-medium;
    @apply bg-blue-100 text-blue-800;
    @apply px-2 py-1 rounded-full;
  }

  /* 行事曆表格 */
  .calendar-grid {
    @apply grid gap-0 border border-warm-gray-300 rounded-lg overflow-hidden;
    @apply flex-1;
    grid-template-columns: 60px repeat(7, 1fr);
    grid-auto-rows: minmax(40px, auto);
  }

  .time-column-header {
    @apply bg-warm-gray-100 border-b border-r border-warm-gray-300;
  }

  .day-header {
    @apply bg-warm-gray-100 border-b border-r border-warm-gray-300;
    @apply text-center font-bold text-warm-gray-900 py-2;
  }

  .day-header:last-child {
    @apply border-r-0;
  }

  .time-label {
    @apply bg-warm-gray-100 border-b border-r border-warm-gray-200;
    @apply text-xs text-warm-gray-600 text-right pr-2 py-1;
    @apply flex items-start justify-end;
  }

  .time-slot {
    @apply relative bg-cream-50 border-r border-warm-gray-200;
    @apply min-h-[40px];
    @apply transition-colors duration-150;
  }

  /* 只有半點時段（第二格）有下邊框，形成 8:00-8:30 一大格 */
  .time-slot.half-hour {
    @apply border-b border-warm-gray-200;
  }

  .time-slot:hover {
    @apply bg-cream-100;
  }

  .time-slot:last-child {
    @apply border-r-0;
  }

  /* 卡片容器 - 佔兩格高度 */
  .card-wrapper {
    @apply absolute inset-0 p-1;
    /* 高度為兩格 */
    height: calc(200% + 1px);
    @apply z-10 cursor-pointer;
  }

  .card-wrapper:hover {
    @apply ring-2 ring-blue-400;
  }
</style>
