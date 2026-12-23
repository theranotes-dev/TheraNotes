// 在個案頁點選資料直接修改（畫布 A150 至 A154）：每種欄位怎麼改、儲存與復原、寫到一半的長篇文字。
// 畫面在 CaseValue.svelte（一個欄位）與 ScheduleEditor.svelte（固定時段）。
import { invoke } from '@tauri-apps/api/core';

import { createDraft, type Draft } from '#lib/drafts.ts';
import { errorText } from '#lib/errors.ts';
import { t } from '#lib/i18n/index.svelte.ts';
import { notifyCasesChanged, openCase } from '#lib/navigation.ts';
import type { Case } from '#lib/types.ts';
import { showProblem } from '#lib/ui/toast.svelte.ts';
import { showUndoable } from '#lib/ui/undo.ts';
import { formatHashTags, parseHashTags } from '#lib/utils/tagUtils.ts';
import { controlOf, genderOptions } from './caseForm.ts';
import { fieldLabel, panelTitle, type FieldName } from './caseView.ts';
import { optionsOf, valueText } from './values.ts';

/** 欄位名稱與要存入的內容；null 是清空。與後端 case_edit.rs 相同 */
export type CaseChanges = Record<string, string | number | null>;

export type EditKind =
  'text' | 'date' | 'long' | 'tags' | 'choice' | 'status' | 'schedule' | 'file';

/** 點選這個欄位後怎麼修改；null 是不能修改（請假次數由行事曆計算） */
export function editKindOf(field: FieldName): EditKind | null {
  switch (field) {
    case 'leave_count':
      return null;
    case 'case_status':
      return 'status';
    case 'schedule':
      return 'schedule';
    case 'case_tags':
      return 'tags';
    case 'is_recorded':
      return 'choice';
  }
  switch (controlOf(field)) {
    case 'date':
      return 'date';
    case 'textarea':
      return 'long';
    case 'file':
      return 'file';
    case 'seg':
    case 'select':
      return 'choice';
    default:
      return 'text';
  }
}

/** 直接在原處打字的欄位；其他的開啟選單或小視窗 */
export function isTyped(kind: EditKind | null): boolean {
  return kind === 'text' || kind === 'date' || kind === 'long' || kind === 'tags';
}

export type Choice = { value: string | number; label: string; checked: boolean };

/** 選項欄位的選單。舊資料的其他寫法排在最前面，不會因為打開選單就看不到原本的值 */
export function choicesOf(item: Case, field: FieldName): Choice[] {
  if (field === 'is_recorded') {
    const recorded = item.is_recorded === 1;
    return [
      { value: 1, label: t('case.value.yes'), checked: recorded },
      { value: 0, label: t('case.value.no'), checked: !recorded }
    ];
  }
  const current = field === 'schedule' ? '' : String(item[field] ?? '');
  const known = optionsOf(field);
  const values =
    field === 'gender'
      ? genderOptions(current)
      : current && !known.includes(current)
        ? [current, ...known]
        : known;
  return values.map((value) => ({
    value,
    label: field === 'gender' && !value ? t('caseForm.gender.none') : valueText(field, value),
    checked: value === current
  }));
}

/** 比較與存入前的整理：前後的空白不算，只有空白等於沒有填。長篇文字的排版照原樣保留 */
export function tidy(kind: EditKind | null, text: string): string {
  if (kind === 'tags') return formatHashTags(parseHashTags(text));
  if (kind === 'long') return text.trim() ? text : '';
  return text.trim();
}

/** 訊息裡的欄位名稱。緊急聯絡人與相關人員的「姓名」「電話」要說是誰的 */
export function fullLabel(field: FieldName): string {
  if (field === 'name') return t('caseForm.name');
  if (field === 'client_id') return t('caseForm.client_id');
  const label = fieldLabel(field);
  const group = field.startsWith('emergency_')
    ? 'emergency'
    : field.startsWith('related_') || field === 'professional_contact'
      ? 'related'
      : null;
  return group ? t('case.fieldOf', { group: panelTitle(group), label }) : label;
}

/** 必填的欄位沒有內容時的說明 */
export function missingText(field: FieldName, value: string): string {
  if (value) return '';
  if (field === 'client_id') return t('caseForm.error.client_id');
  if (field === 'name') return t('caseForm.error.name');
  return '';
}

export function saveErrorText(error: unknown): string {
  switch (String(error)) {
    case 'CASE_CLIENT_ID_EMPTY':
      return t('caseForm.error.client_id');
    case 'CASE_CLIENT_ID_TAKEN':
      return t('caseForm.error.taken');
    case 'CASE_NAME_EMPTY':
      return t('caseForm.error.name');
    case 'CASE_ATTACHMENT_MISSING':
      return t('files.error.notFound');
    default:
      return errorText(error);
  }
}

/** 寫到一半的長篇文字，草稿也存成這樣 */
type Unfinished = { field: FieldName; value: string };

