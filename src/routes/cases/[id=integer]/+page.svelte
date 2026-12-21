<!-- 單一個案。骨架先放 1.x 的個案詳細資料，新的個案頁在 #68 取代。 -->
<script lang="ts">
  import { page } from '$app/state';
  import CaseDetail from '#lib/components/CaseDetail.svelte';

  let caseId = $derived(Number(page.params.id));
</script>

{#key caseId}
  <CaseDetail {caseId} />
{/key}
