<!-- 另存檔案（設計系統 tn-expand）：選擇位置後把附件的內容寫成一般檔案。 -->
<script lang="ts">
  import { t } from '#lib/i18n/index.svelte.ts';
  import type { Attachment } from './attachments.ts';
  import { saveAttachment } from './saveAttachment.ts';

  type Props = { item: Attachment; onfailed: (text: string) => void };
  let { item, onfailed }: Props = $props();

  let busy = $state(false);

  async function saveAs() {
    busy = true;
    onfailed('');
    const reason = await saveAttachment(item);
    if (reason) onfailed(reason);
    busy = false;
  }
</script>

<button
  type="button"
  class="tn-expand"
  aria-label={t('files.save.label', { name: item.fileName })}
  title={t('files.save')}
  disabled={busy || item.size === null}
  onclick={() => void saveAs()}
>
  <svg
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="2"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <path d="M12 4v11M7.5 10.5 12 15l4.5-4.5M5 19.5h14" />
  </svg>
  <span class="tn-expand-label">{t('files.save')}</span>
</button>
