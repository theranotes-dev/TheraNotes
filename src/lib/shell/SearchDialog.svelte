<!-- Ctrl F 搜尋視窗（畫布 A26）。每次開啟都重新讀取，關閉後不留下結果 -->
<script lang="ts">
  import { t } from '#lib/i18n/index.svelte.ts';
  import Dialog from '#lib/ui/Dialog.svelte';
  import { search } from './search.svelte.ts';
  import SearchPanel from './SearchPanel.svelte';
</script>

<Dialog bind:open={search.open} bare top width={600} label={t('search.title')}>
  {#if search.open}
    <SearchPanel bind:query={search.query} onclose={() => (search.open = false)} />
  {/if}
</Dialog>
