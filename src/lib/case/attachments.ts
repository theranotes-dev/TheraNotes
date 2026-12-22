// 附件頁共用的規則：檔案類型、說明文字、錯誤訊息，以及加入附件的指令。
// 附件的內容存在加密資料庫，後端規則見 src-tauri/src/attachments.rs。
import { invoke } from '@tauri-apps/api/core';

import { errorText } from '#lib/errors.ts';
import { formatBytes, formatYmd, toDate } from '#lib/i18n/format.ts';
import { t } from '#lib/i18n/index.svelte.ts';
import type { Session } from '#lib/types.ts';

/** 附件頁的一列，欄位與後端的 attachments::Entry 相同 */
export type Attachment = {
  /** 參照（attachment:編號/檔名）；1.x 留下、尚未移入資料庫的附件是原本的相對路徑 */
  reference: string;
  /** 尚未移入資料庫的附件沒有編號 */
  id: number | null;
  sessionId: number | null;
  fileName: string;
  mimeType: string | null;
  /** 檔案不見時是 null */
  size: number | null;
  createdAt: string | null;
  /** 從 1.x 移入後，未加密的原檔仍留在舊版附件資料夾 */
  original: boolean;
};

/** 可以加入的類型，與後端 UPLOAD_EXTENSIONS 相同 */
export const UPLOAD_EXTENSIONS = [
  'jpg',
  'jpeg',
  'png',
  'gif',
  'bmp',
  'webp',
  'pdf',
  'txt',
  'doc',
  'docx'
];

/** 新增附件的大小上限，與後端 MAX_UPLOAD_BYTES 相同 */
export const MAX_UPLOAD_BYTES = 10 * 1024 * 1024;

/** 超過這個大小不在程式內預覽（只有 1.x 移入的附件可能遇到），改以外部程式開啟 */
export const MAX_PREVIEW_BYTES = 100 * 1024 * 1024;

export type AttachmentKind = 'image' | 'pdf' | 'word' | 'text' | 'other';

export function kindOf(fileName: string): AttachmentKind {
  const extension = /\.([^.]+)$/.exec(fileName)?.[1].toLowerCase() ?? '';
  if (['jpg', 'jpeg', 'png', 'gif', 'bmp', 'webp'].includes(extension)) return 'image';
  if (extension === 'pdf') return 'pdf';
  if (extension === 'doc' || extension === 'docx') return 'word';
  if (extension === 'txt') return 'text';
  return 'other';
}

/** 圖片與 PDF 於程式內預覽，其他類型以外部程式開啟 */
export function canPreview(item: Attachment): boolean {
  const kind = kindOf(item.fileName);
  return (kind === 'image' || kind === 'pdf') && (item.size ?? 0) <= MAX_PREVIEW_BYTES;
}

export function kindLabel(fileName: string): string {
  return t(`files.kind.${kindOf(fileName)}`);
}

/** 類型、大小、加入日期，例如「PDF · 312 KB · 2026-11-21」 */
export function detailLine(item: Attachment): string {
  const date = item.createdAt ? toDate(item.createdAt) : null;
  return [
    kindLabel(item.fileName),
    item.size === null ? t('files.missing') : formatBytes(item.size),
    date ? formatYmd(date) : item.size === null ? '' : t('files.notImported')
  ]
    .filter(Boolean)
    .join(t('common.separator'));
}

/** 附件屬於哪裡：「個案資料」或那次紀錄的標題 */
export function ownerLabel(item: Attachment, sessions: Session[]): string {
  const session = sessions.find((entry) => entry.id === item.sessionId);
  if (!session) return t('files.owner.case');
  return session.title?.trim() || sessionOption(session);
}

/** 選單裡的紀錄附上日期，同名的紀錄才分得出來 */
export function sessionOption(session: Session): string {
  const date = toDate(session.session_date);
  const title = session.title?.trim() || t('case.records.untitled');
  return date ? t('files.owner.session', { title, date: formatYmd(date) }) : title;
}

/** 對話框的說明：個案、所屬的紀錄、大小 */
export function ownerLine(caseName: string, item: Attachment, sessions: Session[]): string {
  return [
    caseName,
    ownerLabel(item, sessions),
    item.size === null ? t('files.missing') : formatBytes(item.size)
  ].join(t('common.separator'));
}

/** 參照指向資料庫裡的附件；否則是 1.x 留下、尚未移入的檔案路徑 */
export function isStored(reference: string): boolean {
  return reference.startsWith('attachment:');
}

