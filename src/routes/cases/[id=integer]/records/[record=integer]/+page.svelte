<!-- 修改紀錄（畫布 A6） -->
<script lang="ts">
  import { page } from '$app/state';
  import RecordEditor from '#lib/case/RecordEditor.svelte';

  let caseId = $derived(Number(page.params.id));
  let sessionId = $derived(Number(page.params.record));
</script>

{#key `${caseId}/${sessionId}`}
  <RecordEditor {caseId} {sessionId} />
{/key}
