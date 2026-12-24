// 在個案頁點選資料直接修改（畫布 A150 至 A154）
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
const pick = vi.fn();
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: (...args: unknown[]) => pick(...args) }));
vi.mock('@tauri-apps/plugin-opener', () => ({ revealItemInDir: vi.fn() }));
const goto = vi.fn();
vi.mock('$app/navigation', () => ({ goto: (...args: unknown[]) => goto(...args) }));

import { flushDrafts } from '#lib/drafts.ts';
import type { Case } from '#lib/types.ts';
import MenuHost from '#lib/ui/MenuHost.svelte';
import { problems, toasts } from '#lib/ui/toast.svelte.ts';
import { choicesOf, editKindOf, fullLabel, tidy } from './caseEdit.svelte.ts';
import CasePage from './CasePage.svelte';

let item: Record<string, unknown>;
let draft: string | null;
let refuse: string | null;
/** 有值時，儲存要等它完成 */
let slow: Promise<void> | null;

const calls = (command: string) =>
  invoke.mock.calls.filter((call) => call[0] === command).map((call) => call[1]);
const updates = () => calls('update_case_fields').map((args) => args.changes);
const field = (name: string | RegExp) => screen.findByRole('button', { name });
const input = (name: string) => screen.getByRole<HTMLInputElement>('textbox', { name });

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] });
  vi.setSystemTime(new Date(2026, 11, 19, 10, 0));
  Element.prototype.scrollIntoView = vi.fn();
  item = {
    id: 1,
    client_id: 'T001',
    name: '測試甲',
    gender: '女',
    birth_date: '1996-03-12',
    identifier_no: '',
    phone: '0912-345-678',
    case_status: '晤談中',
    risk_level: '中',
    report_status: '不適用',
    case_open_date: '2026-11-21',
    is_recorded: 0,
    is_flexible_time: 0,
    recurr_day_of_week: 6,
    recurr_start_time: '14:00',
    recurr_interval_weeks: 1,
    counseling_location: '諮商室 B',
    case_conceptualization: '以認知重建為主軸。',
    case_tags: '#睡眠',
    leave_count: 1
  };
  draft = null;
  refuse = null;
  slow = null;
  goto.mockReset();
  toasts.length = 0;
  problems.length = 0;
  pick.mockReset();
  invoke.mockReset();
  invoke.mockImplementation(async (command: string, args: Record<string, never> = {}) => {
    switch (command) {
      case 'get_case_details':
        return { ...item };
      case 'update_case_fields': {
        if (slow) await slow;
        if (refuse) throw refuse;
        const changes = args.changes as Record<string, unknown>;
        const before = Object.fromEntries(
          Object.keys(changes).map((key) => [key, item[key] ?? null])
        );
        item = { ...item, ...changes };
        return before;
      }
      case 'list_cases':
        return [{ ...item }, { ...item, id: 2, name: '測試乙', recurr_day_of_week: 2 }];
      case 'list_sessions':
      case 'list_case_attachments':
      case 'list_appointments_by_date_range':
        return [];
      case 'get_field_visibility_settings':
        return {};
      case 'get_schedule_preferences':
        return { pendingDays: 14, sessionMinutes: 50 };
      case 'load_draft':
        return draft;
      case 'save_draft':
        draft = args.content;
        return null;
      case 'discard_draft':
        draft = null;
        return null;
      case 'add_attachment_file':
        return 'attachment:9/家庭圖.png';
      default:
        return null;
    }
  });
});

async function renderPage(tab?: string) {
  render(MenuHost);
  const page = render(CasePage, { caseId: 1 });
  await screen.findByRole('heading', { level: 1, name: '測試甲' });
  if (tab) await fireEvent.click(screen.getByRole('tab', { name: tab }));
  return page;
}

/** 讓儲存停在途中，呼叫回傳的函式才完成 */
function holdSaving(): () => void {
  let release = () => {};
  slow = new Promise((resolve) => (release = resolve));
  return () => {
    slow = null;
    release();
  };
}

