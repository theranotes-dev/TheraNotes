<!-- 收合或展開側欄、個案清單的按鈕（畫布 A157、A159）。圖示的箭頭指向移動的方向。 -->
<script lang="ts">
  import '#lib/case/case.css';
  import { t } from '#lib/i18n/index.svelte.ts';
  import { shortcutText } from '#lib/shortcuts.ts';
  import { togglePane, type Pane } from './panes.svelte.ts';

  type Props = {
    pane: Pane;
    /** 目前是展開的，按下後收合 */
    expanded: boolean;
    /** 收合成圖示的側欄裡，按鈕與其他圖示一樣大 */
    large?: boolean;
  };
  let { pane, expanded, large = false }: Props = $props();

  let label = $derived(
    pane === 'sidebar'
      ? t(expanded ? 'nav.collapse' : 'nav.expand')
      : t(expanded ? 'clientList.collapse' : 'clientList.expand')
  );
  let keys = $derived(shortcutText(pane === 'sidebar' ? 'toggleSidebar' : 'toggleClientList'));
</script>

<button
  type="button"
  class={['cp-ibtn toggle', large && 'large']}
  data-pane-toggle={pane}
  aria-label={label}
  aria-expanded={expanded ? 'true' : 'false'}
  title="{label} {keys}"
  onclick={() => void togglePane(pane)}
>
  <svg class="cp-i" viewBox="0 0 24 24" aria-hidden="true">
    {#if pane === 'sidebar'}
      <rect x="3.5" y="4.5" width="17" height="15" rx="2.5" />
      <path
        d={expanded ? 'M9 4.5v15M15.5 9.5 13 12l2.5 2.5' : 'M9 4.5v15M13 9.5l2.5 2.5-2.5 2.5'}
      />
    {:else}
      <path
        d={expanded
          ? 'M4 6h9M4 12h9M4 18h9M20.5 8.5 17 12l3.5 3.5'
          : 'M4 6h9M4 12h9M4 18h9M17 8.5l3.5 3.5-3.5 3.5'}
      />
    {/if}
  </svg>
</button>

<style>
  .toggle {
    width: 32px;
    height: 32px;
  }
  .toggle.large {
    width: 40px;
    height: 40px;
  }
  .toggle svg {
    width: 20px;
    height: 20px;
  }
  /* aria-expanded 只是狀態，不像選單的按鈕要保持按下的樣子 */
  .toggle[aria-expanded='true']:not(:hover) {
    background: transparent;
    color: var(--ink-muted);
  }
</style>
