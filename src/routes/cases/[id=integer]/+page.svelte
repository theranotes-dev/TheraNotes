<!-- 單一個案（畫布 A1 右側、A10、A11） -->
<script lang="ts">
  import { page } from '$app/state';
  import CasePage from '#lib/case/CasePage.svelte';

  let caseId = $derived(Number(page.params.id));
</script>

{#key caseId}
  <CasePage {caseId} />
{/key}
