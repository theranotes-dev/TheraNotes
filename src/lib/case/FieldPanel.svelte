<!--
  個案資料的一個區塊（畫布 A10、A11 的白色方塊）：標題加上「名稱、內容」的清單。
  沒填的欄位不顯示；整個區塊都沒有內容時不畫。敏感欄位預設遮住，按「顯示」才看得到。
-->
<script lang="ts">
  import './case.css';
  import { t } from '#lib/i18n/index.svelte.ts';
  import type { Case } from '#lib/types.ts';
  import {
    fieldLabel,
    fieldText,
    fileName,
    hasValue,
    isMasked,
    isShown,
    maskValue,
    panelTitle,
    type FieldName,
    type Panel
  } from './caseView.ts';

  type Props = {
    panel: Panel;
    item: Case;
    visibility: Record<string, boolean> | null;
    onopenfile?: (path: string) => void;
  };
  let { panel, item, visibility, onopenfile }: Props = $props();

  // 按過「顯示」的欄位
  let revealed = $state<Record<string, boolean>>({});

  function shown(fields: FieldName[]): FieldName[] {
    return fields.filter((field) => isShown(item, field, visibility) && hasValue(item, field));
  }
  let fields = $derived(shown(panel.fields));
  let subFields = $derived(panel.sub ? shown(panel.sub.fields) : []);
  const riskTone = (level: string) =>
    level === '高' ? 'tn-tag-danger' : level === '中' ? 'tn-tag-warning' : '';
</script>

{#snippet value(field: FieldName)}
  {@const text = fieldText(item, field)}
  {#if field === 'family_genogram'}
    <span class="cp-row file">
      {fileName(text)}
      <button
        type="button"
        class="cp-link"
        aria-label={t('case.files.viewLabel', { name: fileName(text) })}
        onclick={() => onopenfile?.(text)}
      >
        {t('case.files.view')}
      </button>
    </span>
  {:else if field === 'risk_level' && panel.id === 'risk'}
    <span class="tn-tag {riskTone(item.risk_level ?? '')}">{text}</span>
  {:else if isMasked(field)}
    <span class="masked">
      <span class={field === 'email' || field === 'address' ? '' : 'cp-mono ink'}>
        {revealed[field] ? text : maskValue(field, text)}
      </span>
      <button
        type="button"
        class="cp-link"
        aria-label={t(revealed[field] ? 'case.mask.hideLabel' : 'case.mask.showLabel', {
          label: fieldLabel(field)
        })}
        aria-pressed={revealed[field] ? 'true' : 'false'}
        onclick={() => (revealed[field] = !revealed[field])}
      >
        {t(revealed[field] ? 'case.mask.hide' : 'case.mask.show')}
      </button>
    </span>
  {:else}
    {text}
  {/if}
{/snippet}

{#if fields.length > 0 || subFields.length > 0}
  <section class="cp-pane cp-col panel">
    {#if fields.length > 0}
      <h2 class="cp-lbl">{panelTitle(panel.id)}</h2>
      {#if panel.prose}
        {#each fields as field (field)}
          <p class="prose">{fieldText(item, field)}</p>
        {/each}
      {:else}
        <dl class="cp-dl wide">
          {#each fields as field (field)}
            <dt>{fieldLabel(field)}</dt>
            <dd>{@render value(field)}</dd>
          {/each}
        </dl>
      {/if}
    {/if}
    {#if panel.sub && subFields.length > 0}
      <div class="cp-col" class:sub={fields.length > 0}>
        <h3 class="cp-lbl sub-title">{panelTitle(panel.sub.id)}</h3>
        <dl class="cp-dl wide">
          {#each subFields as field (field)}
            <dt>{fieldLabel(field)}</dt>
            <dd>{@render value(field)}</dd>
          {/each}
        </dl>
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
  .prose {
    margin: 0;
    font-size: 14px;
    line-height: 1.8;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .sub {
    border-top: 1px solid var(--line);
    margin-top: 4px;
    padding-top: 12px;
  }
  .sub-title {
    margin-bottom: 10px;
  }
  .masked {
    display: inline-flex;
    align-items: baseline;
    flex-wrap: wrap;
    gap: 12px;
  }
  .ink {
    color: var(--ink);
  }
  .file {
    gap: 8px;
  }
</style>
