<script lang="ts">
  import type { Case } from '#lib/types.ts';
  import { onMount } from 'svelte';

  let {
    visible = $bindable(false),
    x = 0,
    y = 0,
    caseData,
    adjustment = null,
    onReschedule,
    onMarkLeave,
    onRestore,
    onViewDetails
  }: {
    visible: boolean;
    x: number;
    y: number;
    caseData: Case | null;
    adjustment: import('#lib/types.ts').CalendarAdjustment | null;
    onReschedule: (caseData: Case) => void;
    onMarkLeave: (caseData: Case) => void;
    onRestore: (caseData: Case) => void;
    onViewDetails: (caseData: Case) => void;
  } = $props();

  // 判斷狀態
  let isOnLeave = $derived(adjustment?.type === 'leave');
  let hasReschedule = $derived(adjustment?.type === 'reschedule');
  let isFlexibleTime = $derived(caseData?.is_flexible_time === 1);

  let menuElement: HTMLDivElement;

  // 調整選單位置，避免超出視窗
  function adjustPosition() {
    if (!menuElement) return;

    const rect = menuElement.getBoundingClientRect();
    const viewportWidth = window.innerWidth;
    const viewportHeight = window.innerHeight;

    let adjustedX = x;
    let adjustedY = y;

    // 如果超出右邊界，往左調整
    if (x + rect.width > viewportWidth) {
      adjustedX = viewportWidth - rect.width - 10;
    }

    // 如果超出下邊界，往上調整
    if (y + rect.height > viewportHeight) {
      adjustedY = viewportHeight - rect.height - 10;
    }

    menuElement.style.left = `${adjustedX}px`;
    menuElement.style.top = `${adjustedY}px`;
  }

  // 監聽點擊外部關閉選單
  function handleClickOutside(e: MouseEvent) {
    if (menuElement && !menuElement.contains(e.target as Node)) {
      visible = false;
    }
  }

  // 監聽 Escape 鍵關閉選單
  function handleKeyDown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      visible = false;
    }
  }

  onMount(() => {
    document.addEventListener('click', handleClickOutside);
    document.addEventListener('keydown', handleKeyDown);

    return () => {
      document.removeEventListener('click', handleClickOutside);
      document.removeEventListener('keydown', handleKeyDown);
    };
  });

  $effect(() => {
    if (visible) {
      adjustPosition();
    }
  });

  function handleAction(action: () => void) {
    if (caseData) {
      action();
      visible = false;
    }
  }
</script>

{#if visible && caseData}
  <div
    bind:this={menuElement}
    class="context-menu"
    role="menu"
    tabindex="-1"
  >
    {#if !isOnLeave}
      <button
        class="menu-item"
        onclick={() => handleAction(() => onReschedule(caseData))}
        type="button"
      >
        <span class="menu-icon">📅</span>
        {#if isFlexibleTime}
          <span>排定本週時間</span>
        {:else if hasReschedule}
          <span>重新調整時間</span>
        {:else}
          <span>調整本週時間</span>
        {/if}
      </button>

      <button
        class="menu-item"
        onclick={() => handleAction(() => onMarkLeave(caseData))}
        type="button"
      >
        <span class="menu-icon">🏖️</span>
        {#if isFlexibleTime}
          <span>標記本週請假</span>
        {:else}
          <span>標記本週請假</span>
        {/if}
      </button>
    {/if}

    {#if isOnLeave || hasReschedule}
      <button
        class="menu-item"
        onclick={() => handleAction(() => onRestore(caseData))}
        type="button"
      >
        <span class="menu-icon">↩️</span>
        {#if isFlexibleTime}
          <span>取消本週排程</span>
        {:else}
          <span>恢復原時段</span>
        {/if}
      </button>
    {/if}

    <div class="menu-divider"></div>

    <button
      class="menu-item"
      onclick={() => handleAction(() => onViewDetails(caseData))}
      type="button"
    >
      <span class="menu-icon">📋</span>
      <span>查看個案詳情</span>
    </button>
  </div>
{/if}

<style>
  .context-menu {
    @apply fixed z-50;
    @apply bg-white rounded-lg shadow-xl border border-warm-gray-300;
    @apply py-2 min-w-[200px];
  }

  .menu-item {
    @apply w-full px-4 py-2 text-left text-sm;
    @apply flex items-center gap-3;
    @apply text-warm-gray-900 hover:bg-cream-100;
    @apply transition-colors duration-150;
    @apply cursor-pointer;
  }

  .menu-item:focus {
    @apply outline-none bg-cream-100;
  }

  .menu-icon {
    @apply text-base flex-shrink-0;
  }

  .menu-divider {
    @apply my-1 border-t border-warm-gray-200;
  }
</style>
