<!-- 編輯個案（畫布 A41） -->
<script lang="ts">
  import { page } from '$app/state';
  import CaseForm from '#lib/case/CaseForm.svelte';

  let caseId = $derived(Number(page.params.id));
</script>

{#key caseId}
  <CaseForm {caseId} />
{/key}
