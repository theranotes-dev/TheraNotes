import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
const goto = vi.fn();
vi.mock('$app/navigation', () => ({ goto: (...args: unknown[]) => goto(...args) }));
const pick = vi.fn();
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: (...args: unknown[]) => pick(...args) }));

import { startRecord } from '#lib/navigation.ts';
import type { Case, Session } from '#lib/types.ts';
import MenuHost from '#lib/ui/MenuHost.svelte';
import { runToastAction, toasts } from '#lib/ui/toast.svelte.ts';
import type { RecordTemplates, TemplateText } from './recordTemplates.ts';
import RecordEditor from './RecordEditor.svelte';

let item: Case;
let sessions: Session[];
let drafts: Map<string, string>;
let templates: RecordTemplates;

const draftKey = (args: Record<string, unknown>) =>
  `${args.kind}|${args.caseId ?? ''}|${args.sessionId ?? ''}`;

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] });
  vi.setSystemTime(new Date(2026, 11, 19, 14, 52));
  item = {
    id: 1,
    client_id: 'T001',
    name: '測試甲',
    case_status: '晤談中',
    risk_level: '高',
    is_recorded: 0,
    is_flexible_time: 0,
    recurr_day_of_week: 6,
    recurr_start_time: '14:00'
  } as Case;
  sessions = [
    {
      id: 3,
      case_id: 1,
      session_date: '2026-12-05',
      session_time: '14:00',
      title: '第 1 次晤談',
      notes: '建立作息紀錄表。',
      psychologist_notes: null,
      session_tags: null,
      created_at: ''
    },
    {
      id: 4,
      case_id: 1,
      session_date: '2026-12-12',
      session_time: '14:00',
      title: '第 2 次晤談',
      notes: '睡眠較前兩週穩定。',
      psychologist_notes: '下次可溫和探問。',
      session_tags: null,
      created_at: ''
    }
  ];
  drafts = new Map();
  templates = { templates: [], default_id: null };
  toasts.length = 0;
  invoke.mockReset();
  goto.mockReset();
  invoke.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
    switch (command) {
      case 'get_case_details':
        return item;
      case 'list_sessions':
        return sessions;
      case 'get_field_visibility_settings':
        return {};
      case 'load_draft':
        return drafts.get(draftKey(args)) ?? null;
      case 'save_draft':
        drafts.set(draftKey(args), String(args.content));
        return null;
      case 'list_record_templates':
        return templates;
      case 'add_record_template':
        return { id: 9, ...(args.template as TemplateText) };
      case 'list_record_tags':
        return ['#家庭 #睡眠', '#睡眠', '#作息'];
      case 'list_cases':
        return [item];
      case 'add_session':
        return 12;
      case 'discard_draft':
        drafts.delete(draftKey(args));
        return null;
      default:
        return null;
    }
  });
});

async function renderEditor(sessionId: number | null = null) {
  render(RecordEditor, { caseId: 1, sessionId });
  return (await screen.findByLabelText('標題')) as HTMLInputElement;
}

