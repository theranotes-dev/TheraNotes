// 加入附件的進度，依個案分開。放在分頁之外：檔案多時使用者可能先去看另一位個案，
// 剩下的檔案仍要存到原本的個案，回到該個案時也看得到進度與結果。
import { plural, t } from '#lib/i18n/index.svelte.ts';
import { withoutClosing } from '#lib/shell/closeGuard.ts';
import { showProblem, showToast } from '#lib/ui/toast.svelte.ts';
import { addAttachment, attachmentErrorText, type NewFile } from './attachments.ts';

export type Rejected = { name: string; reason: string };

export class CaseUploads {
  /** 進行中的數量；沒有在加入時是 null */
  progress = $state<{ done: number; total: number } | null>(null);
  /** 上一批沒有加入的檔案與原因 */
  rejected = $state.raw<Rejected[]>([]);

  readonly #caseId: number;
  #waiting: NewFile[] = [];
  /** 正在顯示這位個案的頁面，加入後要重新讀取清單 */
  readonly #pages = new Set<() => Promise<void> | void>();
  /** 正在顯示的附件分頁數；沒有時使用者看不到清單，結果的訊息要附上姓名 */
  #tabs = 0;
  /** 個案已刪除，不再加入也不再回報 */
  #gone = false;

  constructor(caseId: number) {
    this.#caseId = caseId;
  }

  /** 個案頁顯示期間登記重新讀取的動作，回傳取消登記的函式 */
  watch(refresh: () => Promise<void> | void): () => void {
    this.#pages.add(refresh);
    return () => this.#pages.delete(refresh);
  }

  /** 附件分頁開始顯示，回傳離開時要呼叫的函式 */
  show(): () => void {
    this.#tabs += 1;
    return () => (this.#tabs -= 1);
  }

  /** 個案刪除後呼叫：還沒加入的檔案不再處理 */
  drop() {
    this.#gone = true;
    this.#waiting = [];
  }

  /** 加入檔案；正在加入時排到後面。caseName 用在使用者已離開附件分頁時的訊息 */
  async add(files: NewFile[], caseName: string): Promise<void> {
    // 加到一半關閉視窗，剩下的檔案就不見了
    await withoutClosing(() => this.#addAll(files, caseName), t('files.closingHeld'));
  }

  async #addAll(files: NewFile[], caseName: string): Promise<void> {
    if (files.length === 0) return;
    this.#waiting.push(...files);
    if (this.progress) {
      this.progress.total += files.length;
      return;
    }
    this.rejected = [];
    this.progress = { done: 0, total: files.length };
    const refused: Rejected[] = [];
    let added = 0;
    // 重新讀取清單時又有檔案進來的話，繼續加入
    while (this.#waiting.length > 0) {
      for (let file = this.#waiting.shift(); file; file = this.#waiting.shift()) {
        try {
          await addAttachment(file, this.#caseId);
          added += 1;
        } catch (error) {
          console.error('加入附件失敗:', error);
          refused.push({ name: file.name, reason: attachmentErrorText(error) });
        }
        this.progress.done += 1;
      }
      await this.#refresh();
    }
    this.progress = null;
    if (this.#gone) return;
    this.rejected = refused;
    this.#report(added, refused.length, caseName);
  }

  async #refresh() {
    for (const refresh of [...this.#pages]) {
      try {
        await refresh();
      } catch (error) {
        console.error('重新讀取附件失敗:', error);
      }
    }
  }

  /** 沒有加入的檔案由分頁說明；使用者已離開附件分頁時改用附上姓名的訊息 */
  #report(added: number, refused: number, name: string) {
    if (this.#tabs > 0) {
      if (added > 0) showToast(plural('files.added', added));
      return;
    }
    if (added > 0) showToast(plural('files.away.added', added, { name }));
    if (refused > 0) {
      showProblem(plural('files.away.rejected', refused, { name }), t('files.away.rejected.next'));
    }
  }
}

const all = new Map<number, CaseUploads>();

/** 這位個案的加入進度 */
export function uploadsOf(caseId: number): CaseUploads {
  let own = all.get(caseId);
  if (!own) {
    own = new CaseUploads(caseId);
    all.set(caseId, own);
  }
  return own;
}

/** 個案刪除後清掉進度與結果：資料庫會重複使用編號，不可讓下一位個案看到 */
export function forgetUploads(caseId: number) {
  all.get(caseId)?.drop();
  all.delete(caseId);
}
