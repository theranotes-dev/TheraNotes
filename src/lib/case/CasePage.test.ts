import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
const save = vi.fn();
vi.mock('@tauri-apps/plugin-dialog', () => ({ save: (...args: unknown[]) => save(...args) }));
const revealItemInDir = vi.fn();
vi.mock('@tauri-apps/plugin-opener', () => ({
  revealItemInDir: (...args: unknown[]) => revealItemInDir(...args)
}));
const goto = vi.fn();
vi.mock('$app/navigation', () => ({ goto: (...args: unknown[]) => goto(...args) }));

import { exportCase, showRecord } from '#lib/navigation.ts';
import { togglePane } from '#lib/shell/panes.svelte.ts';
import type { Case, Session } from '#lib/types.ts';
import type { Attachment } from './attachments.ts';
import MenuHost from '#lib/ui/MenuHost.svelte';
import { toasts } from '#lib/ui/toast.svelte.ts';
import { groupPicking, pickGroups } from './caseActions.svelte.ts';
import CasePage from './CasePage.svelte';
import { uploadsOf } from './uploads.svelte.ts';

const plain = (text: string) => text.replace(/\s+/g, ' ');

let item: Case;
let sessions: Session[];
let visibility: Record<string, boolean>;
let attachments: Attachment[];
let failOnce = false;

function session(id: number, date: string, title: string, notes: string): Session {
  return {
    id,
    case_id: 1,
    session_date: date,
    session_time: '14:00',
    title,
    notes,
    psychologist_notes: id === 4 ? '下次可溫和探問。' : null,
    session_tags: id === 3 ? '#睡眠 #家庭' : null,
    created_at: ''
  };
}

/** 變更釘選前在側欄上的位置 */
const SPOT = { pin_order: null, groups: [[1, 2]] };

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] });
  // 2026-12-19（週六）10:00
  vi.setSystemTime(new Date(2026, 11, 19, 10, 0));
  item = {
    id: 1,
    client_id: 'T001',
    name: '測試甲',
    gender: '女',
    birth_date: '1996-03-12',
    identifier_no: 'A223456721',
    phone: '0912-345-678',
    email: null,
    address: null,
    case_status: '晤談中',
    risk_level: '中',
    report_status: '不適用',
    case_open_date: '2026-11-21',
    is_recorded: 1,
    is_flexible_time: 0,
    recurr_day_of_week: 6,
    recurr_start_time: '14:00',
    counseling_location: '諮商室 B',
    case_conceptualization: '以認知重建與作息調整為主軸。',
    case_tags: '#睡眠 #家庭',
    family_genogram: 'attachment:3/家庭圖.png',
    leave_count: 1
  } as Case;
  sessions = [
    session(1, '2026-11-21', '初談', '說明保密原則與例外。'),
    session(4, '2026-12-12', '第 4 次晤談', '睡眠較前兩週穩定。'),
    session(3, '2026-12-05', '第 3 次晤談', '建立作息紀錄表。')
  ];
  visibility = {};
  attachments = [
    {
      reference: 'attachment:3/家庭圖.png',
      id: 3,
      sessionId: null,
      fileName: '家庭圖.png',
      mimeType: 'image/png',
      size: 148 * 1024,
      createdAt: '2026-11-28 10:20:00',
      original: false
    }
  ];
  toasts.length = 0;
  invoke.mockReset();
  goto.mockReset();
  save.mockReset();
  save.mockResolvedValue('/tmp/紀錄.docx');
  revealItemInDir.mockReset();
  invoke.mockImplementation(async (command: string) => {
    switch (command) {
      case 'get_case_details':
        if (failOnce) {
          failOnce = false;
          throw 'NOT_SIGNED_IN';
        }
        return item;
      case 'list_sessions':
        return sessions;
      case 'list_case_attachments':
        return attachments;
      case 'get_field_visibility_settings':
        return visibility;
      case 'get_schedule_preferences':
        return { pendingDays: 14, sessionMinutes: 50 };
      case 'list_appointments_by_date_range':
        return [];
      case 'export_sessions':
        return 3;
      case 'case_sidebar_spot':
        return SPOT;
      case 'sidebar_data':
        return { pinned: [], groups: [], recent: [] };
      default:
        return null;
    }
  });
});