/** 點選畫面上別的地方 */
async function clickElsewhere() {
  const elsewhere = screen.getByRole('tablist');
  await fireEvent.pointerDown(elsewhere);
  await fireEvent.pointerUp(elsewhere);
}

describe('文字欄位', () => {
  it('點選後在原處修改，按 Enter 儲存並可復原', async () => {
    await renderPage();
    await fireEvent.click(await field('晤談地點：諮商室 B'));
    expect(input('晤談地點')).toHaveFocus();
    await fireEvent.input(input('晤談地點'), { target: { value: ' 諮商室 C ' } });
    await fireEvent.keyDown(input('晤談地點'), { key: 'Enter' });
    const saved = await field('晤談地點：諮商室 C');
    await waitFor(() => expect(saved).toHaveFocus());
    expect(updates()).toEqual([{ counseling_location: '諮商室 C' }]);
    expect(toasts.at(-1)?.message).toBe('晤談地點已更新');

    await toasts.at(-1)?.action?.run();
    expect(updates().at(-1)).toEqual({ counseling_location: '諮商室 B' });
    expect(await field('晤談地點：諮商室 B')).toBeInTheDocument();
  });

  it('Ctrl Z 復原剛才的修改', async () => {
    await renderPage();
    await fireEvent.click(await field('晤談地點：諮商室 B'));
    await fireEvent.input(input('晤談地點'), { target: { value: '線上' } });
    await fireEvent.keyDown(input('晤談地點'), { key: 'Enter' });
    await field('晤談地點：線上');
    await fireEvent.keyDown(window, { key: 'z', ctrlKey: true });
    expect(await field('晤談地點：諮商室 B')).toBeInTheDocument();
    expect(toasts.at(-1)?.message).toBe('已復原');
  });

  it('點選別處也會儲存；沒有改就不寫入', async () => {
    await renderPage();
    await fireEvent.click(await field('晤談地點：諮商室 B'));
    await clickElsewhere();
    await field('晤談地點：諮商室 B');
    expect(updates()).toEqual([]);

    await fireEvent.click(await field('晤談地點：諮商室 B'));
    await fireEvent.input(input('晤談地點'), { target: { value: '' } });
    await clickElsewhere();
    expect(await field('晤談地點：未填寫')).toBeInTheDocument();
    expect(updates()).toEqual([{ counseling_location: null }]);
  });

  it('Esc 取消；用注音選字時按的 Enter 與 Esc 不算', async () => {
    await renderPage();
    await fireEvent.click(await field('晤談地點：諮商室 B'));
    await fireEvent.input(input('晤談地點'), { target: { value: '線上' } });
    await fireEvent.keyDown(input('晤談地點'), { key: 'Enter', keyCode: 229 });
    await fireEvent.keyDown(input('晤談地點'), { key: 'Escape', isComposing: true });
    expect(input('晤談地點')).toHaveValue('線上');
    await fireEvent.keyDown(input('晤談地點'), { key: 'Escape' });
    expect(await field('晤談地點：諮商室 B')).toHaveFocus();
    expect(updates()).toEqual([]);
  });

  it('Mac 先結束組字才送出 Esc，這一下也只取消組字', async () => {
    await renderPage();
    await fireEvent.click(await field('晤談地點：諮商室 B'));
    await fireEvent.input(input('晤談地點'), { target: { value: '線上' } });
    await fireEvent.compositionEnd(input('晤談地點'));
    await fireEvent.keyDown(input('晤談地點'), { key: 'Escape' });
    expect(input('晤談地點')).toHaveValue('線上');
    await new Promise((done) => setTimeout(done, 60));
    await fireEvent.keyDown(input('晤談地點'), { key: 'Escape' });
    expect(await field('晤談地點：諮商室 B')).toHaveFocus();
  });

  it('Tab 儲存並接著修改下一項', async () => {
    await renderPage('基本資料');
    await fireEvent.click(await field('電話：0912-●●●-●●8'));
    // 修改時顯示完整內容
    expect(input('電話')).toHaveValue('0912-345-678');
    await fireEvent.input(input('電話'), { target: { value: '0900-000-000' } });
    await fireEvent.keyDown(input('電話'), { key: 'Tab' });
    await waitFor(() => expect(input('Email')).toHaveFocus());
    expect(updates()).toEqual([{ phone: '0900-000-000' }]);
  });

  it('鍵盤移到欄位後按 Enter 開始修改', async () => {
    await renderPage();
    const place = await field('晤談地點：諮商室 B');
    place.focus();
    await fireEvent.keyDown(place, { key: 'Enter' });
    expect(input('晤談地點')).toHaveFocus();
  });

  it('切換分頁時存入正在修改的內容', async () => {
    await renderPage();
    await fireEvent.click(await field('晤談地點：諮商室 B'));
    await fireEvent.input(input('晤談地點'), { target: { value: '線上' } });
    await fireEvent.click(screen.getByRole('tab', { name: '基本資料' }));
    expect(await field('晤談地點：線上')).toBeInTheDocument();
    expect(updates()).toEqual([{ counseling_location: '線上' }]);
  });

  it('關閉程式前存入正在修改的內容', async () => {
    await renderPage();
    await fireEvent.click(await field('晤談地點：諮商室 B'));
    await fireEvent.input(input('晤談地點'), { target: { value: '線上' } });
    expect(await flushDrafts()).toBe(true);
    expect(updates()).toEqual([{ counseling_location: '線上' }]);
  });
});

