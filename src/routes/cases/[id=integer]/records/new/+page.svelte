<!-- 新增紀錄（畫布 A6） -->
<script lang="ts">
  import { page } from '$app/state';
  import RecordEditor from '#lib/case/RecordEditor.svelte';

  let caseId = $derived(Number(page.params.id));
</script>

{#key caseId}
  <RecordEditor {caseId} />
{/key}
