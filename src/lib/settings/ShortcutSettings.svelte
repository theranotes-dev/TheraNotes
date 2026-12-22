<!-- 設定：快捷鍵（畫布 A24）。僅供查閱，按鍵不能更改 -->
<script lang="ts">
  import { t } from '#lib/i18n/index.svelte.ts';
  import { SHORTCUT_GROUPS } from '#lib/shortcuts.ts';
  import SettingsPane from './SettingsPane.svelte';
  import ShortcutRows from './ShortcutRows.svelte';
</script>

<div class="panes">
  {#each SHORTCUT_GROUPS as group (group.title)}
    <SettingsPane title={t(group.title)}>
      <ShortcutRows items={group.items} />
    </SettingsPane>
  {/each}
</div>

<style>
  .panes {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
</style>