describe('儲存途中與離開頁面', () => {
  const editPlace = async (value: string) => {
    await fireEvent.click(await field('晤談地點：諮商室 B'));
    await fireEvent.input(input('晤談地點'), { target: { value } });
  };

  it('儲存途中又打的字不會不見，再按一次就存入', async () => {
    await renderPage();
    await editPlace('線上');
    const release = holdSaving();
    await fireEvent.keyDown(input('晤談地點'), { key: 'Enter' });
    await fireEvent.input(input('晤談地點'), { target: { value: '線上（視訊）' } });
    release();
    await waitFor(() => expect(toasts.at(-1)?.message).toBe('晤談地點已更新'));
    expect(input('晤談地點')).toHaveValue('線上（視訊）');
    await fireEvent.keyDown(input('晤談地點'), { key: 'Enter' });
    await field('晤談地點：線上（視訊）');
    expect(updates()).toHaveLength(2);
  });

  it('儲存途中又打了字就離開，也會存入', async () => {
    const page = await renderPage();
    await editPlace('線上');
    const release = holdSaving();
    await fireEvent.keyDown(input('晤談地點'), { key: 'Enter' });
    await fireEvent.input(input('晤談地點'), { target: { value: '線上（視訊）' } });
    page.unmount();
    release();
    await waitFor(() => expect(updates()).toHaveLength(2));
    expect(updates().at(-1)).toEqual({ counseling_location: '線上（視訊）' });
    expect(problems).toHaveLength(0);
  });

  it('關閉程式時，儲存途中又打的字也會存入', async () => {
    await renderPage();
    await editPlace('線上');
    const release = holdSaving();
    const closing = flushDrafts();
    await fireEvent.input(input('晤談地點'), { target: { value: '線上（視訊）' } });
    release();
    expect(await closing).toBe(true);
    expect(updates().at(-1)).toEqual({ counseling_location: '線上（視訊）' });
  });

  it('Ctrl S 儲存後焦點留在這個欄位', async () => {
    await renderPage();
    await editPlace('線上');
    window.dispatchEvent(new CustomEvent('app-save-trigger'));
    const saved = await field('晤談地點：線上');
    await waitFor(() => expect(saved).toHaveFocus());
  });

  it('儲存完成時已換到另一位個案：Ctrl Z 不會改到前一位', async () => {
    const page = await renderPage();
    await editPlace('線上');
    const release = holdSaving();
    page.unmount();
    render(CasePage, { caseId: 2 });
    await field('晤談地點：諮商室 B');
    release();
    await waitFor(() => expect(toasts.at(-1)?.message).toBe('晤談地點已更新'));
    await fireEvent.keyDown(window, { key: 'z', ctrlKey: true });
    expect(updates()).toHaveLength(1);
    // 訊息上的「復原」仍然有效
    await toasts.at(-1)?.action?.run();
    expect(calls('update_case_fields').at(-1)).toMatchObject({ caseId: 1 });
  });

  it('看不懂的日期在離開分頁時說明，不會不聲不響地不見', async () => {
    await renderPage();
    await fireEvent.click(await field('開案日期：2026-11-21'));
    await fireEvent.input(input('開案日期'), { target: { value: '不是日期' } });
    await fireEvent.click(screen.getByRole('tab', { name: '基本資料' }));
    await waitFor(() => expect(problems.at(-1)?.title).toBe('無法更新開案日期'));
    expect(problems.at(-1)?.body).toContain('無法辨識的日期');
    expect(updates()).toEqual([]);
  });
});

