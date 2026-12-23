import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

import type { DeletedTemplate, RecordTemplate, TemplateText } from '#lib/case/recordTemplates.ts';
import { flushDrafts } from '#lib/drafts.ts';
import { runToastAction, toasts } from '#lib/ui/toast.svelte.ts';
import TemplateSettings from './TemplateSettings.svelte';

let templates: RecordTemplate[];
let defaultId: number | null;
let failSave = false;

const template = (id: number, name: string): RecordTemplate => ({
  id,
  name,
  notes: `${name}：`,
  psychologist_notes: ''
});

function checkName(name: string, id = 0): string {
  const clean = name.trim();
  if (!clean) throw 'TEMPLATE_NAME_EMPTY';
  if (templates.some((other) => other.id !== id && other.name === clean))
    throw 'TEMPLATE_NAME_TAKEN';
  return clean;
}

beforeEach(() => {
  failSave = false;
  templates = [template(1, '一般晤談'), template(2, '初談'), template(3, '結案')];
  defaultId = 1;
  toasts.length = 0;
  invoke.mockReset();
  invoke.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
    switch (command) {
      case 'list_record_templates':
        return { templates: structuredClone(templates), default_id: defaultId };
      case 'update_record_template': {
        if (failSave) throw 'NOT_SIGNED_IN';
        const id = args.id as number;
        const text = args.template as TemplateText;
        const saved = { id, ...text, name: checkName(text.name, id) };
        templates = templates.map((other) => (other.id === id ? saved : other));
        return structuredClone(saved);
      }
      case 'add_record_template': {
        const added = { id: 9, ...(args.template as TemplateText) };
        templates.push(added);
        return structuredClone(added);
      }
      case 'delete_record_template': {
        const deleted = templates.find(({ id }) => id === args.id)!;
        templates = templates.filter(({ id }) => id !== args.id);
        const wasDefault = defaultId === args.id;
        if (wasDefault) defaultId = null;
        return { template: deleted, sort_order: 0, was_default: wasDefault };
      }
      case 'restore_record_template': {
        const deleted = args.deleted as DeletedTemplate;
        templates.unshift(deleted.template);
        if (deleted.was_default) defaultId = deleted.template.id;
        return null;
      }
      case 'set_default_record_template':
        defaultId = args.id as number | null;
        return null;
      default:
        return null;
    }
  });
});

const field = (label: string) => screen.findByLabelText<HTMLTextAreaElement>(label);
const names = () =>
  within(screen.getByRole('list', { name: '我的範本' }))
    .getAllByRole('button')
    .map((button) => button.textContent?.trim());

