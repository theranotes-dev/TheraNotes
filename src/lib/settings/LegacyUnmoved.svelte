<!-- 說明哪些 1.x 的附件沒有移入資料庫：找不到檔案的，以及檔案還在但沒有移入的。都沒有時不顯示。 -->
<script lang="ts">
  import { plural } from '#lib/i18n/index.svelte.ts';

  let { missing, failed }: { missing: number; failed: number } = $props();
</script>

{#if missing > 0}<p>{plural('legacyCleanup.missing', missing)}</p>{/if}
{#if failed > 0}<p>{plural('legacyCleanup.notMoved', failed)}</p>{/if}