describe('標題列的姓名與個案代號', () => {
  it('姓名不可空白：留在修改狀態並說明，不擋下關閉程式', async () => {
    await renderPage();
    const heading = screen.getByRole('heading', { level: 1 });
    await fireEvent.click(within(heading).getByRole('button', { name: '測試甲' }));
    await fireEvent.input(input('姓名'), { target: { value: ' ' } });
    await fireEvent.keyDown(input('姓名'), { key: 'Enter' });
    expect(await screen.findByRole('alert')).toHaveTextContent('請填寫姓名。');
    expect(input('姓名')).toHaveAttribute('aria-invalid', 'true');
    expect(updates()).toEqual([]);
    expect(await flushDrafts()).toBe(true);
  });

  it('個案代號已使用時說明，改過後說明消失', async () => {
    refuse = 'CASE_CLIENT_ID_TAKEN';
    await renderPage();
    await fireEvent.click(await screen.findByRole('button', { name: 'T001' }));
    await fireEvent.input(input('個案代號'), { target: { value: 'T002' } });
    await fireEvent.keyDown(input('個案代號'), { key: 'Enter' });
    expect(await screen.findByRole('alert')).toHaveTextContent('此個案代號已使用。');
    await fireEvent.input(input('個案代號'), { target: { value: 'T003' } });
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });
});

describe('選項與日期', () => {
  it('選項開啟選單，選了就儲存', async () => {
    await renderPage();
    await fireEvent.click(await field('危機程度：中'));
    const menu = screen.getByRole('menu', { name: '危機程度' });
    expect(within(menu).getByRole('menuitemradio', { name: /中/ })).toHaveAttribute(
      'aria-checked',
      'true'
    );
    await fireEvent.click(within(menu).getByRole('menuitemradio', { name: /高/ }));
    expect(await field('危機程度：高')).toBeInTheDocument();
    expect(updates()).toEqual([{ risk_level: '高' }]);
  });

  it('選單存不了時以訊息說明', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => undefined);
    refuse = 'NOT_SIGNED_IN';
    await renderPage();
    await fireEvent.click(await field('危機程度：中'));
    await fireEvent.click(screen.getByRole('menuitemradio', { name: /高/ }));
    await waitFor(() => expect(problems.at(-1)?.title).toBe('無法更新危機程度'));
    expect(await field('危機程度：中')).toBeInTheDocument();
  });

  it('日期可以直接打字；看不懂的日期留在修改狀態', async () => {
    await renderPage();
    await fireEvent.click(await field('開案日期：2026-11-21'));
    await fireEvent.input(input('開案日期'), { target: { value: '不是日期' } });
    await fireEvent.keyDown(input('開案日期'), { key: 'Enter' });
    expect(input('開案日期')).toHaveValue('不是日期');
    expect(updates()).toEqual([]);
    await fireEvent.input(input('開案日期'), { target: { value: '2026-11-20' } });
    await fireEvent.keyDown(input('開案日期'), { key: 'Enter' });
    expect(await field('開案日期：2026-11-20')).toBeInTheDocument();
    expect(updates()).toEqual([{ case_open_date: '2026-11-20' }]);
  });

  it('請假次數由行事曆計算，不能修改', async () => {
    await renderPage();
    await field('晤談地點：諮商室 B');
    expect(screen.getByText('1 次')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /請假/ })).not.toBeInTheDocument();
  });
});

