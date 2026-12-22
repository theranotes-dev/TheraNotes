import { beforeEach, describe, expect, it, vi } from 'vitest';

const getDocument = vi.fn();
vi.mock('pdfjs-dist/legacy/build/pdf.min.mjs', () => ({
  GlobalWorkerOptions: {},
  getDocument: (options: unknown) => getDocument(options)
}));
vi.mock('pdfjs-dist/legacy/build/pdf.worker.min.mjs?url', () => ({ default: '/worker.mjs' }));

import { openPdf, PdfPasswordError } from './pdf.ts';

const destroy = vi.fn();
const failWith = (name: string) =>
  getDocument.mockReturnValue({
    promise: Promise.reject(Object.assign(new Error(name), { name })),
    destroy
  });

beforeEach(() => {
  getDocument.mockReset();
  destroy.mockReset();
});

describe('openPdf', () => {
  it('打不開時釋放內容', async () => {
    failWith('InvalidPDFException');
    await expect(openPdf(new Uint8Array(1))).rejects.toThrow('InvalidPDFException');
    expect(destroy).toHaveBeenCalledTimes(1);
  });

  it('需要密碼的 PDF 有自己的錯誤，也釋放內容', async () => {
    failWith('PasswordException');
    await expect(openPdf(new Uint8Array(1))).rejects.toBeInstanceOf(PdfPasswordError);
    expect(destroy).toHaveBeenCalledTimes(1);
  });

  it('打得開時保留內容', async () => {
    const document = { numPages: 1 };
    getDocument.mockReturnValue({ promise: Promise.resolve(document), destroy });
    expect(await openPdf(new Uint8Array(1))).toBe(document);
    expect(destroy).not.toHaveBeenCalled();
  });
});
