<script lang="ts">
  import { extractTagsWithCount } from '#lib/utils/tagUtils.ts';
  import type { Case } from '#lib/types.ts';

  let { 
    cases,
    onTagClick 
  }: {
    cases: Case[];
    onTagClick: (tag: string) => void;
  } = $props();

  let showAll = $state(false);
  const PREVIEW_COUNT = 8; // 預設顯示的標籤數量

  // 提取所有唯一標籤並計算數量
  let allTags = $derived(extractTagsWithCount(cases));

  let displayTags = $derived(
    showAll ? allTags : allTags.slice(0, PREVIEW_COUNT)
  );

  let hasMoreTags = $derived(allTags.length > PREVIEW_COUNT);
</script>

{#if allTags.length > 0}
  <div class="hash-tag-container">
    <div class="hash-tag-header">
      <span class="text-sm font-medium text-warm-gray-600">常用標籤：</span>
    </div>
    
    <div class="hash-tag-list">
      {#each displayTags as { tag, count }}
        <button
          onclick={() => onTagClick(tag)}
          class="hash-tag-button"
          title="搜尋包含此標籤的個案 ({count} 個)"
        >
          <span class="hash-symbol">#</span>{tag}
          <span class="tag-count">({count})</span>
        </button>
      {/each}
      
      {#if hasMoreTags && !showAll}
        <button
          onclick={() => showAll = true}
          class="show-more-button"
        >
          ...查看全部 ({allTags.length})
        </button>
      {/if}
      
      {#if showAll}
        <button
          onclick={() => showAll = false}
          class="show-less-button"
        >
          收起
        </button>
      {/if}
    </div>
  </div>
{/if}

<style>
  .hash-tag-container {
    margin-top: 0.75rem;
    padding: 1rem;
    background: #FFFBF5;
    border: 1px solid #FFE4CC;
    border-radius: 0.5rem;
  }

  .hash-tag-header {
    margin-bottom: 0.5rem;
  }

  .hash-tag-list {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }

  .hash-tag-button {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
    padding: 0.375rem 0.75rem;
    background: white;
    border: 1px solid #E5E7EB;
    border-radius: 9999px;
    font-size: 0.875rem;
    color: #374151;
    transition: all 0.2s;
    cursor: pointer;
  }

  .hash-tag-button:hover {
    background: #FF8B67;
    color: white;
    border-color: #FF8B67;
    transform: translateY(-1px);
    box-shadow: 0 2px 4px rgba(255, 139, 103, 0.2);
  }

  .hash-symbol {
    font-weight: 600;
    color: #FF8B67;
  }

  .hash-tag-button:hover .hash-symbol {
    color: white;
  }

  .tag-count {
    font-size: 0.75rem;
    opacity: 0.7;
  }

  .show-more-button,
  .show-less-button {
    padding: 0.375rem 0.75rem;
    background: transparent;
    border: 1px dashed #D1D5DB;
    border-radius: 9999px;
    font-size: 0.875rem;
    color: #6B7280;
    transition: all 0.2s;
    cursor: pointer;
  }

  .show-more-button:hover,
  .show-less-button:hover {
    background: #F3F4F6;
    border-color: #9CA3AF;
    color: #374151;
  }
</style>