describe('固定時段', () => {
  it('在小視窗修改，按「儲存」才存入；與其他個案重疊時提醒', async () => {
    await renderPage();
    await fireEvent.click(await field('固定時段：每週六 14:00'));
    const panel = screen.getByRole('dialog', { name: '修改固定時段' });
    await fireEvent.click(within(panel).getByRole('button', { name: '星期二' }));
    expect(
      await within(panel).findByText(/已有固定時段（測試乙）。仍可儲存。/)
    ).toBeInTheDocument();
    // 改過之後點選別處不會關閉
    await clickElsewhere();
    expect(panel).toBeInTheDocument();
    expect(updates()).toEqual([]);
    await fireEvent.click(within(panel).getByRole('button', { name: '儲存' }));
    expect(await field('固定時段：每週二 14:00')).toBeInTheDocument();
    expect(updates()).toEqual([
      {
        recurr_day_of_week: 2,
        recurr_start_time: '14:00',
        recurr_interval_weeks: 1,
        recurr_anchor_date: null,
        is_flexible_time: 0
      }
    ]);
    expect(toasts.at(-1)?.message).toBe('固定時段已更新');
  });

  it('沒有改時點選別處就關閉；Esc 不儲存', async () => {
    await renderPage();
    await fireEvent.click(await field('固定時段：每週六 14:00'));
    await clickElsewhere();
    expect(screen.queryByRole('dialog', { name: '修改固定時段' })).not.toBeInTheDocument();
    await fireEvent.click(await field('固定時段：每週六 14:00'));
    const panel = screen.getByRole('dialog', { name: '修改固定時段' });
    await fireEvent.click(within(panel).getByRole('button', { name: '隔週' }));
    await fireEvent.keyDown(panel, { key: 'Escape' });
    expect(screen.queryByRole('dialog', { name: '修改固定時段' })).not.toBeInTheDocument();
    expect(updates()).toEqual([]);
  });

  it('選了星期卻沒有時間時說明；再按一次星期就取消固定時段', async () => {
    await renderPage();
    await fireEvent.click(await field('固定時段：每週六 14:00'));
    const panel = screen.getByRole('dialog', { name: '修改固定時段' });
    await fireEvent.input(within(panel).getByLabelText('固定開始時間'), { target: { value: '' } });
    await fireEvent.click(within(panel).getByRole('button', { name: '儲存' }));
    expect(within(panel).getByRole('alert')).toHaveTextContent('請填寫固定開始時間。');
    await fireEvent.click(within(panel).getByRole('button', { name: '星期六' }));
    await fireEvent.click(within(panel).getByRole('button', { name: '儲存' }));
    expect(await field('固定時段：未填寫')).toBeInTheDocument();
    expect(updates()[0]).toMatchObject({ recurr_day_of_week: null, recurr_start_time: null });
  });
});

describe('再點一次固定時段', () => {
  it('沒有改就關閉；改過之後不關閉，也不會未經儲存就寫入', async () => {
    await renderPage();
    const value = await field('固定時段：每週六 14:00');
    const panel = () => screen.queryByRole('dialog', { name: '修改固定時段' });
    await fireEvent.click(value);
    expect(panel()).toBeInTheDocument();
    await fireEvent.click(value);
    expect(panel()).not.toBeInTheDocument();

    await fireEvent.click(value);
    await fireEvent.click(within(panel()!).getByRole('button', { name: '星期二' }));
    await fireEvent.click(value);
    expect(panel()).toBeInTheDocument();
    expect(updates()).toEqual([]);
  });
});

