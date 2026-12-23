import { invoke } from '@tauri-apps/api/core';

// 表單草稿：自動儲存的內容交給後端寫進加密資料庫，
// 不再放進 localStorage（那裡是明文，登出或關閉程式後仍留在磁碟上）。

export type DraftKind = 'new_case' | 'edit_case' | 'new_session' | 'edit_session';

/** 草稿屬於哪一份表單，規則與後端 `drafts.rs` 相同 */
export interface DraftTarget {
  kind: DraftKind;
  caseId?: number | null;
  sessionId?: number | null;
}

export interface Draft {
  /** 讀出草稿；沒有草稿時回傳 null */
  load(): Promise<string | null>;
  /** 排入儲存，停止輸入一小段時間後才真正寫入 */
  save(content: string): void;
  /** 把還沒寫入的內容立刻寫入，並等寫到一半的完成。回傳 false 表示寫不進去，內容留著，下次再試 */
  flush(): Promise<boolean>;
  /** 離開表單時呼叫：最後寫入一次，之後不再重試。回傳 false 表示寫不進去 */
  finish(): Promise<boolean>;
  /** 刪除草稿，並取消還沒寫入的內容 */
  discard(): Promise<void>;
}

/** 停止輸入多久後寫入資料庫（毫秒） */
export const SAVE_DELAY_MS = 400;

// 1.6.x 存在 localStorage 的草稿鍵名
const LEGACY_KEY = /^(newCaseForm_autosave|editCaseForm_autosave_\d+|sessionForm_autosave(_\d+)?)$/;

let legacyMove: Promise<void> | null = null;

type Unwritten = Pick<Draft, 'flush'>;

/** 開著的表單裡還沒寫入的草稿，以及其他自動儲存的內容 */
const unwritten = new Set<Unwritten>();

/** 登記自動儲存的內容，關閉程式前也會寫入。回傳取消登記的函式 */
export function trackUnwritten(content: Unwritten): () => void {
  unwritten.add(content);
  return () => void unwritten.delete(content);
}

/** 關閉程式前把還沒寫入的草稿寫入。回傳 false 表示有草稿寫不進去 */
export async function flushDrafts(): Promise<boolean> {
  const results = await Promise.all([...unwritten].map((draft) => draft.flush()));
  return results.every(Boolean);
}

/**
 * 把舊版留在 localStorage 的草稿移進資料庫，成功後清除。
 * 登入後呼叫；同一次執行只會做一次，失敗時保留原狀，下次再試。
 */
export function moveLegacyDrafts(storage: Storage = localStorage): Promise<void> {
  if (!legacyMove) {
    const attempt = moveLegacyDraftsOnce(storage).catch(() => {
      // 不印出錯誤內容以外的東西：草稿本身不能進記錄
      console.error('舊草稿移入資料庫失敗，下次登入時再試');
      if (legacyMove === attempt) legacyMove = null;
    });
    legacyMove = attempt;
  }
  return legacyMove;
}

async function moveLegacyDraftsOnce(storage: Storage): Promise<void> {
  const entries: [string, string][] = [];
  for (let index = 0; index < storage.length; index++) {
    const key = storage.key(index);
    if (key === null || !LEGACY_KEY.test(key)) continue;
    const content = storage.getItem(key);
    if (content !== null) entries.push([key, content]);
  }
  if (entries.length === 0) return;

  await invoke('import_legacy_drafts', { entries });
  // 後端整批寫入成功才會走到這裡。對象已不存在而被略過的草稿也一併清除，
  // 留著只是多一份明文。
  for (const [key] of entries) storage.removeItem(key);
}

/** 只供測試：讓下一次 moveLegacyDrafts 重新執行 */
export function resetLegacyMoveForTests(): void {
  legacyMove = null;
}

/**
 * 建立一份表單的草稿存取。同一份草稿的讀寫會依呼叫順序執行。
 * onresult 在每次寫入後呼叫，讓畫面照實顯示草稿存了沒有。
 */
export function createDraft(
  target: DraftTarget,
  onresult?: (saved: boolean) => void,
  delayMs: number = SAVE_DELAY_MS
): Draft {
  const args = {
    kind: target.kind,
    caseId: target.caseId ?? null,
    sessionId: target.sessionId ?? null
  };
  let pending: string | null = null;
  let timer: ReturnType<typeof setTimeout> | null = null;
  let queue: Promise<unknown> = Promise.resolve();
  /** 捨棄過幾次：捨棄前送出的內容寫入失敗時，不再留著重試 */
  let discards = 0;
  /** 正在進行的寫入 */
  let running: Promise<boolean> | null = null;

  function enqueue<T>(operation: () => Promise<T>): Promise<T> {
    const result = queue.then(operation, operation);
    queue = result.catch(() => undefined);
    return result;
  }

  function cancelTimer() {
    if (timer !== null) {
      clearTimeout(timer);
      timer = null;
    }
  }

  /** 等待寫入的期間程式若直接結束（macOS 從 Dock 結束或登出），由後端補寫 */
  function keep(content: string) {
    invoke<void>('keep_draft', { ...args, content }).catch(() => undefined);
  }

  function flush(): Promise<boolean> {
    cancelTimer();
    if (pending === null) return running ?? Promise.resolve(true);
    const content = pending;
    pending = null;
    const writing = write(content).then((saved) => {
      if (running === writing) running = null;
      if (saved && pending === null && running === null) unwritten.delete(draft);
      return saved;
    });
    running = writing;
    return writing;
  }

  async function write(content: string): Promise<boolean> {
    const generation = discards;
    let saved = true;
    try {
      await enqueue(() => invoke<void>('save_draft', { ...args, content }));
    } catch {
      // 不印出錯誤內容：可能帶有草稿的文字
      console.error('草稿暫存失敗');
      saved = false;
      if (pending === null && generation === discards) pending = content;
    }
    if (generation === discards) onresult?.(saved);
    return saved;
  }

  const draft: Draft = {
    async load() {
      await moveLegacyDrafts();
      return enqueue(() => invoke<string | null>('load_draft', args));
    },
    save(content: string) {
      pending = content;
      keep(content);
      unwritten.add(draft);
      cancelTimer();
      timer = setTimeout(() => void flush(), delayMs);
    },
    flush,
    async finish() {
      const saved = await flush();
      cancelTimer();
      pending = null;
      unwritten.delete(draft);
      return saved;
    },
    discard() {
      cancelTimer();
      pending = null;
      unwritten.delete(draft);
      discards += 1;
      return enqueue(() => invoke<void>('discard_draft', args))
        .catch(() => {
          console.error('草稿清除失敗');
        })
        .then(() => {
          // 等待捨棄的期間又輸入的內容，後端會連同舊的一起清掉，再交給它一次
          if (pending !== null) keep(pending);
        });
    }
  };
  return draft;
}
