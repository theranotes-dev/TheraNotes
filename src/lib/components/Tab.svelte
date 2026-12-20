<script lang="ts">
  import { tabStore, type Tab } from '#lib/stores/tabStore.ts';

  let { tab, isActive }: { tab: Tab; isActive: boolean } = $props();
</script>

<div
  role="button"
  tabindex="0"
  onclick={() => tabStore.setActiveTab(tab.id)}
  onkeydown={(e) => e.key === 'Enter' && tabStore.setActiveTab(tab.id)}
  class="flex h-full items-center gap-2 whitespace-nowrap border-b-2 px-4 py-2 text-sm font-medium transition-all cursor-pointer"
  class:border-brand-primary={isActive}
  class:text-warm-gray-900={isActive}
  class:bg-cream-50={isActive}
  class:border-transparent={!isActive}
  class:text-warm-gray-500={!isActive}
  class:hover:bg-cream-200={!isActive}
>
  <span>{tab.label}</span>

  {#if tab.type !== 'overview'}
    <button
      class="z-10 -mr-2 flex h-5 w-5 items-center justify-center rounded-full hover:bg-warm-gray-300 transition"
      onclick={(event) => {
        event.stopPropagation(); // 第一步：手動阻止事件冒泡
        tabStore.closeTab(tab.id); // 第二步：執行我們的關閉邏輯
      }}
      title="關閉分頁"
    >
      <svg
        xmlns="http://www.w3.org/2000/svg"
        class="h-4 w-4"
        fill="none"
        viewBox="0 0 24 24"
        stroke="currentColor"
        stroke-width="2"
      >
        <path stroke-linecap="round" stroke-linejoin="round" d="M6 18L18 6M6 6l12 12" />
      </svg>
    </button>
  {/if}
</div>
