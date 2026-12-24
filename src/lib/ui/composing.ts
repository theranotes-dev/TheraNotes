// 用注音、拼音這類輸入法組字時，按鍵屬於輸入法：Enter 是選字，Esc 是取消組字，不可當成儲存或取消。
//
// 組字中的按鍵有 isComposing，或 keyCode 是 229。但 Mac 的 WebKit 會先結束組字，才送出讓它結束的那個按鍵，
// 這時兩者都看不出來，所以組字剛結束時的按鍵也算輸入法的。所有處理 Enter 與 Esc 的輸入框都用這裡判斷。

/** 組字結束後多久以內的按鍵仍算輸入法的（毫秒）。人不會在這麼短的時間內再按一次 */
const JUST_ENDED_MS = 50;

let justEnded = false;
let endedAt = -Infinity;
let timer: ReturnType<typeof setTimeout> | undefined;

if (typeof window !== 'undefined') {
  window.addEventListener(
    'compositionend',
    (event) => {
      endedAt = event.timeStamp;
      justEnded = true;
      clearTimeout(timer);
      timer = setTimeout(() => (justEnded = false), JUST_ENDED_MS);
    },
    true
  );
}

/** 這個按鍵是輸入法在用的 */
export function isInputMethodKey(event: KeyboardEvent): boolean {
  if (event.isComposing || event.keyCode === 229 || justEnded) return true;
  // 畫面忙碌而晚了才處理到：按下的時間比組字結束更早，就是讓它結束的那個按鍵
  return event.timeStamp < endedAt;
}
