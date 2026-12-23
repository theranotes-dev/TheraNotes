<!--
  個案摘要（畫布 A150、A6 右側）：幾個常看的欄位與個案標籤，點選內容即可修改。
  顯示哪些欄位依設定的表單欄位與這位個案的「調整欄位」。撰寫紀錄時的對照欄只能看。
-->
<script lang="ts">
  import './case.css';
  import { t } from '#lib/i18n/index.svelte.ts';
  import type { Case } from '#lib/types.ts';
  import ColumnResizer from '#lib/ui/ColumnResizer.svelte';
  import { columnCss } from '#lib/ui/columnWidths.svelte.ts';
  import type { CaseEditing } from './caseEdit.svelte.ts';
  import { fieldLabel, isVisible, summaryFields, tagsOf } from './caseView.ts';
  import CaseValue from './CaseValue.svelte';

  type Props = {
    item: Case;
    visibility: Record<string, boolean> | null;
    /** 嵌在撰寫紀錄的對照欄時不畫外框與標題 */
    bare?: boolean;
    editing?: CaseEditing;
  };
  let { item, visibility, bare = false, editing }: Props = $props();

  let fields = $derived(summaryFields(item, visibility));
  let tagged = $derived(isVisible('case_tags', visibility) && (editing || tagsOf(item).length > 0));
</script>

{#snippet body()}
  <dl class="cp-dl">
    {#each fields as field (field)}
      <dt>{field === 'leave_count' ? t('case.summary.leave') : fieldLabel(field)}</dt>
      <dd>
        <CaseValue {item} {field} {editing} flexible={isVisible('is_flexible_time', visibility)} />
      </dd>
    {/each}
  </dl>
  {#if tagged}
    <CaseValue {item} field="case_tags" {editing} chips />
  {/if}
  {#if editing}<div class="cp-cap hint">{t('case.editHint')}</div>{/if}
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
  .hint {
    border-top: 1px solid var(--line);
    padding-top: 12px;
  }
</style>