/** 個案欄位（家庭圖）存的參照指向哪一份附件；檔名可能不同，只比對編號 */
export function findByReference(items: Attachment[], reference: string): Attachment | null {
  const id = /^attachment:(\d+)\//.exec(reference)?.[1];
  return items.find((item) => (id ? item.id === Number(id) : item.reference === reference)) ?? null;
}

/** 把後端的錯誤代碼換成說明 */
export function attachmentErrorText(error: unknown): string {
  switch (String(error)) {
    case 'ATTACHMENT_ACCESS':
      return t('files.error.access');
    case 'ATTACHMENT_TOO_LARGE':
      return t('files.error.tooLarge', { size: formatBytes(MAX_UPLOAD_BYTES) });
    case 'ATTACHMENT_TYPE':
      return t('files.error.type');
    case 'ATTACHMENT_CHANGED':
      return t('files.error.changed');
    case 'ATTACHMENT_DAMAGED':
      return t('files.error.damaged');
    case 'ATTACHMENT_NOT_FOUND':
      return t('files.error.notFound');
    case 'ATTACHMENT_DISK_FULL':
      return t('files.error.diskFull');
    case 'ATTACHMENT_NO_PROGRAM':
      return t('files.error.noProgram');
    default:
      return errorText(error);
  }
}

/** 等待加入的檔案：選取或拖曳進來的是磁碟上的路徑，貼上的是檔案內容 */
/** 要加入的檔案：選取或拖曳的有路徑，貼上的有內容。sessionId 是所屬的紀錄 */
export type NewFile =
  { name: string; path: string; sessionId?: number } | { name: string; file: File };

export function fromPath(path: string): NewFile {
  return { name: path.split(/[\\/]/).pop() || path, path };
}

/** 剪貼簿裡的檔案；截圖沒有自己的檔名，以貼上的時間命名 */
export function fromClipboard(data: DataTransfer | null, now = new Date()): NewFile[] {
  return Array.from(data?.files ?? []).map((file) => {
    if (file.name && !/^image\.\w+$/i.test(file.name)) return { name: file.name, file };
    const pad = (value: number) => String(value).padStart(2, '0');
    const stamp =
      `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())} ` +
      `${pad(now.getHours())}${pad(now.getMinutes())}${pad(now.getSeconds())}`;
    const extension = file.type.split('/')[1]?.replace('jpeg', 'jpg') || 'png';
    return { name: `${t('files.pastedName', { time: stamp })}.${extension}`, file };
  });
}

/** 刪除附件或個案失敗的原因；讀寫被擋下時，擋住的是舊版留在磁碟上的原檔 */
export function deleteErrorText(error: unknown): string {
  return String(error) === 'ATTACHMENT_ACCESS'
    ? t('files.error.originalBlocked')
    : attachmentErrorText(error);
}

/** 存入一個檔案，回傳參照。slot 有值時同時寫進個案的該欄位（家庭圖） */
export async function addAttachment(item: NewFile, caseId: number, slot?: string): Promise<string> {
  if ('path' in item) {
    return invoke<string>('add_attachment_file', {
      path: item.path,
      caseId,
      slot,
      sessionId: item.sessionId
    });
  }
  if (item.file.size > MAX_UPLOAD_BYTES) throw 'ATTACHMENT_TOO_LARGE';
  // 標頭只能放 ASCII，檔名裡的中文改寫成 \uXXXX
  const about = JSON.stringify({ caseId, fileName: item.name, slot }).replace(
    /[^\x20-\x7e]/g,
    (char) => `\\u${char.charCodeAt(0).toString(16).padStart(4, '0')}`
  );
  return invoke<string>('add_attachment_bytes', new Uint8Array(await item.file.arrayBuffer()), {
    headers: { 'x-attachment': about }
  });
}

/** 讀出附件的內容；只放在記憶體，不會寫到磁碟 */
export async function readAttachment(item: Attachment): Promise<Uint8Array<ArrayBuffer>> {
  const data = await invoke<ArrayBuffer | number[]>('read_attachment', {
    reference: item.reference
  });
  return new Uint8Array(data as ArrayBuffer);
}

/** 圖片內容的網址；用完要以 URL.revokeObjectURL 釋放 */
export function imageUrl(item: Attachment, bytes: Uint8Array<ArrayBuffer>): string {
  return URL.createObjectURL(new Blob([bytes], { type: item.mimeType ?? 'image/png' }));
}
