import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const route = vi.hoisted(() => ({ id: '/' as string | null }));
vi.mock('$app/state', () => ({
  page: {
    get route() {
      return { id: route.id };
    }
  }
}));
const go = vi.hoisted(() => ({
  goToToday: vi.fn(),
  goToCases: vi.fn(),
  goToCalendar: vi.fn(),
  startNewCase: vi.fn()
}));
vi.mock('#lib/navigation.ts', () => go);

import { authFlow } from '#lib/auth/authFlow.svelte.ts';
import { withoutClosing } from '#lib/shell/closeGuard.ts';
import { TOUR_STEPS } from './steps.ts';
import Tour from './Tour.svelte';
import { endTour, noteUpgraded, offerTour, startTour, tour } from './tour.svelte.ts';

const SEEN = 'theranotes.tour2Seen';
const click = (name: string) => fireEvent.click(screen.getByRole('button', { name }));
const heading = (name: string) => screen.findByRole('heading', { name });

/** 換頁時把新頁面上會標示的項目放進畫面 */
function show(id: string) {
  route.id = id;
  document.querySelectorAll('[data-page]').forEach((element) => element.remove());
  const names = new Set(
    TOUR_STEPS.filter((step) => step.route === id).flatMap((step) =>
      step.spots.flatMap((spot) => spot.names)
    )
  );
  for (const name of names) {
    const element = document.createElement('div');
    element.dataset.page = id;
    element.dataset.tour = name;
    document.body.append(element);
  }
}

beforeEach(() => {
  vi.clearAllMocks();
  localStorage.clear();
  tour.open = false;
  tour.welcome = false;
  tour.upgraded = false;
  authFlow.held = 0;
  go.goToToday.mockImplementation(() => show('/'));
  go.goToCases.mockImplementation(() => show('/cases'));
  go.goToCalendar.mockImplementation(() => show('/calendar'));
  show('/');
});

afterEach(() => {
  vi.useRealTimers();
  document.querySelectorAll('[data-page], dialog').forEach((element) => element.remove());
});

describe('導覽的步驟', () => {
  it('依序介紹六個位置，最後可直接新增個案', async () => {
    render(Tour);
    startTour();
    const titles = ['今日', '個案清單', '新增個案', '行事曆', '搜尋', '備份與設定'];
    for (const [i, title] of titles.entries()) {
      expect(await heading(title)).toBeInTheDocument();
      expect(screen.getByText(`${i + 1} / 6`)).toBeInTheDocument();
      expect(route.id).toBe(TOUR_STEPS[i].route);
      await click('下一步');
    }
    expect(await heading('導覽完成')).toBeInTheDocument();
    expect(localStorage.getItem(SEEN)).toBeNull();
    await click('新增個案');
    expect(go.startNewCase).toHaveBeenCalledOnce();
    expect(tour.open).toBe(false);
    expect(localStorage.getItem(SEEN)).toBe('1');
  });

  it('用方向鍵切換，第一步沒有「上一步」', async () => {
    render(Tour);
    startTour();
    await heading('今日');
    expect(screen.queryByRole('button', { name: '上一步' })).not.toBeInTheDocument();
    const dialog = screen.getByRole('dialog');
    await fireEvent.keyDown(dialog, { key: 'ArrowLeft' });
    await fireEvent.keyDown(dialog, { key: 'ArrowRight' });
    await heading('個案清單');
    await fireEvent.keyDown(dialog, { key: 'ArrowLeft' });
    expect(await heading('今日')).toBeInTheDocument();
  });

  it('頁面還沒讀取完時維持原本的步驟，出現後才換過去', async () => {
    render(Tour);
    startTour();
    await heading('今日');
    go.goToCases.mockImplementation(() => {
      show('/cases');
      document.querySelectorAll('[data-tour="client-list"]').forEach((e) => e.remove());
    });
    await click('下一步');
    // 等待期間連按不會跳過步驟
    await click('下一步');
    await new Promise((resolve) => setTimeout(resolve, 60));
    expect(screen.getByRole('heading', { name: '今日' })).toBeInTheDocument();
    show('/cases');
    expect(await heading('個案清單')).toBeInTheDocument();
  });

  it('介紹到的項目會加上標記，離開後移除', async () => {
    render(Tour);
    startTour();
    await heading('今日');
    const marked = () =>
      [...document.querySelectorAll<HTMLElement>('[data-tour-shown]')].map((e) => e.dataset.tour);
    expect(marked()).toEqual(['nav-today', 'today']);
    endTour();
    await waitFor(() => expect(marked()).toEqual([]));
  });

  it('看到一半略過時回到今日頁，並記為看過', async () => {
    render(Tour);
    startTour();
    await heading('今日');
    await click('下一步');
    await heading('個案清單');
    await click('略過導覽');
    expect(tour.open).toBe(false);
    expect(route.id).toBe('/');
    expect(localStorage.getItem(SEEN)).toBe('1');
  });

  it('按 Esc 與略過相同', async () => {
    render(Tour);
    startTour();
    await heading('今日');
    // 按 Esc 時瀏覽器對 <dialog> 送出 cancel
    await fireEvent(screen.getByRole('dialog'), new Event('cancel', { cancelable: true }));
    expect(tour.open).toBe(false);
    expect(localStorage.getItem(SEEN)).toBe('1');
  });

  it('登出時收起，不算看過', async () => {
    const { unmount } = render(Tour);
    startTour();
    await heading('今日');
    unmount();
    expect(tour.open).toBe(false);
    expect(localStorage.getItem(SEEN)).toBeNull();
  });
});

