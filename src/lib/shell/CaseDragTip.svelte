<!-- 拖曳個案時跟著滑鼠的說明：姓名，以及放開後會發生什麼事（畫布 A110、A121）。 -->
<script lang="ts">
  import { t } from '#lib/i18n/index.svelte.ts';
  import { caseDrag } from './caseDrag.svelte.ts';

  let caption = $derived.by(() => {
    const effect = caseDrag.effect;
    switch (effect?.kind) {
      case 'join':
        return t('sidebarDrag.join', { group: effect.group });
      case 'move':
        return t('sidebarDrag.move', { group: effect.group });
      case 'leave':
        return t('sidebarDrag.leave', { group: effect.group });
      case 'already':
        return effect.group === null
          ? t('sidebarDrag.alreadyPinned')
          : t('sidebarDrag.alreadyIn', { group: effect.group });
      case 'pin':
        return t('case.more.pin');
      case 'unpin':
        return t('case.more.unpin');
      case 'newGroup':
        return t('sidebar.group.new');
      case 'reorder':
        return t('sidebarDrag.reorder');
      default:
        return '';
    }
  });
</script>

{#if caseDrag.current}
  <div
    class="tip"
    aria-hidden="true"
    style:left="{caseDrag.current.x + 14}px"
    style:top="{caseDrag.current.y + 16}px"
  >
    <b>{caseDrag.current.item.name}</b>
    {#if caption}<span>{caption}</span>{/if}
  </div>
{/if}

<style>
  .tip {
    position: fixed;
    z-index: 70;
    display: flex;
    flex-direction: column;
    max-width: 260px;
    padding: 8px 14px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-lg, var(--shadow-md));
    font-size: 14px;
    line-height: 1.5;
    pointer-events: none;
  }
  .tip span {
    font-size: 13px;
    color: var(--ink-muted);
  }
  :global(html.dragging-case),
  :global(html.dragging-case *) {
    cursor: grabbing !important;
    user-select: none;
    -webkit-user-select: none;
  }
</style>
