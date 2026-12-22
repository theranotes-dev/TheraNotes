import { fromClipboard, type NewFile } from './attachments.ts';

type Options = {
  /** 收到貼上的檔案；要處理時自己呼叫 event.preventDefault() */
  onfiles: (files: NewFile[], event: ClipboardEvent) => void;
  /** 這時候要不要接收貼上，例如開著對話框時不接收 */
  accepts: (target: Element | null) => boolean;
};

/** 貼上的快捷鍵，寫在說明文字裡 */
export function pasteKeys(): string {
  return /^Mac/.test(navigator.platform) ? 'Command V' : 'Ctrl V';
}

const elementOf = (event: Event) => (event.target instanceof Element ? event.target : null);

/**
 * 在頁面任何地方貼上檔案。回傳停止接收的函式。
 *
 * macOS 的選單「編輯、貼上」在沒有輸入欄位時會停用，取消 beforepaste 的預設動作才會啟用；
 * Windows 的 WebView2 沒有這個事件。Linux 的 WebKitGTK 不把剪貼簿裡的圖片與檔案交給網頁，
 * 因此貼上在 Linux 沒有作用，仍可拖曳或選擇檔案。
 */
export function listenForPaste({ onfiles, accepts }: Options): () => void {
  function onbeforepaste(event: Event) {
    if (accepts(elementOf(event))) event.preventDefault();
  }
  function onpaste(event: ClipboardEvent) {
    if (!accepts(elementOf(event))) return;
    const files = fromClipboard(event.clipboardData);
    if (files.length > 0) onfiles(files, event);
  }
  window.addEventListener('beforepaste', onbeforepaste);
  window.addEventListener('paste', onpaste);
  return () => {
    window.removeEventListener('beforepaste', onbeforepaste);
    window.removeEventListener('paste', onpaste);
  };
}