async function renderPage() {
  render(MenuHost);
  render(CasePage, { caseId: 1 });
  await screen.findByRole('heading', { level: 1, name: '測試甲' });
}

describe('個案頁', () => {
  it('標題列顯示狀態、危機程度與摘要行', async () => {
    await renderPage();
    expect(screen.getByText('T001')).toBeInTheDocument();
    expect(screen.getByText('危機 中')).toBeInTheDocument();
    await waitFor(() =>
      expect([...document.querySelectorAll('.part')].map((part) => part.textContent)).toEqual([
        '每週六 14:00，諮商室 B　·　',
        '已晤談 3 次　·　',
        '下次：今天 14:00'
      ])
    );
  });

  it('紀錄由新到舊，最新一筆展開，其餘可以點開', async () => {
    await renderPage();
    expect(screen.getByRole('tab', { name: '諮商紀錄 3' })).toHaveAttribute(
      'aria-selected',
      'true'
    );
    const titles = screen.getAllByRole('heading', { level: 2 }).map((h) => h.textContent);
    expect(titles.slice(0, 3)).toEqual(['第 4 次晤談', '第 3 次晤談', '初談']);
    expect(screen.getByText('下次可溫和探問。')).toBeInTheDocument();
    expect(screen.getAllByRole('button', { name: '編輯' })).toHaveLength(1);

    await fireEvent.click(screen.getByRole('button', { name: /初談/ }));
    expect(screen.getByRole('button', { name: '刪除初談的紀錄' })).toBeInTheDocument();
    expect(screen.queryByText('下次可溫和探問。')).not.toBeInTheDocument();
  });

  it('新增與編輯紀錄會開啟撰寫頁', async () => {
    await renderPage();
    await fireEvent.click(screen.getByRole('button', { name: '新增紀錄' }));
    expect(goto).toHaveBeenLastCalledWith(expect.stringMatching(/\/cases\/1\/records\/new$/));
    await fireEvent.click(screen.getByRole('button', { name: '編輯' }));
    expect(goto).toHaveBeenLastCalledWith(expect.stringMatching(/\/cases\/1\/records\/4$/));
  });

  it('沒有紀錄時顯示空白狀態', async () => {
    sessions = [];
    await renderPage();
    expect(screen.getByText('尚無諮商紀錄')).toBeInTheDocument();
    expect(screen.getByRole('tab', { name: '諮商紀錄' })).toBeInTheDocument();
    expect(screen.getAllByRole('button', { name: '新增紀錄' })).toHaveLength(1);
    await waitFor(() => expect(screen.getByText(/尚未晤談/)).toBeInTheDocument());
  });

  it('刪除紀錄要先確認', async () => {
    await renderPage();
    await fireEvent.click(screen.getByRole('button', { name: '刪除第 4 次晤談的紀錄' }));
    const dialog = screen.getByRole('alertdialog');
    expect(within(dialog).getByText('刪除「第 4 次晤談」的紀錄？')).toBeInTheDocument();
    expect(within(dialog).getByText(plain('測試甲　·　2026-12-12 14:00'))).toBeInTheDocument();
    expect(invoke).not.toHaveBeenCalledWith('delete_session', expect.anything());
    await fireEvent.click(within(dialog).getByRole('button', { name: '刪除紀錄' }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('delete_session', { id: 4 }));
    await waitFor(() =>
      expect(screen.getByRole('tab', { name: '諮商紀錄 2' })).toBeInTheDocument()
    );
    expect(toasts.map((toast) => toast.message)).toContain('已刪除紀錄');
  });

  it('紀錄刪除失敗時，確認視窗留著並說明', async () => {
    await renderPage();
    const usual = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (command: string, args?: Record<string, unknown>) => {
      if (command === 'delete_session') throw 'database is locked';
      return usual(command, args);
    });
    await fireEvent.click(screen.getByRole('button', { name: '刪除第 4 次晤談的紀錄' }));
    const dialog = screen.getByRole('alertdialog');
    await fireEvent.click(within(dialog).getByRole('button', { name: '刪除紀錄' }));
    expect(await within(dialog).findByRole('alert')).toHaveTextContent('無法刪除紀錄');
    expect(within(dialog).getByText('紀錄仍保留，請再試一次。')).toBeInTheDocument();
    expect(toasts).toHaveLength(0);
  });

  it('基本資料：敏感欄位預設遮住，按顯示才看得到；沒填的欄位寫「未填寫」', async () => {
    await renderPage();
    await fireEvent.click(screen.getByRole('tab', { name: '基本資料' }));
    expect(screen.getByText('A2●●●●●●21')).toBeInTheDocument();
    expect(screen.queryByText('A223456721')).not.toBeInTheDocument();
    expect(screen.getByText('0912-●●●-●●8')).toBeInTheDocument();
    expect(screen.getByText('1996-03-12（30 歲）')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Email：未填寫' })).toBeInTheDocument();

    await fireEvent.click(screen.getByRole('button', { name: '顯示身分證字號' }));
    expect(screen.getByText('A223456721')).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: '隱藏身分證字號' }));
    expect(screen.queryByText('A223456721')).not.toBeInTheDocument();
  });

  it('設定裡關掉的欄位不顯示', async () => {
    visibility = { show_phone: false, show_counseling_location: false };
    await renderPage();
    expect(screen.queryByText('晤談地點')).not.toBeInTheDocument();
    await fireEvent.click(screen.getByRole('tab', { name: '基本資料' }));
    expect(screen.queryByText('0912-●●●-●●8')).not.toBeInTheDocument();
    expect(screen.getByText('A2●●●●●●21')).toBeInTheDocument();
    // 已填寫卻沒顯示的要說明，才不會以為資料不見了
    expect(screen.getByText(/另有 2 個已填寫的欄位未顯示/)).toBeInTheDocument();
  });

  it('沒有關閉任何已填寫的欄位時，只說明可以點選修改', async () => {
    await renderPage();
    await fireEvent.click(screen.getByRole('tab', { name: '基本資料' }));
    expect(screen.getByText('點選內容即可修改。')).toBeInTheDocument();
    expect(screen.queryByText(/未顯示/)).not.toBeInTheDocument();
  });

  it('關掉附件與家庭圖就沒有附件分頁，關掉危機程度與個案狀態就不標出', async () => {
    visibility = {
      show_family_genogram: false,
      show_attachments: false,
      show_case_status: false
    };
    await renderPage();
    await waitFor(() => expect(screen.queryByRole('tab', { name: /附件/ })).toBeNull());
    expect(screen.getAllByRole('tab')).toHaveLength(3);
    expect(screen.queryByText(String(item.case_status))).toBeNull();
    // 左右鍵在顯示的分頁之間循環
    await fireEvent.keyDown(screen.getByRole('tab', { name: /諮商紀錄/ }), { key: 'ArrowLeft' });
    expect(screen.getByRole('tab', { name: '臨床資訊' })).toHaveAttribute('aria-selected', 'true');
  });

  it('臨床資訊與附件分頁', async () => {
    await renderPage();
    await fireEvent.click(screen.getByRole('tab', { name: '臨床資訊' }));
    expect(screen.getByText('以認知重建與作息調整為主軸。')).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: '檢視家庭圖.png' }));
    const preview = await screen.findByRole('dialog', { name: '家庭圖.png' });
    expect(invoke).toHaveBeenCalledWith('read_attachment', {
      reference: 'attachment:3/家庭圖.png'
    });
    await fireEvent.click(within(preview).getByRole('button', { name: '關閉' }));
    await fireEvent.click(screen.getByRole('tab', { name: '附件 1' }));
    expect(screen.getByText('家庭圖.png')).toBeInTheDocument();
  });

  it('加入附件途中切到其他分頁，加入後清單與數量仍會更新', async () => {
    await renderPage();
    const [first] = attachments;
    let finish: () => void = () => {};
    const normal = invoke.getMockImplementation();
    invoke.mockImplementation((command: string, ...rest: unknown[]) =>
      command === 'add_attachment_file'
        ? new Promise<void>((done) => (finish = done))
        : normal?.(command, ...rest)
    );
    void uploadsOf(1).add([{ name: '新.pdf', path: '/a/新.pdf' }], '測試甲');
    await fireEvent.click(screen.getByRole('tab', { name: '基本資料' }));
    attachments = [first, { ...first, id: 9, reference: 'attachment:9/新.pdf' }];
    finish();
    expect(await screen.findByRole('tab', { name: '附件 2' })).toBeInTheDocument();
    expect(toasts.at(-1)?.message).toBe('已為「測試甲」加入 1 個附件');
  });

  it('刪不掉舊版的原檔時，對話框留著並說明；刪除後不留下前一位的加入結果', async () => {
    attachments = [{ ...attachments[0], original: true }];
    await renderPage();
    uploadsOf(1).rejected = [{ name: '影片.mp4', reason: '不支援' }];
    await fireEvent.click(screen.getByRole('button', { name: '更多操作，包含刪除個案' }));
    await fireEvent.click(screen.getByRole('menuitem', { name: '刪除個案' }));
    const dialog = screen.getByRole('alertdialog');
    expect(dialog).toHaveTextContent('刪除後無法復原。舊版附件資料夾中的原檔將一併刪除。');
    await fireEvent.input(within(dialog).getByLabelText('輸入個案代號 T001 以確認'), {
      target: { value: 'T001' }
    });
    const normal = invoke.getMockImplementation();
    let blocked = true;
    invoke.mockImplementation(async (command: string, ...rest: unknown[]) => {
      if (command === 'delete_case' && blocked) throw 'ATTACHMENT_ACCESS';
      return normal?.(command, ...rest);
    });
    const confirm = within(dialog).getByRole('button', { name: '刪除個案' });
    await fireEvent.click(confirm);
    expect(await within(dialog).findByText(/無法刪除舊版附件資料夾中的原檔/)).toBeInTheDocument();
    expect(uploadsOf(1).rejected).toHaveLength(1);

    blocked = false;
    await fireEvent.click(confirm);
    await waitFor(() => expect(goto).toHaveBeenCalled());
    expect(uploadsOf(1).rejected).toHaveLength(0);
  });

  it('匯出後可以開啟資料夾；打不開時說明', async () => {
    await renderPage();
    await fireEvent.click(screen.getByRole('button', { name: '匯出紀錄' }));
    const dialog = screen.getByRole('dialog', { name: '匯出諮商紀錄' });
    await fireEvent.click(within(dialog).getByRole('button', { name: '匯出' }));
    await waitFor(() => expect(toasts.at(-1)?.message).toBe('已匯出 3 筆紀錄'));
    expect(screen.queryByRole('dialog', { name: '匯出諮商紀錄' })).not.toBeInTheDocument();
    revealItemInDir.mockRejectedValue('no file manager');
    expect(toasts.at(-1)?.action?.label).toBe('開啟資料夾');
    await toasts.at(-1)?.action?.run();
    expect(revealItemInDir).toHaveBeenCalledWith('/tmp/紀錄.docx');
    expect(await screen.findByText('無法開啟資料夾')).toBeInTheDocument();
    expect(screen.getByText('檔案已儲存於 /tmp/紀錄.docx')).toBeInTheDocument();
  });

  it('由刪除個案的視窗匯出時，結果留在該視窗，重新開啟後不再顯示', async () => {
    await renderPage();
    const askDelete = async () => {
      await fireEvent.click(screen.getByRole('button', { name: '更多操作，包含刪除個案' }));
      await fireEvent.click(screen.getByRole('menuitem', { name: '刪除個案' }));
      return screen.getByRole('alertdialog');
    };
    let confirm = await askDelete();
    await fireEvent.click(within(confirm).getByRole('button', { name: '匯出紀錄' }));
    const dialog = screen.getByRole('dialog', { name: '匯出諮商紀錄' });
    expect(within(dialog).getByRole('checkbox', { name: '心理師札記' })).toBeChecked();
    await fireEvent.click(within(dialog).getByRole('button', { name: '匯出' }));
    expect(await within(confirm).findByText('已匯出 3 筆紀錄')).toBeInTheDocument();
    expect(toasts).toHaveLength(0);
    await fireEvent.click(within(confirm).getByRole('button', { name: '開啟資料夾' }));
    expect(revealItemInDir).toHaveBeenCalledWith('/tmp/紀錄.docx');

    await fireEvent.click(within(confirm).getByRole('button', { name: '取消' }));
    confirm = await askDelete();
    expect(within(confirm).getByText('建議先匯出紀錄留存。')).toBeInTheDocument();
  });

  it('刪除個案要輸入個案代號才能按', async () => {
    await renderPage();
    await fireEvent.click(screen.getByRole('button', { name: '更多操作，包含刪除個案' }));
    await fireEvent.click(screen.getByRole('menuitem', { name: '刪除個案' }));
    const dialog = screen.getByRole('alertdialog');
    expect(within(dialog).getByText('刪除個案「測試甲」？')).toBeInTheDocument();
    expect(
      within(dialog).getByText('將一併刪除 3 筆諮商紀錄與 1 個附件，刪除後無法復原。')
    ).toBeInTheDocument();
    const confirm = within(dialog).getByRole('button', { name: '刪除個案' });
    expect(confirm).toBeDisabled();
    const input = within(dialog).getByLabelText('輸入個案代號 T001 以確認');
    await fireEvent.input(input, { target: { value: 'T00' } });
    expect(confirm).toBeDisabled();
    await fireEvent.input(input, { target: { value: 'T001' } });
    expect(confirm).toBeEnabled();
    await fireEvent.click(confirm);
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('delete_case', { id: 1 }));
    await waitFor(() =>
      expect(goto).toHaveBeenLastCalledWith(expect.stringMatching(/\/cases$/), {
        replaceState: true
      })
    );
  });

  it('更多操作可以釘選於側欄，並記入最近開啟', async () => {
    await renderPage();
    expect(invoke).toHaveBeenCalledWith('record_recent_case', { caseId: 1 });
    await fireEvent.click(screen.getByRole('button', { name: '更多操作，包含刪除個案' }));
    await fireEvent.click(screen.getByRole('menuitem', { name: '釘選於側欄' }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('set_case_pinned', { caseId: 1, pinned: true })
    );
    await waitFor(() => expect(toasts.map((toast) => toast.message)).toContain('已釘選於側欄'));
    // 復原會把變更前的位置原樣送回
    await toasts.find((toast) => toast.message === '已釘選於側欄')?.action?.run();
    expect(invoke).toHaveBeenCalledWith('restore_case_sidebar_spot', { caseId: 1, spot: SPOT });
    expect(screen.queryByRole('menu')).toBeNull();
  });

  it('更多操作可以開啟群組的選擇視窗', async () => {
    await renderPage();
    await fireEvent.click(screen.getByRole('button', { name: '更多操作，包含刪除個案' }));
    await fireEvent.click(screen.getByRole('menuitem', { name: '加入群組' }));
    // 視窗由 AppShell 顯示
    expect(groupPicking.current).toMatchObject({ id: 1, name: '測試甲' });
    pickGroups(null);
  });

  it('有結案日期時，設定關閉這個欄位仍在摘要與基本資料顯示；沒有時不列', async () => {
    visibility = { show_case_close_date: false };
    await renderPage();
    const summary = () => screen.getByRole('complementary', { name: '個案摘要' });
    expect(within(summary()).queryByText('結案日期')).not.toBeInTheDocument();
    cleanup();

    item = { ...item, case_status: '結案', case_close_date: '2026-12-23' };
    await renderPage();
    expect(within(summary()).getByText('結案日期')).toBeInTheDocument();
    expect(within(summary()).getByText('2026-12-23')).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('tab', { name: '基本資料' }));
    expect(screen.getByText('2026-12-23')).toBeInTheDocument();
    expect(screen.queryByText(/已填寫的欄位未顯示/)).not.toBeInTheDocument();
  });

  it('點狀態標籤直接變更；改為結案時說明已填入結案日期，並可復原', async () => {
    const usual = invoke.getMockImplementation()!;
    const before = { status: '晤談中', close_date: null };
    const after = { status: '結案', close_date: '2026-12-19' };
    invoke.mockImplementation(async (command: string, args?: Record<string, unknown>) => {
      if (command === 'change_case_status') {
        item = { ...item, case_status: '結案', case_close_date: '2026-12-19' };
        return { before, after };
      }
      return usual(command, args);
    });
    await renderPage();
    await fireEvent.click(screen.getByRole('button', { name: '個案狀態：晤談中，變更狀態' }));
    const menu = screen.getByRole('menu', { name: '變更狀態' });
    expect(within(menu).getByRole('menuitemradio', { name: /晤談中/ })).toHaveAttribute(
      'aria-checked',
      'true'
    );
    await fireEvent.click(within(menu).getByRole('menuitemradio', { name: /結案/ }));
    expect(invoke).toHaveBeenCalledWith(
      'change_case_status',
      expect.objectContaining({ caseId: 1, status: '結案' })
    );
    expect(
      await screen.findByRole('button', { name: '個案狀態：結案，變更狀態' })
    ).toBeInTheDocument();
    const toast = toasts.find((own) => own.message.includes('結案日期已填入今天'));
    await toast?.action?.run();
    expect(invoke).toHaveBeenCalledWith('restore_case_status', { caseId: 1, value: before });
  });

  it('在紀錄上按右鍵，可只匯出那一筆', async () => {
    await renderPage();
    const record = screen.getByRole('heading', { level: 2, name: '第 3 次晤談' });
    await fireEvent.contextMenu(record, { clientX: 40, clientY: 40 });
    const menu = screen.getByRole('menu', { name: '第 3 次晤談' });
    expect(
      within(menu)
        .getAllByRole('menuitem')
        .map((own) => own.textContent?.trim())
    ).toEqual(['編輯紀錄', '展開', '匯出此筆紀錄…', '刪除紀錄…']);
    await fireEvent.click(within(menu).getByRole('menuitem', { name: '匯出此筆紀錄…' }));
    await fireEvent.click(await screen.findByRole('button', { name: '匯出' }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('export_sessions', {
        request: expect.objectContaining({ session_ids: [3] })
      })
    );
  });

  it('由右鍵選單匯出時，讀完個案後開啟匯出視窗', async () => {
    await exportCase(1);
    await renderPage();
    expect(await screen.findByText('匯出諮商紀錄')).toBeInTheDocument();
  });

  it('從搜尋結果過來時展開那一筆紀錄，已在這一頁時也可以', async () => {
    await showRecord(1, 3);
    await renderPage();
    const toggle = (name: RegExp) => screen.getByRole('button', { name, expanded: true });
    await waitFor(() => expect(toggle(/^第 3 次晤談/)).toHaveFocus());
    expect(screen.getAllByText('#睡眠').length).toBeGreaterThan(0);

    await fireEvent.click(screen.getByRole('tab', { name: '基本資料' }));
    await showRecord(1, 1);
    await waitFor(() => expect(toggle(/^初談/)).toHaveFocus());
  });

  it('讀取失敗時說明並可重試', async () => {
    failOnce = true;
    render(CasePage, { caseId: 1 });
    expect(await screen.findByText('無法讀取個案資料')).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: '重新讀取' }));
    expect(await screen.findByRole('heading', { level: 1, name: '測試甲' })).toBeInTheDocument();
  });
});

describe('版面較窄或清單收合時', () => {
  afterEach(() => vi.restoreAllMocks());

  it('摘要收成一列放在紀錄上方，按下後展開', async () => {
    vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(600);
    render(CasePage, { caseId: 1 });
    const fold = await screen.findByRole('button', { name: /^個案摘要/ });
    expect(plain(fold.textContent ?? '')).toContain('每週六 14:00、諮商室 B、危機程度 中');
    expect(fold).toHaveAttribute('aria-expanded', 'false');
    expect(screen.queryByText('通報狀況')).toBeNull();
    await fireEvent.click(fold);
    expect(fold).toHaveAttribute('aria-expanded', 'true');
    expect(screen.getByText('通報狀況')).toBeInTheDocument();
  });

  it('清單收合後，路徑前面有展開的按鈕', async () => {
    render(CasePage, { caseId: 1 });
    await screen.findByRole('heading', { name: '測試甲' });
    expect(screen.queryByRole('button', { name: '展開個案清單' })).toBeNull();
    await togglePane('clientList');
    await fireEvent.click(await screen.findByRole('button', { name: '展開個案清單' }));
    await waitFor(() => expect(screen.queryByRole('button', { name: '展開個案清單' })).toBeNull());
  });
});