describe('固定時段改到一半就離開', () => {
  const change = async (label: string, value?: string) => {
    await renderPage();
    await fireEvent.click(await field('固定時段：每週六 14:00'));
    const panel = screen.getByRole('dialog', { name: '修改固定時段' });
    if (value === undefined) {
      await fireEvent.click(within(panel).getByRole('button', { name: label }));
    } else await fireEvent.input(within(panel).getByLabelText(label), { target: { value } });
  };
  const leave = () => fireEvent.click(screen.getByRole('tab', { name: '基本資料' }));

  it('存入修改的內容，並可復原', async () => {
    await change('星期二');
    await leave();
    await waitFor(() => expect(toasts.at(-1)?.message).toBe('固定時段已更新'));
    expect(updates()).toHaveLength(1);
    expect(updates()[0]).toMatchObject({ recurr_day_of_week: 2 });
  });

  it('只填了一半時說明', async () => {
    await change('固定開始時間', '');
    await leave();
    await waitFor(() => expect(problems.at(-1)?.title).toBe('無法更新固定時段'));
    expect(problems.at(-1)?.body).toBe('請填寫固定開始時間。');
    expect(updates()).toEqual([]);
  });

  it('存不了時以訊息說明', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => undefined);
    await change('星期二');
    refuse = 'NOT_SIGNED_IN';
    await leave();
    await waitFor(() => expect(problems.at(-1)?.title).toBe('無法更新固定時段'));
  });

  it('關閉程式前存入；只填了一半時不擋下關閉', async () => {
    await change('星期二');
    expect(await flushDrafts()).toBe(true);
    expect(updates()).toHaveLength(1);
    expect(screen.queryByRole('dialog', { name: '修改固定時段' })).not.toBeInTheDocument();
  });
});

