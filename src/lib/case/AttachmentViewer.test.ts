import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ save: vi.fn() }));
const openPdf = vi.fn();
vi.mock('#lib/pdf/pdf.ts', () => ({
  PdfPasswordError: class extends Error {},
  openPdf: (...args: unknown[]) => openPdf(...args),
  closePdf: vi.fn()
}));

import { PdfPasswordError } from '#lib/pdf/pdf.ts';
import AttachmentViewer from './AttachmentViewer.svelte';
import type { Attachment } from './attachments.ts';

const word: Attachment = {
  reference: 'attachment:7/轉介單.docx',
  id: 7,
  sessionId: null,
  fileName: '轉介單.docx',
  mimeType: null,
  size: 2048,
  createdAt: '2026-11-21 14:05:00',
  original: false
};
const pdf: Attachment = {
  ...word,
  reference: 'attachment:8/評估.pdf',
  id: 8,
  fileName: '評估.pdf'
};
const image: Attachment = { ...word, reference: 'attachment:9/圖.png', id: 9, fileName: '圖.png' };

const onfailed = vi.fn();
const show = (item: Attachment) =>
  render(AttachmentViewer, { item, caseName: '葉○珍', sessions: [], onfailed });
const opened = () => invoke.mock.calls.filter(([command]) => command === 'open_attachment');

beforeEach(() => {
  localStorage.clear();
  for (const mock of [invoke, onfailed, openPdf]) mock.mockReset();
  invoke.mockImplementation(async (command: string) =>
    command === 'read_attachment' ? new ArrayBuffer(4) : null
  );
  vi.stubGlobal(
    'Image',
    class {
      src = '';
      naturalWidth = 400;
      naturalHeight = 300;
      decode = async () => {};
    }
  );
  URL.createObjectURL = vi.fn(() => 'blob:圖');
  URL.revokeObjectURL = vi.fn();
});

describe('以外部程式開啟', () => {
  it('先說明再開啟；取消時不開啟', async () => {
    show(word);
    const dialog = await screen.findByRole('dialog', { name: '以外部程式開啟「轉介單.docx」？' });
    expect(within(dialog).getByText('Word 檔案需以電腦上的其他程式開啟。')).toBeInTheDocument();
    await fireEvent.click(within(dialog).getByRole('button', { name: '取消' }));
    expect(opened()).toHaveLength(0);
    expect(dialog).not.toHaveAttribute('open');
  });

  it('選了不再提醒，之後直接開啟，失敗時交給外層說明', async () => {
    const first = show(word);
    await fireEvent.click(await screen.findByLabelText('不再提醒'));
    await fireEvent.click(screen.getByRole('button', { name: '開啟' }));
    await waitFor(() => expect(opened()).toHaveLength(1));
    first.unmount();

    invoke.mockRejectedValue('ATTACHMENT_NO_PROGRAM');
    show(word);
    await waitFor(() => expect(onfailed).toHaveBeenCalled());
    expect(onfailed.mock.calls[0][0]).toContain('沒有可開啟此檔案的程式');
    expect(screen.queryByLabelText('不再提醒')).not.toBeInTheDocument();
  });

  it('開啟失敗時不記住不再提醒，對話框說明原因', async () => {
    invoke.mockRejectedValue('ATTACHMENT_NO_PROGRAM');
    show(word);
    await fireEvent.click(await screen.findByLabelText('不再提醒'));
    await fireEvent.click(screen.getByRole('button', { name: '開啟' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('無法開啟附件');
    expect(localStorage).toHaveLength(0);
  });
});

describe('預覽', () => {
  it('圖片於程式內顯示，可縮放，按數字回到 100%', async () => {
    const view = show(image);
    expect(await screen.findByRole('img', { name: '圖.png' })).toHaveAttribute('src', 'blob:圖');
    expect(opened()).toHaveLength(0);
    await fireEvent.click(screen.getByRole('button', { name: '放大' }));
    await fireEvent.keyDown(window, { key: '+' });
    const middle = screen.getByRole('button', { name: /回到 100%/ });
    expect(middle).toHaveTextContent('150%');
    expect(middle).toHaveAttribute('aria-pressed', 'false');
    await fireEvent.click(middle);
    expect(middle).toHaveTextContent('100%');
    view.unmount();
    expect(URL.revokeObjectURL).toHaveBeenCalledWith('blob:圖');
  });

  it('PDF 設有密碼時說明，並可改以外部程式開啟', async () => {
    openPdf.mockRejectedValue(new PdfPasswordError());
    show(pdf);
    expect(await screen.findByText(/此 PDF 設有密碼/)).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: '以外部程式開啟' }));
    const dialog = await screen.findByRole('dialog', { name: '以外部程式開啟「評估.pdf」？' });
    await fireEvent.click(within(dialog).getByRole('button', { name: '開啟' }));
    expect(opened()[0][1]).toEqual({ reference: 'attachment:8/評估.pdf' });
  });

  it('內容損壞時說明原因', async () => {
    invoke.mockRejectedValue('ATTACHMENT_DAMAGED');
    show(image);
    expect(await screen.findByText(/附件內容與存入時不一致/)).toBeInTheDocument();
  });
});
