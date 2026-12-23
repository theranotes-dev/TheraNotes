<!--
  個案資料的一個區塊（畫布 A151、A152 的白色方塊）：標題加上「名稱、內容」的清單，點選內容即可修改。
  沒填的欄位顯示「未填寫」；整個區塊的欄位都關閉時不畫。
-->
<script lang="ts">
  import './case.css';
  import type { Case } from '#lib/types.ts';
  import type { CaseEditing } from './caseEdit.svelte.ts';
  import {
    fieldLabel,
    isShown,
    isVisible,
    panelTitle,
    type FieldName,
    type Panel
  } from './caseView.ts';
  import CaseValue from './CaseValue.svelte';

  type Props = {
    panel: Panel;
    item: Case;
    visibility: Record<string, boolean> | null;
    editing?: CaseEditing;
    onopenfile?: (path: string) => void;
  };
  let { panel, item, visibility, editing, onopenfile }: Props = $props();

  const shown = (fields: FieldName[]) => fields.filter((field) => isShown(item, field, visibility));
  let fields = $derived(shown(panel.fields));
  let subFields = $derived(panel.sub ? shown(panel.sub.fields) : []);
</script>

{#snippet list(fields: FieldName[])}
  <dl class="cp-dl wide">
    {#each fields as field (field)}
      <dt>{fieldLabel(field)}</dt>
      <dd>
        <CaseValue
          {item}
          {field}
          {editing}
          {onopenfile}
          tagged={field === 'risk_level' && panel.id === 'risk'}
          flexible={isVisible('is_flexible_time', visibility)}
        />
      </dd>
    {/each}
  </dl>
{/snippet}

{#if fields.length > 0 || subFields.length > 0}
  <section class="cp-pane cp-col panel">
    {#if fields.length > 0}
      <h2 class="cp-lbl">{panelTitle(panel.id)}</h2>
      {#if panel.prose}
        {#each fields as field (field)}
          <CaseValue {item} {field} {editing} prose />
        {/each}
      {:else}
        {@render list(fields)}
      {/if}
    {/if}
    {#if panel.sub && subFields.length > 0}
      <div class="cp-col" class:sub={fields.length > 0}>
        <h3 class="cp-lbl sub-title">{panelTitle(panel.sub.id)}</h3>
        {@render list(subFields)}
      </div>
    {/if}
  </section>
{/if}

<style>
  .panel {
    padding: 16px 20px;
    gap: 12px;
  }
  .wide {
    grid-template-columns: 112px minmax(0, 1fr);
  }
  .sub {
    border-top: 1px solid var(--line);
    margin-top: 4px;
    padding-top: 12px;
  }
  .sub-title {
    margin-bottom: 10px;
  }
</style>
