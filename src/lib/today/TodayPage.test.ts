import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
const goto = vi.fn();
vi.mock('$app/navigation', () => ({ goto: (...args: unknown[]) => goto(...args) }));

import { takeRecordRequest } from '#lib/navigation.ts';
import type { GeneralPreferences } from '#lib/preferences.svelte.ts';
import { tour } from '#lib/tour/tour.svelte.ts';
import { dismissAllToasts, problems, toasts } from '#lib/ui/toast.svelte.ts';
import type { Case } from '#lib/types.ts';
import TodayPage from '../../routes/+page.svelte';
import type { TodayData } from './schedule.ts';

// 查詢時畫面文字的全形空白會被當成一般空白，查詢字串也要照做
const plain = (text: string) => text.replace(/\s+/g, ' ');

function makeCase(id: number, name: string, fields: Partial<Case> = {}): Case {
  return {
    id,
    client_id: `T${String(id).padStart(3, '0')}`,
    name,
    case_status: '進行中',
    risk_level: '低',
    case_open_date: null,
    recurr_day_of_week: 6,
    recurr_start_time: null,
    is_flexible_time: 0,
    counseling_location: null,
    ...fields
  } as Case;
}

let cases: Case[];
let data: TodayData;
let lastBackup: string | null;
let manualBackup: string | null;
let backupFailure: { at: string; detail: string } | null;
let elsewhere: { frequency: string; keep_count: number } | null;
let failOnce = false;
let unreadable: boolean;
let preferences: { pendingDays: number; sessionMinutes: number };
let general: GeneralPreferences;

beforeEach(() => {
  // 2026-12-19（週六）13:15
  vi.useFakeTimers({ toFake: ['Date'] });
  vi.setSystemTime(new Date(2026, 11, 19, 13, 15));
  cases = [
    makeCase(1, '測試甲', { recurr_start_time: '09:10' }),
    makeCase(2, '測試乙', { recurr_start_time: '11:00' }),
    makeCase(3, '測試丙', {
      recurr_start_time: '14:00',
      risk_level: '中',
      counseling_location: '諮商室 B'
    }),
    makeCase(4, '測試丁', { recurr_start_time: '17:00' })
  ];
  data = {
    sessions: [{ id: 9, case_id: 1, session_date: '2026-12-19', session_time: '09:10' }],
    counts_before_today: [{ case_id: 3, count: 4 }],
    dismissals: []
  };
  lastBackup = new Date(2026, 11, 19, 8, 2).toISOString();
  manualBackup = null;
  backupFailure = null;
  elsewhere = null;
  unreadable = false;
  preferences = { pendingDays: 14, sessionMinutes: 50 };
  general = { startPage: 'today', showHideButton: true, hideHours: 12, hideForever: false };
  invoke.mockReset();
  goto.mockReset();
  invoke.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
    switch (command) {
      case 'list_cases':
        return cases;
      case 'list_appointments_by_date_range':
        return [];
      case 'today_data':
        if (failOnce) {
          failOnce = false;
          throw 'NOT_SIGNED_IN';
        }
        return data;
      case 'get_schedule_preferences':
        return preferences;
      case 'get_general_preferences':
        return general;
      case 'get_backup_settings':
        if (unreadable) throw 'Permission denied';
        return {
          enabled: elsewhere === null,
          backup_dir: null,
          frequency: 'weekly',
          keep_count: 7,
          enabled_elsewhere: elsewhere,
          last_backup_time: lastBackup,
          last_manual_backup_time: manualBackup,
          last_failure: backupFailure
        };
      case 'list_sessions':
        return args.caseId === 3
          ? [
              {
                id: 5,
                case_id: 3,
                session_date: '2026-12-12',
                session_time: '14:00',
                title: null,
                notes: '晤談內容：\n練習以較平衡的說法重述。\n\n評估：\n',
                psychologist_notes: '對晤談的想法：\n下次可溫和探問。',
                created_at: ''
              }
            ]
          : [];
      case 'restore_pending_record':
        data = { ...data, dismissals: [] };
        return null;
      case 'dismiss_pending_record':
        data = {
          ...data,
          dismissals: [
            {
              case_id: args.caseId as number,
              session_date: args.sessionDate as string,
              hidden_until: args.hiddenUntil as string
            }
          ]
        };
        return null;
      default:
        return null;
    }
  });
});

afterEach(() => {
  dismissAllToasts();
  problems.length = 0;
  vi.useRealTimers();
});