describe('撰寫紀錄', () => {
  it('新增時帶入今天、固定時段與第幾次晤談，內容空白，右邊是上次紀錄', async () => {
    const title = await renderEditor();
    expect(title.value).toBe('第 3 次晤談');
    expect((screen.getByLabelText('諮商日期') as HTMLInputElement).value).toBe('2026-12-19');
    expect((screen.getByLabelText('諮商時間') as HTMLInputElement).value).toBe('14:00');
    expect((screen.getByLabelText('諮商紀錄') as HTMLTextAreaElement).value).toBe('');
    expect((screen.getByLabelText('心理師札記') as HTMLTextAreaElement).value).toBe('');
    expect(screen.getByText('依固定時段帶入，可修改。')).toBeInTheDocument();
    expect(screen.getByText('危機 高')).toBeInTheDocument();
    expect(screen.getByText('睡眠較前兩週穩定。')).toBeInTheDocument();
    expect(screen.getByText('下次可溫和探問。')).toBeInTheDocument();
    expect(screen.getByRole('tab', { name: '全部紀錄 2' })).toBeInTheDocument();
  });

  it('新增時游標在諮商紀錄，直接就能打字；修改既有紀錄時不移動焦點', async () => {
    const { unmount } = render(RecordEditor, { caseId: 1 });
    const notes = await screen.findByLabelText<HTMLTextAreaElement>('諮商紀錄');
    await waitFor(() => expect(notes).toHaveFocus());
    unmount();

    render(RecordEditor, { caseId: 1, sessionId: 4 });
    expect(await screen.findByLabelText('諮商紀錄')).not.toHaveFocus();
  });

  it('從今日頁過來時帶入那一場的日期與時間', async () => {
    void startRecord(1, { date: '2026-12-17', time: '19:00' });
    await renderEditor();
    expect((screen.getByLabelText('諮商日期') as HTMLInputElement).value).toBe('2026-12-17');
    expect((screen.getByLabelText('諮商時間') as HTMLInputElement).value).toBe('19:00');
  });

  it('儲存新紀錄後清掉草稿並回到個案頁', async () => {
    await renderEditor();
    await fireEvent.input(screen.getByLabelText('諮商紀錄'), { target: { value: '今天的內容' } });
    await fireEvent.click(screen.getByRole('button', { name: '儲存紀錄' }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('add_session', {
        caseId: 1,
        sessionDate: '2026-12-19',
        sessionTime: '14:00',
        title: '第 3 次晤談',
        notes: '今天的內容',
        psychologistNotes: '',
        sessionTags: null
      })
    );
    await waitFor(() =>
      expect(goto).toHaveBeenLastCalledWith(expect.stringMatching(/\/cases\/1$/))
    );
    expect(toasts.map((toast) => toast.message)).toContain('紀錄已儲存');
    expect(drafts.size).toBe(0);
  });

  it('沒有日期不能儲存', async () => {
    await renderEditor();
    await fireEvent.input(screen.getByLabelText('諮商日期'), { target: { value: '' } });
    await fireEvent.click(screen.getByRole('button', { name: '儲存紀錄' }));
    expect(await screen.findByText('請填寫諮商日期。')).toBeInTheDocument();
    expect(invoke).not.toHaveBeenCalledWith('add_session', expect.anything());
  });

  it('儲存失敗時說明留在畫面上，內容還在，再存成功後消失', async () => {
    await renderEditor();
    const usual = invoke.getMockImplementation()!;
    let broken = true;
    invoke.mockImplementation(async (command: string, args?: Record<string, unknown>) => {
      if (broken && command === 'add_session') throw 'database is locked';
      return usual(command, args);
    });
    await fireEvent.input(screen.getByLabelText('諮商紀錄'), { target: { value: '今天的內容' } });
    await fireEvent.click(screen.getByRole('button', { name: '儲存紀錄' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('無法儲存紀錄');
    expect(screen.getByText('內容仍保留於此畫面，請再儲存一次。')).toBeInTheDocument();
    expect((screen.getByLabelText('諮商紀錄') as HTMLTextAreaElement).value).toBe('今天的內容');
    expect(toasts).toHaveLength(0);

    broken = false;
    await fireEvent.click(screen.getByRole('button', { name: '儲存紀錄' }));
    await waitFor(() => expect(toasts.map((toast) => toast.message)).toContain('紀錄已儲存'));
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('打了無法辨識的日期時不儲存，並說明寫法', async () => {
    await renderEditor();
    const field = screen.getByLabelText('諮商日期');
    await fireEvent.input(field, { target: { value: '2026/12/40' } });
    await fireEvent.click(screen.getByRole('button', { name: '儲存紀錄' }));
    expect(await screen.findByText(/無法辨識的日期/)).toBeInTheDocument();
    expect(document.activeElement).toBe(field);
    expect(invoke).not.toHaveBeenCalledWith('add_session', expect.anything());
  });

  it('修改既有紀錄：帶入原內容，對照欄只列更早的紀錄', async () => {
    const title = await renderEditor(4);
    expect(title.value).toBe('第 2 次晤談');
    expect((screen.getByLabelText('心理師札記') as HTMLTextAreaElement).value).toBe(
      '下次可溫和探問。'
    );
    expect(screen.queryByText('依固定時段帶入，可修改。')).not.toBeInTheDocument();
    expect(screen.getByText('建立作息紀錄表。')).toBeInTheDocument();
    expect(screen.getByRole('tab', { name: '全部紀錄 1' })).toBeInTheDocument();

    await fireEvent.input(title, { target: { value: '第二次' } });
    await fireEvent.click(screen.getByRole('button', { name: '儲存紀錄' }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('update_session', {
        sessionData: expect.objectContaining({ id: 4, title: '第二次', session_date: '2026-12-12' })
      })
    );
  });

  it('草稿寫不進去時照實說明，按「暫存為草稿」也不離開', async () => {
    await renderEditor();
    const usual = invoke.getMockImplementation()!;
    let broken = true;
    invoke.mockImplementation(async (command: string, args?: Record<string, unknown>) => {
      if (broken && command === 'save_draft') throw 'database is locked';
      return usual(command, args);
    });
    await fireEvent.input(screen.getByLabelText('諮商紀錄'), { target: { value: '寫到一半' } });
    expect(await screen.findByText('草稿無法儲存')).toBeInTheDocument();
    expect(screen.queryByText(/草稿已自動儲存/)).not.toBeInTheDocument();

    goto.mockClear();
    await fireEvent.click(screen.getByRole('button', { name: '暫存為草稿' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('草稿無法儲存');
    expect(goto).not.toHaveBeenCalled();
    expect((screen.getByLabelText('諮商紀錄') as HTMLTextAreaElement).value).toBe('寫到一半');

    // 之後存得進去時，失敗的說明要消失
    broken = false;
    await fireEvent.input(screen.getByLabelText('諮商紀錄'), { target: { value: '寫到一半了' } });
    expect(await screen.findByText(/草稿已自動儲存/)).toBeInTheDocument();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: '暫存為草稿' }));
    await waitFor(() =>
      expect(goto).toHaveBeenLastCalledWith(expect.stringMatching(/\/cases\/1$/))
    );
    expect(drafts.size).toBe(1);
  });

  it('加入與移除標籤：可一次輸入多個，也可點選用過的', async () => {
    sessions[1].session_tags = '#家庭';
    await renderEditor(4);
    const row = within(screen.getByRole('group', { name: '標籤' }));
    expect(row.getByText('#家庭')).toBeInTheDocument();
    await fireEvent.click(row.getByRole('button', { name: '新增標籤' }));
    const input = row.getByRole('textbox', { name: '新標籤' });
    // 用過的標籤常用的在前，已加的不再建議
    await waitFor(() =>
      expect(
        row.getAllByRole('button', { name: /^#/ }).map((one) => one.textContent?.trim())
      ).toEqual(['#睡眠', '#作息'])
    );
    await fireEvent.input(input, { target: { value: '#工作 界線、家庭' } });
    await fireEvent.keyDown(input, { key: 'Enter', isComposing: true });
    expect(row.queryByText('#工作')).not.toBeInTheDocument();
    await fireEvent.keyDown(input, { key: 'Enter' });
    await fireEvent.click(row.getByRole('button', { name: '#睡眠' }));
    await fireEvent.click(row.getByRole('button', { name: '移除標籤「家庭」' }));
    // 打了字直接去按儲存，也要加入
    await fireEvent.input(input, { target: { value: '夢' } });
    vi.spyOn(document, 'hasFocus').mockReturnValueOnce(true);
    await fireEvent.focusOut(input);
    await fireEvent.click(screen.getByRole('button', { name: '儲存紀錄' }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('update_session', {
        sessionData: expect.objectContaining({ id: 4, session_tags: '#工作 #界線 #睡眠 #夢' })
      })
    );
  });

  it('按「新增標籤」後按鈕消失所引發的失去焦點不算離開（Windows）；真的離開才加入並收起', async () => {
    await renderEditor(4);
    const focused = vi.spyOn(document, 'hasFocus').mockReturnValue(true);
    const row = within(screen.getByRole('group', { name: '標籤' }));
    const chip = row.getByRole('button', { name: '新增標籤' });
    chip.focus();
    chip.click();
    // Chromium 移除有焦點的按鈕時會送出這個事件，jsdom 不會
    chip.dispatchEvent(new FocusEvent('focusout', { bubbles: true, relatedTarget: null }));
    await new Promise((resolve) => setTimeout(resolve, 20));
    const input = row.getByRole('textbox', { name: '新標籤' });
    expect(input).toHaveFocus();

    await fireEvent.input(input, { target: { value: '夢' } });
    input.blur();
    await waitFor(() => expect(row.queryByRole('textbox')).not.toBeInTheDocument());
    expect(row.getByText('#夢')).toBeInTheDocument();
    focused.mockRestore();
  });

  it('標籤打到一半：按 Ctrl S 會一併儲存，切換到其他程式時不加入，按 Esc 收起', async () => {
    await renderEditor(4);
    const row = within(screen.getByRole('group', { name: '標籤' }));
    await fireEvent.click(row.getByRole('button', { name: '新增標籤' }));
    await fireEvent.input(row.getByRole('textbox'), { target: { value: '家' } });
    const focused = vi.spyOn(document, 'hasFocus').mockReturnValue(false);
    await fireEvent.focusOut(row.getByRole('textbox'));
    expect(row.getByRole('textbox')).toHaveValue('家');
    focused.mockReturnValue(true);
    await fireEvent.keyDown(row.getByRole('button', { name: '#家庭' }), { key: 'Escape' });
    expect(row.queryByRole('textbox')).not.toBeInTheDocument();

    await fireEvent.click(row.getByRole('button', { name: '新增標籤' }));
    await fireEvent.input(row.getByRole('textbox'), { target: { value: '睡眠' } });
    window.dispatchEvent(new CustomEvent('app-save-trigger'));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('update_session', {
        sessionData: expect.objectContaining({ session_tags: '#睡眠' })
      })
    );
    focused.mockRestore();
  });

  it('設定中關閉附件時不提供「附加檔案」', async () => {
    const usual = invoke.getMockImplementation();
    invoke.mockImplementation(async (command: string, args?: Record<string, unknown>) =>
      command === 'get_field_visibility_settings'
        ? { show_attachments: false }
        : usual?.(command, args)
    );
    await renderEditor();
    await waitFor(() =>
      expect(screen.queryByRole('button', { name: '附加檔案' })).not.toBeInTheDocument()
    );
    expect(screen.getByRole('button', { name: '新增標籤' })).toBeInTheDocument();
  });

  it('附加的檔案留在草稿，儲存後加入這一筆紀錄', async () => {
    pick.mockResolvedValue(['/tmp/量表.pdf', '/tmp/家庭圖.png']);
    const first = render(RecordEditor, { caseId: 1, sessionId: null });
    await fireEvent.click(await screen.findByRole('button', { name: '附加檔案' }));
    await fireEvent.click(await screen.findByRole('button', { name: '移除「家庭圖.png」' }));
    expect(screen.queryByText('家庭圖.png')).not.toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: '暫存為草稿' }));
    await waitFor(() => expect(drafts.size).toBe(1));
    expect(invoke).not.toHaveBeenCalledWith('add_attachment_file', expect.anything());
    first.unmount();

    await renderEditor();
    expect(screen.getByText('量表.pdf')).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: '儲存紀錄' }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith(
        'add_attachment_file',
        expect.objectContaining({ path: '/tmp/量表.pdf', caseId: 1, sessionId: 12 })
      )
    );
  });

  it('改回原本的內容時不留草稿', async () => {
    await renderEditor();
    const notes = screen.getByLabelText('諮商紀錄') as HTMLTextAreaElement;
    const original = notes.value;
    await fireEvent.input(notes, { target: { value: '先寫再刪' } });
    await waitFor(() => expect(drafts.size).toBe(1), { timeout: 2000 });
    await fireEvent.input(notes, { target: { value: original } });
    await waitFor(() => expect(drafts.size).toBe(0));
    expect(screen.queryByText(/草稿已自動儲存/)).not.toBeInTheDocument();
  });

  it('暫存為草稿後再開啟會自動帶入，並可捨棄', async () => {
    const first = render(RecordEditor, { caseId: 1, sessionId: null });
    const notes = (await screen.findByLabelText('諮商紀錄')) as HTMLTextAreaElement;
    await fireEvent.input(notes, { target: { value: '寫到一半' } });
    expect(await screen.findByText(/草稿已自動儲存/)).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: '暫存為草稿' }));
    await waitFor(() => expect(drafts.size).toBe(1));
    await waitFor(() =>
      expect(goto).toHaveBeenLastCalledWith(expect.stringMatching(/\/cases\/1$/))
    );
    expect(invoke).not.toHaveBeenCalledWith('add_session', expect.anything());
    first.unmount();
    toasts.length = 0;

    await renderEditor();
    expect((screen.getByLabelText('諮商紀錄') as HTMLTextAreaElement).value).toBe('寫到一半');
    const toast = toasts.find((entry) => entry.message === '已帶入先前的草稿');
    expect(toast?.action?.label).toBe('捨棄草稿');
    await toast?.action?.run();
    await waitFor(() =>
      expect((screen.getByLabelText('諮商紀錄') as HTMLTextAreaElement).value).toBe('')
    );
    await waitFor(() => expect(drafts.size).toBe(0));
  });

  it('可以切到個案摘要與全部紀錄', async () => {
    await renderEditor();
    await fireEvent.click(screen.getByRole('tab', { name: '個案摘要' }));
    expect(screen.getByText('每週六 14:00')).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('tab', { name: '全部紀錄 2' }));
    expect(screen.getByText('第 1 次晤談')).toBeInTheDocument();
    expect(screen.queryByText('下次可溫和探問。')).not.toBeInTheDocument();
  });

  it('找不到要修改的紀錄時說明', async () => {
    render(RecordEditor, { caseId: 1, sessionId: 99 });
    expect(await screen.findByText('無法讀取紀錄')).toBeInTheDocument();
    expect(screen.getByText('找不到此筆紀錄，可能已刪除。')).toBeInTheDocument();
  });

  it('修改沒有標題的紀錄時，路徑寫「未命名」而不是「新增紀錄」', async () => {
    sessions[1].title = '';
    await renderEditor(4);
    expect(screen.getByRole('navigation')).toHaveTextContent('未命名');
    expect(screen.getByRole('navigation')).not.toHaveTextContent('新增紀錄');
  });

  it('離開後收起「已帶入先前的草稿」', async () => {
    drafts.set('new_session|1|', JSON.stringify({ notes: '寫到一半' }));
    const { unmount } = render(RecordEditor, { caseId: 1, sessionId: null });
    await screen.findByLabelText('標題');
    await waitFor(() => expect(toasts).toHaveLength(1));
    unmount();
    expect(toasts).toHaveLength(0);
  });
});

