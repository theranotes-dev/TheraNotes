<!--
  個案摘要（畫布 A150、A6 右側）：幾個常看的欄位與個案標籤，點選內容即可修改。
  顯示哪些欄位依設定的表單欄位與這位個案的「調整欄位」。撰寫紀錄時的對照欄只能看。
  寬度不夠排在紀錄旁邊時收成一列，放在紀錄上方，按下後展開（A160、A161）。
-->
<script lang="ts">
  import './case.css';
  import { t } from '#lib/i18n/index.svelte.ts';
  import type { Case } from '#lib/types.ts';
  import ColumnResizer from '#lib/ui/ColumnResizer.svelte';
  import { columnCss } from '#lib/ui/columnWidths.svelte.ts';
  import type { CaseEditing } from './caseEdit.svelte.ts';
  import { fieldLabel, isVisible, summaryFields, summaryLine, tagsOf } from './caseView.ts';
  import CaseValue from './CaseValue.svelte';

  type Props = {
    item: Case;
    visibility: Record<string, boolean> | null;
    /** 嵌在撰寫紀錄的對照欄時不畫外框與標題 */
    bare?: boolean;
    editing?: CaseEditing;
    /** 收成一列，按下後展開 */
    folding?: boolean;
    open?: boolean;
  };
  let {
    item,
    visibility,
    bare = false,
    editing,
    folding = false,
    open = $bindable(false)
  }: Props = $props();
  const uid = $props.id();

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
{:else if folding}
  <section class="cp-pane folding" aria-label={t('case.summary.title')}>
    <button
      type="button"
      class="cp-row fold"
      aria-expanded={open ? 'true' : 'false'}
      aria-controls="{uid}-body"
      onclick={() => (open = !open)}
    >
      <b>{t('case.summary.title')}</b>
      <span class="cp-cap brief">{open ? '' : summaryLine(item, visibility)}</span>
      <svg class="cp-i" viewBox="0 0 24 24" aria-hidden="true">
        <path d={open ? 'M6 15l6-6 6 6' : 'M6 9l6 6 6-6'} />
      </svg>
    </button>
    <div id="{uid}-body" class="cp-col unfolded" hidden={!open}>
      {#if open}{@render body()}{/if}
    </div>
  </section>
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
  .folding {
    width: 100%;
    box-sizing: border-box;
  }
  .fold {
    width: 100%;
    gap: 12px;
    padding: 9px 16px;
    border: 0;
    border-radius: inherit;
    background: none;
    font: inherit;
    color: inherit;
    text-align: left;
    cursor: pointer;
  }
  .fold:hover {
    background: var(--surface-hover);
  }
  .fold b {
    flex: none;
    font-size: 14px;
  }
  .brief {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .fold svg {
    flex: none;
  }
  .unfolded {
    gap: 14px;
    padding: 4px 16px 16px;
  }
  .unfolded[hidden] {
    display: none;
  }
  .bare {
    gap: 14px;
  }
  .hint {
    border-top: 1px solid var(--line);
    padding-top: 12px;
  }
</style>