function parseUnfinished(saved: string): Unfinished | null {
  try {
    const { field, value } = JSON.parse(saved) as Partial<Unfinished>;
    if (typeof field !== 'string' || typeof value !== 'string') return null;
    return editKindOf(field) === 'long' ? { field, value } : null;
  } catch {
    return null;
  }
}

type Page = {
  /** 把存入的內容更新到畫面上的個案 */
  apply: (changes: CaseChanges) => void;
  /** 加入了附件，要重新讀取附件清單 */
  filesChanged: () => void;
  /** 切換到有這個欄位的分頁 */
  showField: (field: FieldName) => Promise<void>;
};

/** 個案頁交給各欄位的功能。沒有這個物件的地方（撰寫紀錄旁的摘要）只能看 */
export class CaseEditing {
  /** 要接著修改的欄位與內容，由該欄位的 CaseValue 取走 */
  resuming = $state.raw<Unfinished | null>(null);
  /** 上次沒有儲存就關閉程式的長篇文字，等使用者決定繼續或捨棄 */
  unfinished = $state.raw<Unfinished | null>(null);

  readonly caseId: number;
  #page: Page;
  #draft: Draft;
  /** 目前的草稿是哪一欄正在寫的內容；null 是沒有，或上次留下、還沒有決定的 */
  #writing: FieldName | null = null;
  /** 已離開這位個案的頁面 */
  #left = false;

  constructor(caseId: number, page: Page) {
    this.caseId = caseId;
    this.#page = page;
    this.#draft = createDraft({ kind: 'edit_case', caseId });
  }

  /** 存入後顯示「○○已更新」與「復原」。存不了時丟出後端的錯誤，由欄位說明 */
  async save(changes: CaseChanges, label: string) {
    const before = await this.#write(changes);
    const undo = async () => {
      try {
        await this.#write(before);
        return true;
      } catch (error) {
        console.error('復原個案資料失敗:', error);
        showProblem(t('common.undoFailed'), saveErrorText(error));
        return false;
      }
    };
    showUndoable(t('case.fieldUpdated', { label }), undo, this.caseId);
  }

  async #write(changes: CaseChanges): Promise<CaseChanges> {
    const before = await invoke<CaseChanges>('update_case_fields', {
      caseId: this.caseId,
      changes
    });
    this.#page.apply(changes);
    notifyCasesChanged();
    return before;
  }

  filesChanged() {
    this.#page.filesChanged();
  }

  /** 讀出上次寫到一半的長篇文字。內容與目前相同，或是舊版表單的草稿時清掉 */
  async loadUnfinished(item: Case) {
    try {
      const saved = await this.#draft.load();
      if (saved === null) return;
      const found = parseUnfinished(saved);
      const current = found && found.field !== 'schedule' ? String(item[found.field] ?? '') : '';
      if (found && tidy('long', found.value) !== tidy('long', current)) this.unfinished = found;
      else await this.#draft.discard();
    } catch (error) {
      console.error('讀取草稿失敗:', error);
    }
  }

  resume(field: FieldName, value: string) {
    if (this.unfinished?.field === field) this.unfinished = null;
    this.resuming = { field, value };
  }

  /** 接著改取消掉或上次沒有儲存的內容。欄位可能在別的分頁，或已經離開這位個案 */
  async reopen(field: FieldName, value: string) {
    if (this.#left) {
      // 存成草稿再回到這位個案，頁面會問要不要繼續編輯
      const draft = createDraft({ kind: 'edit_case', caseId: this.caseId });
      draft.save(JSON.stringify({ field, value }));
      await draft.finish();
      await openCase(this.caseId);
      // 已經回到這位個案的頁面時不會重新讀取，要另外通知
      window.dispatchEvent(new CustomEvent('case-draft-saved'));
      return;
    }
    await this.#page.showField(field);
    this.resume(field, value);
  }

  discardUnfinished() {
    this.unfinished = null;
    // 另一欄正在寫的話，草稿已經是那一欄的內容
    if (!this.#writing) void this.#draft.discard();
  }

  /** 長篇文字邊打邊存成草稿，程式突然關閉時才不會遺失 */
  keepDraft(field: FieldName, value: string) {
    if (this.unfinished?.field === field) this.unfinished = null;
    this.#writing = field;
    this.#draft.save(JSON.stringify({ field, value }));
  }

  /** 這一欄寫完或取消了。草稿若是另一欄的內容就不動 */
  dropDraft(field: FieldName) {
    if (this.#writing !== field) return;
    this.#writing = null;
    // 每位個案只有一份草稿：另一欄上次沒寫完的內容還在等使用者決定，放回去
    if (this.unfinished) this.#draft.save(JSON.stringify(this.unfinished));
    else void this.#draft.discard();
  }

  /** 離開個案頁 */
  finish() {
    this.#left = true;
    void this.#draft.finish();
  }
}
