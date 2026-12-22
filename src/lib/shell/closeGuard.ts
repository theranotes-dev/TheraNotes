// 還原、修改密碼、備份這類不能做到一半的工作進行時，不讓視窗關閉。
// 這些工作都有「正在…」的畫面，做完後才接受關閉。

let working = 0;

/** 執行 work 的期間不接受關閉視窗 */
export async function withoutClosing<T>(work: () => Promise<T>): Promise<T> {
  working++;
  try {
    return await work();
  } finally {
    working--;
  }
}

export function isClosingHeld(): boolean {
  return working > 0;
}
