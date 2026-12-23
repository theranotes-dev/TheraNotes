<!-- 個案摘要（畫布 A1、A6 右側）：幾個常看的欄位與個案標籤。顯示哪些欄位跟著設定的表單欄位走。 -->
<script lang="ts">
  import './case.css';
  import { t } from '#lib/i18n/index.svelte.ts';
  import type { Case } from '#lib/types.ts';
  import ColumnResizer from '#lib/ui/ColumnResizer.svelte';
  import { columnCss } from '#lib/ui/columnWidths.svelte.ts';
  import {
    fieldLabel,
    fieldText,
    isShown,
    isVisible,
    SUMMARY_FIELDS,
    tagsOf,
    type FieldName
  } from './caseView.ts';

  type Props = {
    item: Case;
    visibility: Record<string, boolean> | null;
    /** 嵌在撰寫紀錄的對照欄時不畫外框與標題 */
    bare?: boolean;
  };
  let { item, visibility, bare = false }: Props = $props();

  let fields = $derived(SUMMARY_FIELDS.filter((field) => isShown(item, field, visibility)));
  let tags = $derived(isVisible('case_tags', visibility) ? tagsOf(item) : []);

  function label(field: FieldName): string {
    return field === 'leave_count' ? t('case.summary.leave') : fieldLabel(field);
  }
  function text(field: FieldName): string {
    if (field === 'leave_count') return t('case.value.times', { count: item.leave_count ?? 0 });
    return fieldText(item, field) || t('case.unfilled');
  }
</script>

{#snippet body()}
  <dl class="cp-dl">
    {#each fields as field (field)}
      <dt>{label(field)}</dt>
      <dd>{text(field)}</dd>
    {/each}
  </dl>
  {#if tags.length > 0}
    <div class="tags">
      {#each tags as tag (tag)}<span class="tn-tag">#{tag}</span>{/each}
    </div>
  {/if}
  <div class="cp-cap hint">{t('case.summary.hint')}</div>
{/snippet}

{#if bare}
  <div class="cp-col bare">{@render body()}</div>
{:else}
  <aside
    class="cp-pane cp-col summary"
    aria-label={t('case.summary.title')}
    style:--column-width={columnCss('summary')}
  >
    <ColumnResizer column="summary" label={t('columns.summary')} gap={24} />
    <h2 class="cp-lbl">{t('case.summary.title')}</h2>
    {@render body()}
  </aside>
{/if}

<style>
  .summary {
    position: relative;
    width: var(--column-width);
    flex: none;
    box-sizing: border-box;
    padding: 16px 18px;
    gap: 14px;
  }
  /* 摘要排在紀錄下方時沒有左右可調（.records 的寬度放不下兩欄） */
  @container records (max-width: 763px) {
    .summary :global(.resizer) {
      display: none;
    }
  }
  .bare {
    gap: 14px;
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .hint {
    border-top: 1px solid var(--line);
    padding-top: 12px;
  }
</style>