describe('個案標籤', () => {
  it('Mac 組字中按 Esc，剛加入的標籤還在', async () => {
    await renderPage();
    await fireEvent.click(await field('個案標籤：#睡眠'));
    const box = screen.getByRole('textbox', { name: '新標籤' });
    await fireEvent.input(box, { target: { value: '家庭' } });
    await fireEvent.keyDown(box, { key: 'Enter' });
    await fireEvent.compositionEnd(box);
    await fireEvent.keyDown(box, { key: 'Escape' });
    expect(screen.getByRole('button', { name: '移除標籤「家庭」' })).toBeInTheDocument();
    await clickElsewhere();
    expect(await field(/^個案標籤：#睡眠 #家庭$/)).toBeInTheDocument();
    await new Promise((done) => setTimeout(done, 60));
  });

  it('Enter 加入標籤，點選別處時一起存入', async () => {
    await renderPage();
    await fireEvent.click(await field('個案標籤：#睡眠'));
    const box = screen.getByRole('textbox', { name: '新標籤' });
    await fireEvent.input(box, { target: { value: '家庭' } });
    await fireEvent.keyDown(box, { key: 'Enter' });
    await fireEvent.input(box, { target: { value: '#考試' } });
    await clickElsewhere();
    expect(await field(/^個案標籤：#睡眠 #家庭 #考試$/)).toBeInTheDocument();
    expect(updates()).toEqual([{ case_tags: '#睡眠 #家庭 #考試' }]);
  });
});

describe('長篇文字', () => {
  const open = async () => {
    const page = await renderPage('臨床資訊');
    await fireEvent.click(await field('個案概念化：以認知重建為主軸。'));
    return page;
  };

  it('Enter 換行，按「儲存」存入', async () => {
    await open();
    const area = input('個案概念化');
    await fireEvent.keyDown(area, { key: 'Enter' });
    expect(area).toBeInTheDocument();
    await fireEvent.input(area, { target: { value: '第一行\n第二行' } });
    await fireEvent.click(screen.getByRole('button', { name: '儲存' }));
    expect(await field(/^個案概念化：第一行/)).toBeInTheDocument();
    expect(updates()).toEqual([{ case_conceptualization: '第一行\n第二行' }]);
    await waitFor(() => expect(draft).toBeNull());
  });

  it('改過之後取消，可以復原到取消前的內容', async () => {
    await open();
    await fireEvent.input(input('個案概念化'), { target: { value: '改寫中' } });
    await fireEvent.keyDown(input('個案概念化'), { key: 'Escape' });
    expect(await field('個案概念化：以認知重建為主軸。')).toBeInTheDocument();
    expect(toasts.at(-1)?.message).toBe('已取消修改');
    await toasts.at(-1)?.action?.run();
    await waitFor(() => expect(input('個案概念化')).toHaveValue('改寫中'));
    expect(updates()).toEqual([]);
  });

  it('取消後又點了同一欄再復原，仍回到取消前的內容', async () => {
    await open();
    await fireEvent.input(input('個案概念化'), { target: { value: '改寫中' } });
    await fireEvent.keyDown(input('個案概念化'), { key: 'Escape' });
    await fireEvent.click(await field('個案概念化：以認知重建為主軸。'));
    expect(input('個案概念化')).toHaveValue('以認知重建為主軸。');
    // 按「復原」也是點選別處
    await clickElsewhere();
    await toasts.at(-1)?.action?.run();
    await waitFor(() => expect(input('個案概念化')).toHaveValue('改寫中'));
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(input('個案概念化')).toHaveValue('改寫中');
    await waitFor(() => expect(JSON.parse(draft ?? '{}').value).toBe('改寫中'));
    expect(updates()).toEqual([]);
  });

  it('取消後換到別的分頁再復原，會回到原本的分頁', async () => {
    await open();
    await fireEvent.input(input('個案概念化'), { target: { value: '改寫中' } });
    await fireEvent.keyDown(input('個案概念化'), { key: 'Escape' });
    await fireEvent.click(screen.getByRole('tab', { name: '基本資料' }));
    await toasts.at(-1)?.action?.run();
    await waitFor(() => expect(input('個案概念化')).toHaveValue('改寫中'));
    expect(screen.getByRole('tab', { name: '臨床資訊' })).toHaveAttribute('aria-selected', 'true');
  });

  it('取消後離開這位個案再復原，回到個案頁並詢問是否繼續編輯', async () => {
    const page = await open();
    await fireEvent.input(input('個案概念化'), { target: { value: '改寫中' } });
    await fireEvent.keyDown(input('個案概念化'), { key: 'Escape' });
    page.unmount();
    await toasts.at(-1)?.action?.run();
    await waitFor(() => expect(goto).toHaveBeenCalledWith(expect.stringMatching(/\/cases\/1$/)));
    expect(JSON.parse(draft ?? '')).toEqual({ field: 'case_conceptualization', value: '改寫中' });
  });

  it('取消後離開又回來才復原，頁面會詢問是否繼續編輯', async () => {
    const page = await open();
    await fireEvent.input(input('個案概念化'), { target: { value: '改寫中' } });
    await fireEvent.keyDown(input('個案概念化'), { key: 'Escape' });
    page.unmount();
    await renderPage();
    await toasts.at(-1)?.action?.run();
    expect(await screen.findByText('「個案概念化」有尚未儲存的內容')).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: '繼續編輯' }));
    await waitFor(() => expect(input('個案概念化')).toHaveValue('改寫中'));
  });

  it('另一欄存入時，不會清掉這一欄還沒決定的內容', async () => {
    draft = JSON.stringify({ field: 'medical_history', value: '寫到一半' });
    await open();
    await screen.findByText(/有尚未儲存的內容/);
    await fireEvent.input(input('個案概念化'), { target: { value: '改寫中' } });
    await fireEvent.click(screen.getByRole('button', { name: '儲存' }));
    await waitFor(() => expect(updates()).toHaveLength(1));
    await waitFor(() => expect(JSON.parse(draft ?? '{}').field).toBe('medical_history'));
  });

  it('上次沒有儲存就關閉的內容，可以繼續編輯或捨棄', async () => {
    draft = JSON.stringify({ field: 'case_conceptualization', value: '寫到一半' });
    await renderPage();
    expect(await screen.findByText('「個案概念化」有尚未儲存的內容')).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: '繼續編輯' }));
    await waitFor(() => expect(input('個案概念化')).toHaveValue('寫到一半'));
    expect(screen.queryByText('「個案概念化」有尚未儲存的內容')).not.toBeInTheDocument();
  });

  it('捨棄後清掉草稿；舊版表單的草稿直接清掉', async () => {
    draft = JSON.stringify({ field: 'medical_history', value: '寫到一半' });
    const page = await renderPage();
    await fireEvent.click(await screen.findByRole('button', { name: '捨棄' }));
    await waitFor(() => expect(draft).toBeNull());
    page.unmount();

    draft = JSON.stringify({ client_id: 'T001', name: '測試甲', text: {} });
    await renderPage();
    await waitFor(() => expect(draft).toBeNull());
    expect(screen.queryByRole('button', { name: '捨棄' })).not.toBeInTheDocument();
  });
});

