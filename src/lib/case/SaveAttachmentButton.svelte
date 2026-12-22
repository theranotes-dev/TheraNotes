<!-- 另存檔案（設計系統 tn-expand）：選擇位置後把附件的內容寫成一般檔案。 -->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { save } from '@tauri-apps/plugin-dialog';

  import { t } from '#lib/i18n/index.svelte.ts';
  import { showToast } from '#lib/ui/toast.svelte.ts';
  import { attachmentErrorText, type Attachment } from './attachments.ts';

  type Props = { item: Attachment; onfailed: (text: string) => void };
  let { item, onfailed }: Props = $props();

  let busy = $state(false);

  async function saveAs() {
    busy = true;
    onfailed('');
    try {
      const path = await save({ defaultPath: item.fileName });
      if (!path) return;
      await invoke('save_attachment_as', { reference: item.reference, path });
      showToast(t('files.save.done'));
    } catch (error) {
      console.error('另存附件失敗:', error);
      onfailed(attachmentErrorText(error));
    } finally {
      busy = false;
    }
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
