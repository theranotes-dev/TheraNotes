// 還原、修改密碼、備份這類不能做到一半的工作進行時，不讓視窗關閉。
// 多數工作都有「正在…」的畫面；在背景進行、畫面上看不出來的，另外給一句說明（note），
// 使用者按關閉時才知道為什麼沒有關。

const working: { note?: string }[] = [];

/** 執行 work 的期間不接受關閉視窗 */
export async function withoutClosing<T>(work: () => Promise<T>, note?: string): Promise<T> {
  const item = { note };
  working.push(item);
  try {
    return await work();
  } finally {
    working.splice(working.indexOf(item), 1);
  }
}

export function isClosingHeld(): boolean {
  return working.length > 0;
}

/** 按關閉時要說明的話；工作本身有畫面時沒有 */
export function closingNote(): string | undefined {
  return working.find((item) => item.note)?.note;
}
