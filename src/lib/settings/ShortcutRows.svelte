<!-- 一組快捷鍵（畫布 A24）：左邊是功能，右邊是按鍵。設定頁與 F1 視窗共用 -->
<script lang="ts">
  import { t } from '#lib/i18n/index.svelte.ts';
  import { shortcutKeys, type SHORTCUT_GROUPS } from '#lib/shortcuts.ts';

  type Props = { items: (typeof SHORTCUT_GROUPS)[number]['items'] };
  let { items }: Props = $props();
</script>

<dl>
  {#each items as item (item.id)}
    <div class="shortcut">
      <dt>{t(item.label)}</dt>
      <dd>
        {#each shortcutKeys(item.id) as key (key)}
          <kbd class="tn-kbd">{key}</kbd>
        {/each}
      </dd>
    </div>
  {/each}
</dl>

<style>
  dl {
    margin: 0;
  }
  .shortcut {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 9px 0;
  }
  .shortcut + .shortcut {
    border-top: 1px solid var(--line);
  }
  dt {
    flex: 1;
    min-width: 0;
    font-size: 14px;
  }
  dd {
    display: flex;
    flex: none;
    gap: 4px;
    margin: 0;
  }
</style>
