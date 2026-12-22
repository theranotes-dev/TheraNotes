import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

import type { Session } from '#lib/types.ts';
import {
  addAttachment,
  attachmentErrorText,
  canPreview,
  detailLine,
  findByReference,
  fromClipboard,
  fromPath,
  kindOf,
  MAX_UPLOAD_BYTES,
  ownerLine,
  type Attachment
} from './attachments.ts';

const plain = (text: string) => text.replace(/\s+/g, ' ');

function attachment(changes: Partial<Attachment> = {}): Attachment {
  return {
    reference: 'attachment:5/知情同意書.pdf',
    id: 5,
    sessionId: null,
    fileName: '知情同意書.pdf',
    mimeType: 'application/pdf',
    size: 312 * 1024,
    createdAt: '2026-11-21 14:05:00',
    original: false,
    ...changes
  };
}
const sessions = [
  { id: 1, title: '初談' },
  { id: 2, title: '' }
] as Session[];

beforeEach(() => {
  invoke.mockReset();
  invoke.mockResolvedValue('attachment:9/x');
});

describe('附件的類型與說明', () => {
  it('依副檔名分類，大小寫不拘', () => {
    expect(kindOf('家庭圖.PNG')).toBe('image');
    expect(kindOf('a.b.pdf')).toBe('pdf');
    expect(kindOf('轉介單.docx')).toBe('word');
    expect(kindOf('筆記.txt')).toBe('text');
    expect(kindOf('沒有副檔名')).toBe('other');
  });

  it('只有圖片與 PDF 於程式內預覽，太大的除外', () => {
    expect(canPreview(attachment())).toBe(true);
    expect(canPreview(attachment({ fileName: '轉介單.docx' }))).toBe(false);
    expect(canPreview(attachment({ size: 200 * 1024 * 1024 }))).toBe(false);
  });

  it('清單說明是類型、大小與加入日期', () => {
    expect(plain(detailLine(attachment()))).toBe('PDF · 312 KB · 2026-11-21');
    // 1.x 留下、還沒移入資料庫的附件
    const legacy = { id: null, reference: 'attachments/甲/a.pdf', createdAt: null };
    expect(plain(detailLine(attachment(legacy)))).toBe('PDF · 312 KB · 尚未移入資料庫');
    expect(plain(detailLine(attachment({ ...legacy, size: null })))).toBe('PDF · 找不到檔案');
  });

  it('對話框說明寫出屬於哪一次紀錄', () => {
    expect(plain(ownerLine('葉○珍', attachment(), sessions))).toBe('葉○珍 · 個案資料 · 312 KB');
    expect(plain(ownerLine('葉○珍', attachment({ sessionId: 1 }), sessions))).toContain('初談');
    expect(plain(ownerLine('葉○珍', attachment({ sessionId: 2 }), sessions))).toContain('未命名');
  });

  it('家庭圖欄位的參照只比對編號', () => {
    const items = [attachment(), attachment({ id: 51, reference: 'attachment:51/b.png' })];
    expect(findByReference(items, 'attachment:5/改過的檔名.pdf')).toBe(items[0]);
    expect(findByReference(items, 'attachment:51/b.png')).toBe(items[1]);
    expect(findByReference(items, 'attachment:6/c.png')).toBeNull();
  });

  it('錯誤代碼換成說明，不認得的照原樣', () => {
    expect(attachmentErrorText('ATTACHMENT_TOO_LARGE')).toBe('超過 10 MB 的上限。');
    expect(attachmentErrorText('資料庫未連接或未解鎖')).toBe('資料庫未連接或未解鎖');
  });
});

describe('加入附件', () => {
  it('選取的檔案只傳路徑，Windows 與其他平台的路徑都取得檔名', async () => {
    expect(fromPath('C:\\文件\\同意書.pdf').name).toBe('同意書.pdf');
    await addAttachment(fromPath('/home/me/同意書.pdf'), 3, 'family_genogram');
    expect(invoke).toHaveBeenCalledWith('add_attachment_file', {
      path: '/home/me/同意書.pdf',
      caseId: 3,
      slot: 'family_genogram'
    });
  });

  it('貼上的截圖以時間命名，其他檔案保留檔名', () => {
    const files = [
      new File(['a'], 'image.png', { type: 'image/png' }),
      new File(['b'], '家庭圖.jpg', { type: 'image/jpeg' })
    ];
    const pasted = fromClipboard(
      { files } as unknown as DataTransfer,
      new Date(2026, 11, 22, 9, 5, 7)
    );
    expect(pasted.map((entry) => entry.name)).toEqual([
      '貼上的圖片 2026-12-22 090507.png',
      '家庭圖.jpg'
    ]);
    expect(fromClipboard(null)).toEqual([]);
  });

  it('貼上的內容以二進位傳送，標頭只有 ASCII 且可還原檔名', async () => {
    const file = new File([new Uint8Array([1, 2, 3])], '家庭圖🙂.png');
    await addAttachment({ name: file.name, file }, 3);
    const [command, body, options] = invoke.mock.calls[0];
    expect(command).toBe('add_attachment_bytes');
    expect([...(body as Uint8Array)]).toEqual([1, 2, 3]);
    const header = (options as { headers: Record<string, string> }).headers['x-attachment'];
    expect(header).toMatch(/^[\x20-\x7e]+$/);
    expect(JSON.parse(header)).toEqual({ caseId: 3, fileName: '家庭圖🙂.png' });
  });

  it('貼上的檔案太大時不讀取也不傳送', async () => {
    const file = { name: 'a.pdf', size: MAX_UPLOAD_BYTES + 1 } as File;
    await expect(addAttachment({ name: 'a.pdf', file }, 3)).rejects.toBe('ATTACHMENT_TOO_LARGE');
    expect(invoke).not.toHaveBeenCalled();
  });
});