describe('紀錄範本', () => {
  const area = (label: string) => screen.getByLabelText<HTMLTextAreaElement>(label);
  const draftSaves = () => invoke.mock.calls.filter(([command]) => command === 'save_draft');

  beforeEach(() => {
    templates = {
      templates: [
        { id: 1, name: '一般晤談', notes: '晤談內容：', psychologist_notes: '督導意見：' },
        { id: 2, name: '初談', notes: '主訴：', psychologist_notes: '' }
      ],
      default_id: 1
    };
  });

  async function openMenu() {
    await fireEvent.click(screen.getByRole('button', { name: '範本' }));
    return within(await screen.findByRole('menu'));
  }

  it('新增紀錄時帶入預設的範本；沒有修改就不算草稿', async () => {
    await renderEditor();
    expect(area('諮商紀錄').value).toBe('晤談內容：');
    expect(area('心理師札記').value).toBe('督導意見：');
    await fireEvent.click(screen.getByRole('button', { name: '暫存為草稿' }));
    await waitFor(() => expect(goto).toHaveBeenCalled());
    expect(draftSaves()).toEqual([]);
  });

  it('修改既有紀錄與接續草稿時不帶入範本', async () => {
    drafts.set('new_session|1|', JSON.stringify({ notes: '寫到一半', psychologistNotes: '' }));
    const { unmount } = render(RecordEditor, { caseId: 1 });
    await screen.findByLabelText('標題');
    expect(area('諮商紀錄').value).toBe('寫到一半');
    expect(area('心理師札記').value).toBe('');
    unmount();

    await renderEditor(4);
    expect(area('諮商紀錄').value).toBe('睡眠較前兩週穩定。');
  });

  it('套用範本接在現有文字之後，並可復原', async () => {
    render(MenuHost);
    await renderEditor(4);
    await fireEvent.click((await openMenu()).getByRole('menuitem', { name: '一般晤談' }));
    expect(area('諮商紀錄').value).toBe('睡眠較前兩週穩定。\n\n晤談內容：');
    expect(area('心理師札記').value).toBe('下次可溫和探問。\n\n督導意見：');
    expect(toasts[0].message).toBe('已套用範本「一般晤談」');

    await runToastAction(toasts[0]);
    await waitFor(() => expect(area('諮商紀錄').value).toBe('睡眠較前兩週穩定。'));
    expect(area('心理師札記').value).toBe('下次可溫和探問。');
  });

  it('套用後繼續輸入就收起「復原」，不會蓋掉剛打的字', async () => {
    render(MenuHost);
    await renderEditor(4);
    await fireEvent.click((await openMenu()).getByRole('menuitem', { name: '初談' }));
    expect(toasts).toHaveLength(1);
    await fireEvent.input(area('諮商紀錄'), { target: { value: '主訴：睡眠' } });
    expect(toasts).toHaveLength(0);
  });

  it('把內容存為範本：含有個案姓名時提醒，仍可儲存', async () => {
    render(MenuHost);
    await renderEditor(4);
    await fireEvent.input(area('諮商紀錄'), { target: { value: '測試甲談到作業。' } });
    await fireEvent.click(
      (await openMenu()).getByRole('menuitem', { name: '將目前內容存為範本…' })
    );
    const dialog = within(await screen.findByRole('dialog', { name: '存為範本' }));
    const notes = dialog.getByLabelText<HTMLTextAreaElement>('諮商紀錄');
    expect(notes.value).toBe('測試甲談到作業。');
    expect(notes).toHaveAccessibleDescription('內容含有此個案的姓名或個案代號。');

    await fireEvent.input(notes, { target: { value: '作業：' } });
    expect(dialog.queryByText('內容含有此個案的姓名或個案代號。')).not.toBeInTheDocument();
    await fireEvent.input(dialog.getByLabelText('名稱'), { target: { value: '作業追蹤' } });
    await fireEvent.click(dialog.getByRole('button', { name: '儲存範本' }));
    await waitFor(() => expect(toasts.at(-1)?.message).toBe('已儲存範本「作業追蹤」'));
    expect(invoke).toHaveBeenCalledWith('add_record_template', {
      template: { name: '作業追蹤', notes: '作業：', psychologist_notes: '下次可溫和探問。' }
    });
    // 正在撰寫的內容不受影響
    expect(area('諮商紀錄').value).toBe('測試甲談到作業。');
    expect((await openMenu()).getByRole('menuitem', { name: '作業追蹤' })).toBeInTheDocument();
  });

  it('沒有內容時不能存為範本；讀不到範本仍可撰寫', async () => {
    invoke.mockImplementation(
      (
        (original) =>
        async (command: string, args = {}) => {
          if (command === 'list_record_templates') throw 'disk I/O error';
          return original?.(command, args);
        }
      )(invoke.getMockImplementation())
    );
    render(MenuHost);
    await renderEditor();
    expect(area('諮商紀錄').value).toBe('');
    const menu = await openMenu();
    expect(menu.getByRole('menuitem', { name: '將目前內容存為範本…' })).toBeDisabled();
    await fireEvent.click(menu.getByRole('menuitem', { name: '管理範本' }));
    expect(goto).toHaveBeenCalled();
  });
});
