import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
const openUrl = vi.fn();
vi.mock('@tauri-apps/plugin-opener', () => ({ openUrl: (url: string) => openUrl(url) }));
vi.mock('@tauri-apps/api/webviewWindow', () => ({ WebviewWindow: class {} }));
const page = vi.hoisted(() => ({ route: { id: '/' as string | null } }));
vi.mock('$app/state', () => ({ page }));

import DonationReminder from './DonationReminder.svelte';

let seen: boolean;
let sessions: number;

beforeEach(() => {
  page.route.id = '/';
  seen = false;
  sessions = 20;
  openUrl.mockReset().mockResolvedValue(undefined);
  invoke.mockReset().mockImplementation(async (command: string) => {
    if (command === 'get_donation_prompt_shown') return seen;
    if (command === 'get_total_session_count') return sessions;
    return null;
  });
});

const heart = () => screen.queryByRole('button', { name: '支持 TheraNotes 持續開發' });

describe('贊助提示（畫布 A40）', () => {
  it('累積 20 筆紀錄後出現，關閉對話框後記下來不再出現', async () => {
    render(DonationReminder);
    await waitFor(() => expect(heart()).toBeInTheDocument());
    await fireEvent.click(heart()!);
    expect(screen.getByText('還喜歡 TheraNotes 嗎？')).toBeInTheDocument();
    expect(invoke).not.toHaveBeenCalledWith('set_donation_prompt_shown');

    await fireEvent.click(screen.getByRole('button', { name: '贊助支持' }));
    expect(openUrl).toHaveBeenCalledWith('https://portaly.cc/TheraNotes/support');

    await fireEvent.click(screen.getByRole('button', { name: '關閉' }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('set_donation_prompt_shown'));
    expect(heart()).not.toBeInTheDocument();
  });

  it('按 Esc 關閉對話框時同樣記下來', async () => {
    render(DonationReminder);
    await waitFor(() => expect(heart()).toBeInTheDocument());
    await fireEvent.click(heart()!);
    // 瀏覽器按 Esc 會自己關掉 <dialog> 並觸發 close
    const dialog = screen.getByRole('dialog');
    dialog.removeAttribute('open');
    await fireEvent(dialog, new Event('close'));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('set_donation_prompt_shown'));
    expect(heart()).not.toBeInTheDocument();
  });

  it('不滿 20 筆或已經看過時不出現', async () => {
    sessions = 19;
    const { unmount } = render(DonationReminder);
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('get_total_session_count'));
    await Promise.resolve();
    expect(heart()).not.toBeInTheDocument();
    unmount();

    invoke.mockClear();
    sessions = 50;
    seen = true;
    render(DonationReminder);
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('get_donation_prompt_shown'));
    await Promise.resolve();
    expect(invoke).not.toHaveBeenCalledWith('get_total_session_count');
    expect(heart()).not.toBeInTheDocument();
  });

  it.each(['/cases/new', '/cases/[id=integer]/edit', '/cases/[id=integer]/records/new'])(
    '在 %s 填寫時不顯示',
    async (route) => {
      page.route.id = route;
      render(DonationReminder);
      await waitFor(() => expect(invoke).toHaveBeenCalledWith('get_total_session_count'));
      await Promise.resolve();
      expect(heart()).not.toBeInTheDocument();
    }
  );
});