describe('家庭圖', () => {
  it('還沒有時直接選檔案，加入後寫入欄位', async () => {
    pick.mockResolvedValue('/tmp/家庭圖.png');
    await renderPage('臨床資訊');
    await fireEvent.click(await field('家庭圖：未填寫'));
    await waitFor(() =>
      expect(updates()).toEqual([{ family_genogram: 'attachment:9/家庭圖.png' }])
    );
    expect(await field('家庭圖：家庭圖.png')).toBeInTheDocument();
  });

  it('已有時可以更換或移除', async () => {
    item.family_genogram = 'attachment:3/舊圖.png';
    await renderPage('臨床資訊');
    await fireEvent.click(await field('家庭圖：舊圖.png'));
    expect(screen.getAllByRole('menuitem')).toHaveLength(2);
    await fireEvent.click(screen.getByRole('menuitem', { name: '移除' }));
    expect(await field('家庭圖：未填寫')).toBeInTheDocument();
    expect(updates()).toEqual([{ family_genogram: null }]);
  });
});

describe('計算', () => {
  it('每種欄位的修改方式', () => {
    expect(editKindOf('leave_count')).toBeNull();
    expect(editKindOf('name')).toBe('text');
    expect(editKindOf('birth_date')).toBe('date');
    expect(editKindOf('gender')).toBe('choice');
    expect(editKindOf('case_status')).toBe('status');
    expect(editKindOf('medical_history')).toBe('long');
    expect(editKindOf('family_genogram')).toBe('file');
  });

  it('舊資料的其他寫法仍列在選單', () => {
    const old = { gender: '其他', case_source: '轉介單' } as unknown as Case;
    expect(choicesOf(old, 'gender').filter((choice) => choice.checked)).toHaveLength(1);
    expect(choicesOf(old, 'gender').find((choice) => choice.checked)?.value).toBe('其他');
  });

  it('長篇文字保留排版，只有空白等於沒有填', () => {
    expect(tidy('long', '  一\n二 ')).toBe('  一\n二 ');
    expect(tidy('long', ' \n ')).toBe('');
    expect(tidy('text', ' 一 ')).toBe('一');
  });

  it('緊急聯絡人的欄位寫明是誰的', () => {
    expect(fullLabel('emergency_contact_phone')).toBe('緊急聯絡人電話');
    expect(fullLabel('phone')).toBe('電話');
  });
});
