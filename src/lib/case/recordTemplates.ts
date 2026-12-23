// 紀錄範本：諮商紀錄與心理師札記各一段文字，可建立多份，用於所有個案。
// 存在加密資料庫（後端 `templates.rs`），錯誤以代碼回傳。

import { invoke } from '@tauri-apps/api/core';

/** 範本名稱最多幾個字，與後端相同 */
export const TEMPLATE_NAME_MAX = 30;

/** 範本的內容，也是送給後端新增與修改的格式 */
export type TemplateText = { name: string; notes: string; psychologist_notes: string };
export type RecordTemplate = TemplateText & { id: number };
export type RecordTemplates = {
  templates: RecordTemplate[];
  /** 新增紀錄時使用的範本；null 是從空白開始 */
  default_id: number | null;
};
export type DeletedTemplate = {
  template: RecordTemplate;
  sort_order: number;
  was_default: boolean;
};

export const listTemplates = () => invoke<RecordTemplates>('list_record_templates');
export const addTemplate = (template: TemplateText) =>
  invoke<RecordTemplate>('add_record_template', { template });
export const updateTemplate = (id: number, { name, notes, psychologist_notes }: TemplateText) =>
  invoke<RecordTemplate>('update_record_template', {
    id,
    template: { name, notes, psychologist_notes }
  });
export const deleteTemplate = (id: number) =>
  invoke<DeletedTemplate>('delete_record_template', { id });
export const restoreTemplate = (deleted: DeletedTemplate) =>
  invoke<void>('restore_record_template', { deleted });
export const setDefaultTemplate = (id: number | null) =>
  invoke<void>('set_default_record_template', { id });

/** 名稱不能用的錯誤，顯示在名稱欄位下方 */
export function isNameError(error: unknown): boolean {
  return String(error).startsWith('TEMPLATE_NAME_');
}

/** 套用範本：接在現有文字之後，中間空一行；欄位還沒有文字時直接填入 */
export function withTemplate(current: string, template: string): string {
  if (!template.trim()) return current;
  if (!current.trim()) return template;
  return `${current.trimEnd()}\n\n${template}`;
}

/**
 * 文字裡有沒有這位個案的姓名或個案代號，存成範本前提醒用。
 * 只有一個字的姓名或代號太容易剛好出現在別的地方，不檢查。
 */
export function mentionsClient(
  text: string,
  client: { name: string; client_id: string | null }
): boolean {
  const content = text.toLowerCase();
  return [client.name, client.client_id]
    .map((value) => (value ?? '').trim().toLowerCase())
    .some((value) => value.length > 1 && content.includes(value));
}

/** 還沒有人用的名稱：「新範本」「新範本 2」「新範本 3」… */
export function unusedName(base: string, templates: { name: string }[]): string {
  const taken = new Set(templates.map(({ name }) => name));
  if (!taken.has(base)) return base;
  let number = 2;
  while (taken.has(`${base} ${number}`)) number += 1;
  return `${base} ${number}`;
}