describe('登入後自動出現', () => {
  it('第一次使用時顯示歡迎視窗，略過後留在原本的頁面', async () => {
    render(Tour);
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] });
    offerTour();
    vi.advanceTimersByTime(2000);
    expect(await heading('歡迎使用 TheraNotes')).toBeInTheDocument();
    expect(screen.getByText('以六個步驟認識主要功能的位置，約需一分鐘。')).toBeInTheDocument();
    await click('略過');
    expect(tour.open).toBe(false);
    expect(go.goToToday).not.toHaveBeenCalled();

    offerTour();
    vi.advanceTimersByTime(2000);
    expect(tour.open).toBe(false);
  });

  it('由 1.x 升級，或在這台電腦看過 1.x 的導覽時，說明介面已重新設計', async () => {
    render(Tour);
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] });
    noteUpgraded();
    offerTour();
    vi.advanceTimersByTime(2000);
    expect(await heading('歡迎使用 TheraNotes 2.0')).toBeInTheDocument();

    tour.open = false;
    tour.upgraded = false;
    localStorage.setItem('theranotes-tour-completed', 'true');
    offerTour();
    expect(tour.upgraded).toBe(true);
  });

  it('等其他視窗都關閉後才出現', () => {
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] });
    const other = document.createElement('dialog');
    other.setAttribute('open', '');
    document.body.append(other);
    offerTour();
    vi.advanceTimersByTime(4000);
    expect(tour.open).toBe(false);
    other.remove();
    authFlow.held = 1;
    vi.advanceTimersByTime(4000);
    expect(tour.open).toBe(false);
    authFlow.held = 0;
    // 前一個視窗剛關閉時先等一下，後面可能還有
    vi.advanceTimersByTime(400);
    expect(tour.open).toBe(false);
    vi.advanceTimersByTime(400);
    expect(tour.open).toBe(true);
    expect(tour.welcome).toBe(true);
  });

  it('舊附件還在處理時先不出現，之後可能要詢問是否清除原檔', async () => {
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] });
    let finish = () => {};
    const work = withoutClosing(() => new Promise<void>((resolve) => (finish = resolve)));
    offerTour();
    vi.advanceTimersByTime(4000);
    expect(tour.open).toBe(false);
    finish();
    await work;
    vi.advanceTimersByTime(800);
    expect(tour.open).toBe(true);
  });

  it('登出後不再等待', () => {
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] });
    const cancel = offerTour();
    cancel();
    vi.advanceTimersByTime(4000);
    expect(tour.open).toBe(false);
  });
});
