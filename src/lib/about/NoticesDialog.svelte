<!-- 第三方授權聲明：直接顯示隨程式散布的 docs/THIRD_PARTY_NOTICES.md，不必連網。 -->
<script lang="ts">
  import { t } from '#lib/i18n/index.svelte.ts';
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import source from '../../../docs/THIRD_PARTY_NOTICES.md?raw';
  import { parseNotices } from './notices.ts';

  let { open = $bindable(false) }: { open?: boolean } = $props();

  // 第一個標題就是文件名稱，對話框已有標題
  const blocks = parseNotices(source).filter(
    (block) => block.kind !== 'heading' || block.level > 1
  );
</script>

<Dialog bind:open title={t('about.links.notices')} width={760}>
  <!-- 內容很長，要能用鍵盤捲動 -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="notices" role="region" aria-label={t('about.links.notices')} tabindex="0">
    {#each blocks as block, i (i)}
      {#if block.kind === 'heading'}
        {#if block.level === 2}<h4>{block.text}</h4>{:else}<h5>{block.text}</h5>{/if}
      {:else if block.kind === 'paragraph'}
        <p>{block.text}</p>
      {:else if block.kind === 'code'}
        <pre>{block.text}</pre>
      {:else}
        <table>
          <thead>
            <tr>
              {#each block.header as cell, c (c)}<th scope="col">{cell}</th>{/each}
            </tr>
          </thead>
          <tbody>
            {#each block.rows as row, r (r)}
              <tr>
                {#each row as cell, c (c)}<td>{cell}</td>{/each}
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    {/each}
  </div>
  {#snippet actions()}
    <Button onclick={() => (open = false)}>{t('common.close')}</Button>
  {/snippet}
</Dialog>

<style>
  .notices {
    display: flex;
    flex-direction: column;
    gap: 12px;
    max-height: min(60vh, 560px);
    overflow-y: auto;
    padding-right: 8px;
    font-size: 13px;
    line-height: 1.6;
    color: var(--ink);
  }
  .notices > * {
    margin: 0;
    flex: none;
    overflow-wrap: anywhere;
  }
  h4 {
    font: var(--text-h3);
    font-size: 15px;
    padding-top: 8px;
  }
  h5 {
    font: var(--text-label);
    padding-top: 4px;
  }
  pre {
    padding: 12px 14px;
    border-radius: var(--radius-md);
    background: var(--bg-subtle);
    font-family: var(--font-mono);
    font-size: 12px;
    white-space: pre-wrap;
  }
  table {
    width: 100%;
    border-collapse: collapse;
  }
  th,
  td {
    padding: 8px 12px 8px 0;
    border-bottom: 1px solid var(--line);
    text-align: left;
    vertical-align: top;
    font-weight: 400;
  }
  th:last-child,
  td:last-child {
    min-width: 96px;
    padding-right: 0;
  }
  .notices:focus-visible {
    outline: 2px solid var(--line-strong);
    outline-offset: 4px;
    border-radius: var(--radius-sm);
  }
  th {
    font: var(--text-label);
    color: var(--ink-muted);
  }
</style>