describe('今日頁', () => {
  it('上次備份取自動與手動較晚的；自動備份沒有完成時說明並可前往設定', async () => {
    manualBackup = new Date(2026, 11, 19, 9, 30).toISOString();
    render(TodayPage);
    expect(await screen.findByText('已備份，今天 09:30')).toBeInTheDocument();

    backupFailure = { at: new Date(2026, 11, 19, 9, 45).toISOString(), detail: '找不到路徑' };
    window.dispatchEvent(new CustomEvent('backup-finished'));
    expect(await screen.findByText('自動備份未完成')).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: '檢視' }));
    expect(goto).toHaveBeenCalledWith(expect.stringContaining('/settings/backup'));
  });

  it('讀不到備份設定時也說明自動備份未完成', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => undefined);
    unreadable = true;
    render(TodayPage);
    expect(await screen.findByText('自動備份未完成')).toBeInTheDocument();
  });

  it('資料庫啟用過自動備份、這台電腦還沒有時提醒；手動備份過仍會提醒', async () => {
    elsewhere = { frequency: 'daily', keep_count: 5 };
    render(TodayPage);
    expect(
      await screen.findByText('此資料庫先前已啟用自動備份，但這台電腦尚未啟用。')
    ).toBeInTheDocument();

    invoke.mockClear();
    await fireEvent.click(screen.getByRole('button', { name: '啟用自動備份' }));
    // 沿用原本的頻率與份數，並立即備份一次
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('check_and_auto_backup'));
    expect(invoke).toHaveBeenCalledWith('save_backup_settings', {
      settings: { enabled: true, backup_dir: null, frequency: 'daily', keep_count: 5 }
    });
  });

  it('決定不在這台電腦備份後不再提醒；存不了時說明', async () => {
    elsewhere = { frequency: 'daily', keep_count: 5 };
    render(TodayPage);
    const decline = await screen.findByRole('button', { name: '這台電腦不備份' });
    vi.spyOn(console, 'error').mockImplementation(() => undefined);
    invoke.mockRejectedValueOnce('No space left on device (os error 28)');
    await fireEvent.click(decline);
    await waitFor(() => expect(problems).toHaveLength(1));

    elsewhere = null;
    await fireEvent.click(decline);
    expect(await screen.findByText(/已備份，/)).toBeInTheDocument();
    expect(problems).toHaveLength(0);
    expect(invoke).toHaveBeenCalledWith('save_backup_settings', {
      settings: { enabled: false, backup_dir: null, frequency: 'daily', keep_count: 5 }
    });
    expect(invoke).not.toHaveBeenCalledWith('check_and_auto_backup');
  });

  it('列出今天的晤談、下一場的倒數與上次晤談摘要', async () => {
    render(TodayPage);

    expect(await screen.findByText('4 場晤談，已完成 2 場')).toBeInTheDocument();
    expect(screen.getByText(plain('12 月 19 日　週六'))).toBeInTheDocument();
    expect(screen.getByText(plain('已結束　·　紀錄完成'))).toBeInTheDocument();
    expect(screen.getByText(plain('已結束　·　紀錄待補'))).toBeInTheDocument();
    expect(screen.getByText('45 分鐘後')).toBeInTheDocument();
    expect(screen.getByText('危機 中')).toBeInTheDocument();
    expect(screen.getByText(plain('第 5 次晤談　·　諮商室 B'))).toBeInTheDocument();
    expect(screen.getByText('第 1 次晤談')).toBeInTheDocument();

    expect(await screen.findByText(plain('上次晤談　12 月 12 日'))).toBeInTheDocument();
    expect(screen.getByText('練習以較平衡的說法重述。')).toBeInTheDocument();
    expect(screen.getByText('心理師札記：下次可溫和探問。')).toBeInTheDocument();

    expect(screen.getByText('已備份，今天 08:02')).toBeInTheDocument();
    expect(invoke).toHaveBeenCalledWith('today_data', {
      from: '2026-11-30',
      to: '2027-01-17',
      today: '2026-12-19'
    });
  });

  it('待補紀錄列在右欄，按下後帶著日期與時間到個案頁寫紀錄', async () => {
    render(TodayPage);

    const first = await screen.findByRole('button', { name: '測試乙，今天 11:00，寫紀錄' });
    // 過去 14 天內，12-12 與 12-05 兩個週六各四場也都沒有紀錄
    expect(screen.getByText('9 筆')).toBeInTheDocument();
    await fireEvent.click(first);

    expect(goto).toHaveBeenCalled();
    expect(takeRecordRequest(1)).toBeNull();
    expect(takeRecordRequest(2)).toEqual({ date: '2026-12-19', time: '11:00' });
    // 只能取一次
    expect(takeRecordRequest(2)).toBeNull();
  });

  it('按「隱藏」後 12 小時內不再提醒', async () => {
    render(TodayPage);

    await fireEvent.click(await screen.findByRole('button', { name: '隱藏' }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('dismiss_pending_record', {
        caseId: 2,
        sessionDate: '2026-12-19',
        hiddenUntil: '2026-12-20T01:15'
      })
    );
    await waitFor(() =>
      expect(screen.queryByText(plain('已結束　·　紀錄待補'))).not.toBeInTheDocument()
    );
    expect(screen.getByText('8 筆')).toBeInTheDocument();
    expect(toasts.map((toast) => toast.message)).toContain('12 小時內不再提醒這筆待補紀錄');

    // 可以反悔：按「復原」後重新列出
    const toast = toasts.find((entry) => entry.message.startsWith('12 小時內'));
    expect(toast?.action?.label).toBe('復原');
    await toast?.action?.run();
    expect(invoke).toHaveBeenCalledWith('restore_pending_record', {
      caseId: 2,
      sessionDate: '2026-12-19'
    });
    expect(await screen.findByText('9 筆')).toBeInTheDocument();
  });

  it('還沒有個案時引導新增個案與觀看導覽（畫布 A34）', async () => {
    cases = [];
    data = { sessions: [], counts_before_today: [], dismissals: [] };
    lastBackup = null;
    render(TodayPage);

    expect(await screen.findByRole('heading', { name: '尚未建立個案' })).toBeInTheDocument();
    expect(
      screen.getByText('建立個案並設定固定時段後，當天的晤談與待補紀錄將顯示於此。')
    ).toBeInTheDocument();
    expect(screen.queryByText('今天沒有晤談')).not.toBeInTheDocument();
    expect(screen.getByText('沒有待補的紀錄。')).toBeInTheDocument();

    const main = screen.getByRole('main');
    await fireEvent.click(within(main).getByRole('button', { name: '新增個案' }));
    expect(goto).toHaveBeenLastCalledWith(expect.stringMatching(/\/cases\/new$/));
    await fireEvent.click(screen.getByRole('button', { name: '觀看導覽' }));
    expect(tour.open).toBe(true);
    tour.open = false;

    expect(
      await screen.findByText('尚未備份。可於設定調整自動備份的頻率與位置。')
    ).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: '備份設定' }));
    expect(goto).toHaveBeenLastCalledWith(expect.stringContaining('/settings/backup'));
  });

  it('依設定隱藏指定的小時數，或永久隱藏', async () => {
    general = { ...general, hideHours: 3 };
    const { unmount } = render(TodayPage);
    const hide = await screen.findByRole('button', { name: '隱藏' });
    expect(hide).toHaveAttribute('title', '3 小時內不再提醒');
    await fireEvent.click(hide);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('dismiss_pending_record', {
        caseId: 2,
        sessionDate: '2026-12-19',
        hiddenUntil: '2026-12-19T16:15'
      })
    );
    unmount();

    data = { ...data, dismissals: [] };
    general = { ...general, hideForever: true };
    render(TodayPage);
    await fireEvent.click(await screen.findByRole('button', { name: '隱藏' }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('dismiss_pending_record', {
        caseId: 2,
        sessionDate: '2026-12-19',
        hiddenUntil: null
      })
    );
    await waitFor(() =>
      expect(toasts.map((toast) => toast.message)).toContain('已隱藏此筆待補紀錄，將不再提醒')
    );
  });

  it('設定不顯示「隱藏」按鈕時只能寫紀錄', async () => {
    general = { ...general, showHideButton: false };
    render(TodayPage);

    expect(
      await screen.findByRole('button', { name: '測試乙，今天 11:00，寫紀錄' })
    ).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: '隱藏' })).not.toBeInTheDocument();
  });

  it('依設定的待補範圍讀取與列出', async () => {
    preferences = { pendingDays: 0, sessionMinutes: 50 };
    render(TodayPage);

    expect(await screen.findByText('1 筆')).toBeInTheDocument();
    expect(invoke).toHaveBeenCalledWith('today_data', {
      from: '2026-12-14',
      to: '2027-01-17',
      today: '2026-12-19'
    });
  });

  it('本週的摘要與每日場數', async () => {
    render(TodayPage);

    expect(await screen.findByText('共 4 場。')).toBeInTheDocument();
    const chart = screen.getByRole('img', { name: '本週每天的晤談場數' });
    expect(within(chart).getByTitle(plain('週六　4 場'))).toBeInTheDocument();
    expect(within(chart).getByTitle(plain('週一　0 場'))).toBeInTheDocument();
  });

  it('今天沒有晤談時顯示空白狀態與下次晤談', async () => {
    vi.setSystemTime(new Date(2026, 11, 20, 10, 0));
    cases = [makeCase(6, '測試己', { recurr_day_of_week: 1, recurr_start_time: '09:10' })];
    data = { sessions: [], counts_before_today: [], dismissals: [] };
    lastBackup = null;
    render(TodayPage);

    expect(await screen.findByRole('heading', { name: '今天沒有晤談' })).toBeInTheDocument();
    expect(screen.getByText(plain('下次晤談：週一 09:10　測試己'))).toBeInTheDocument();
    expect(screen.getByText('尚未備份。可於設定調整自動備份的頻率與位置。')).toBeInTheDocument();
    // 這位個案本週一 09:10 的晤談沒有紀錄
    expect(screen.getByRole('button', { name: /測試己，週一 09:10，寫紀錄/ })).toBeInTheDocument();
  });

  it('讀取失敗時說明並可重新讀取', async () => {
    failOnce = true;
    render(TodayPage);

    expect(await screen.findByText('無法讀取今天的晤談')).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: '重新讀取' }));
    expect(await screen.findByText('4 場晤談，已完成 2 場')).toBeInTheDocument();
  });
});