describe('設定「紀錄範本」', () => {
  it('列出範本，右邊是第一份的內容', async () => {
    render(TemplateSettings);
    expect((await field('名稱')).value).toBe('一般晤談');
    expect((await field('諮商紀錄')).value).toBe('一般晤談：');
    expect(names()).toEqual(['一般晤談', '初談', '結案']);
    expect(screen.getByRole('button', { name: '一般晤談' })).toHaveAttribute('aria-current');
    expect((screen.getByLabelText('新增紀錄時') as HTMLSelectElement).value).toBe('1');
  });

  it('修改後切換到另一份，先前的修改已經存好', async () => {
    render(TemplateSettings);
    await fireEvent.input(await field('諮商紀錄'), { target: { value: '主訴：' } });
    await fireEvent.click(screen.getByRole('button', { name: '初談' }));
    await waitFor(async () => expect((await field('名稱')).value).toBe('初談'));
    expect(templates[0].notes).toBe('主訴：');
  });

  it('關閉程式前把還沒存的修改寫入', async () => {
    render(TemplateSettings);
    await fireEvent.input(await field('心理師札記'), { target: { value: '督導意見：' } });
    expect(await flushDrafts()).toBe(true);
    expect(templates[0].psychologist_notes).toBe('督導意見：');
  });

  it('名稱重複時說明，內容照樣儲存，名稱沿用原本的', async () => {
    render(TemplateSettings);
    await fireEvent.input(await field('名稱'), { target: { value: '初談' } });
    await fireEvent.input(await field('諮商紀錄'), { target: { value: '主訴：' } });
    await fireEvent.focusOut(await field('諮商紀錄'));
    expect(await screen.findByText('已有同名的範本，請換一個名稱。')).toBeInTheDocument();
    expect(templates[0]).toMatchObject({ name: '一般晤談', notes: '主訴：' });

    await fireEvent.input(await field('名稱'), { target: { value: '定期晤談' } });
    await fireEvent.focusOut(await field('名稱'));
    await waitFor(() => expect(names()[0]).toBe('定期晤談'));
    expect(screen.queryByText('已有同名的範本，請換一個名稱。')).not.toBeInTheDocument();
  });

  it('存不了時說明留在畫面上，不切換到另一份', async () => {
    render(TemplateSettings);
    failSave = true;
    await fireEvent.input(await field('諮商紀錄'), { target: { value: '主訴：' } });
    await fireEvent.click(screen.getByRole('button', { name: '初談' }));
    expect(await screen.findByText('無法儲存範本')).toBeInTheDocument();
    expect((await field('諮商紀錄')).value).toBe('主訴：');

    failSave = false;
    await fireEvent.click(screen.getByRole('button', { name: '初談' }));
    await waitFor(async () => expect((await field('名稱')).value).toBe('初談'));
    expect(templates[0].notes).toBe('主訴：');
    expect(screen.queryByText('無法儲存範本')).not.toBeInTheDocument();
  });

  it('離開輸入框時已開始寫入但失敗，也不切換到另一份', async () => {
    render(TemplateSettings);
    failSave = true;
    await fireEvent.input(await field('諮商紀錄'), { target: { value: '主訴：' } });
    void fireEvent.focusOut(await field('諮商紀錄'));
    await fireEvent.click(screen.getByRole('button', { name: '初談' }));
    expect(await screen.findByText('無法儲存範本')).toBeInTheDocument();
    expect((await field('名稱')).value).toBe('一般晤談');
    expect((await field('諮商紀錄')).value).toBe('主訴：');
  });

  it('名稱不能用時切換到另一份，說明名稱沒有變', async () => {
    render(TemplateSettings);
    await fireEvent.input(await field('名稱'), { target: { value: '結案' } });
    await fireEvent.click(screen.getByRole('button', { name: '初談' }));
    await waitFor(async () => expect((await field('名稱')).value).toBe('初談'));
    expect(toasts.at(-1)?.message).toBe('範本名稱維持「一般晤談」');
    expect(templates[0].name).toBe('一般晤談');
  });

  it('新增後直接修改名稱', async () => {
    render(TemplateSettings);
    await fireEvent.click(await screen.findByRole('button', { name: '新增範本' }));
    const name = await field('名稱');
    await waitFor(() => expect(name).toHaveFocus());
    expect(name.value).toBe('新範本');
    expect((await field('諮商紀錄')).value).toBe('');
  });

  it('刪除立即生效並可復原，連同它是新增紀錄時使用的範本', async () => {
    render(TemplateSettings);
    await fireEvent.click(await screen.findByRole('button', { name: '刪除範本' }));
    await waitFor(() => expect(names()).toEqual(['初談', '結案']));
    expect((screen.getByLabelText('新增紀錄時') as HTMLSelectElement).value).toBe('');
    expect(toasts[0].message).toBe('已刪除範本「一般晤談」');

    await runToastAction(toasts[0]);
    await waitFor(() => expect(names()).toEqual(['一般晤談', '初談', '結案']));
    expect((await field('名稱')).value).toBe('一般晤談');
    expect((screen.getByLabelText('新增紀錄時') as HTMLSelectElement).value).toBe('1');
  });

  it('選擇新增紀錄時使用的範本，或從空白開始', async () => {
    render(TemplateSettings);
    const select = await screen.findByLabelText<HTMLSelectElement>('新增紀錄時');
    await fireEvent.change(select, { target: { value: '2' } });
    expect(defaultId).toBe(2);
    await fireEvent.change(select, { target: { value: '' } });
    expect(defaultId).toBeNull();
  });

  it('還沒有範本時說明可以從哪裡建立', async () => {
    templates = [];
    defaultId = null;
    render(TemplateSettings);
    expect(await screen.findByText('尚未建立範本')).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: '新增範本' }));
    expect((await field('名稱')).value).toBe('新範本');
  });
});
