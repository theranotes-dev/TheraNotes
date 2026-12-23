// 另存附件：選擇位置後把附件的內容寫成一般檔案。
import { invoke } from '@tauri-apps/api/core';
import { save } from '@tauri-apps/plugin-dialog';

import { t } from '#lib/i18n/index.svelte.ts';
import { showToast } from '#lib/ui/toast.svelte.ts';
import { attachmentErrorText, type Attachment } from './attachments.ts';

/** 失敗時回傳原因；成功或取消時回傳空字串 */
export async function saveAttachment(item: Attachment): Promise<string> {
  try {
    const path = await save({ defaultPath: item.fileName });
    if (!path) return '';
    await invoke('save_attachment_as', { reference: item.reference, path });
    showToast(t('files.save.done'));
    return '';
  } catch (error) {
    console.error('另存附件失敗:', error);
    return attachmentErrorText(error);
  }
}
