// 於程式內顯示 PDF（附件預覽）。pdf.js 只在第一次開啟 PDF 時載入。
// 用 legacy 版本：較舊的 macOS 與 Linux 的系統 WebView 缺少新版語法，這個版本附上了補足的程式。
import type { PDFDocumentProxy } from 'pdfjs-dist';

export type PdfDocument = PDFDocumentProxy;

/** PDF 需要密碼才能開啟 */
export class PdfPasswordError extends Error {}

let library: Promise<typeof import('pdfjs-dist')> | null = null;

async function load(): Promise<typeof import('pdfjs-dist')> {
  const [pdfjs, worker] = await Promise.all([
    import('pdfjs-dist/legacy/build/pdf.min.mjs'),
    import('pdfjs-dist/legacy/build/pdf.worker.min.mjs?url')
  ]);
  pdfjs.GlobalWorkerOptions.workerSrc = worker.default;
  return pdfjs;
}

/** 開啟 PDF；用完要呼叫 closePdf 釋放記憶體。bytes 會交給背景執行緒，之後不可再使用 */
export async function openPdf(bytes: Uint8Array<ArrayBuffer>): Promise<PdfDocument> {
  library ??= load();
  let pdfjs: typeof import('pdfjs-dist');
  try {
    pdfjs = await library;
  } catch (error) {
    library = null;
    throw error;
  }
  const folder = (name: string) => new URL(`pdfjs/${name}/`, document.baseURI).href;
  const task = pdfjs.getDocument({
    data: bytes,
    cMapUrl: folder('cmaps'),
    standardFontDataUrl: folder('standard_fonts'),
    iccUrl: folder('iccs'),
    wasmUrl: folder('wasm'),
    useWasm: false,
    // PDF 內的互動表單與程式碼一律不執行
    enableXfa: false
  });
  try {
    return await task.promise;
  } catch (error) {
    // 打不開的也要釋放，否則內容會留在背景執行緒直到程式關閉
    void task.destroy();
    if (error instanceof Error && error.name === 'PasswordException') {
      throw new PdfPasswordError();
    }
    throw error;
  }
}

export async function closePdf(document: PdfDocument): Promise<void> {
  await document.loadingTask.destroy();
}
